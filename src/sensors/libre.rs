//! Read the desktop application's local WMI sensors. Never load its library or driver.
use super::{cpu::Channel, *};
use windows::{
    core::{BSTR, PCWSTR},
    Win32::System::{
        Com::*,
        Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE},
        Variant::*,
        Wmi::*,
    },
};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

fn query(namespace: &str, sql: &str, mut visit: impl FnMut(&IWbemClassObject)) -> Option<()> {
    let start = Instant::now();
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
        let _apartment = Apartment;
        let locator: IWbemLocator =
            CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
        let empty = BSTR::new();
        let service = locator
            .ConnectServer(
                &namespace.into(),
                &empty,
                &empty,
                &empty,
                WBEM_FLAG_CONNECT_USE_MAX_WAIT.0,
                &empty,
                None,
            )
            .ok()?;
        CoSetProxyBlanket(
            &service,
            RPC_C_AUTHN_WINNT,
            RPC_C_AUTHZ_NONE,
            None,
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )
        .ok()?;
        let rows = service
            .ExecQuery(
                &"WQL".into(),
                &sql.into(),
                WBEM_FLAG_RETURN_IMMEDIATELY | WBEM_FLAG_FORWARD_ONLY,
                None,
            )
            .ok()?;
        for _ in 0..4096 {
            let remaining = DEADLINE.checked_sub(start.elapsed())?;
            let mut row = [None];
            let mut count = 0;
            let result = rows.Next(remaining.as_millis() as i32, &mut row, &mut count);
            if result.0 == WBEM_S_FALSE.0 && count == 0 {
                return Some(());
            }
            if result.0 != 0 || count != 1 {
                return None;
            }
            visit(row[0].as_ref()?);
        }
    }
    None
}

fn get(row: &IWbemClassObject, name: PCWSTR) -> Option<VARIANT> {
    let mut field = VARIANT::default();
    unsafe { row.Get(name, 0, &mut field, None, None).ok()? };
    Some(field)
}

fn string(row: &IWbemClassObject, name: PCWSTR) -> Option<String> {
    let field = get(row, name)?;
    // WMI owns the string until the VARIANT is dropped. Copy only tagged BSTRs.
    (field.vt() == VT_BSTR)
        .then(|| unsafe { field.Anonymous.Anonymous.Anonymous.bstrVal.to_string() })
}

fn channel(mask: u32, id: &str, sensor_type: &str, label: &str, value: f64) -> Option<Channel> {
    let id = id.to_ascii_lowercase();
    let mut path = id.strip_prefix('/')?.split('/');
    if !matches!(path.next()?, "amdcpu" | "intelcpu") {
        return None;
    }
    let socket = path.next()?.parse().ok()?;
    let kind = match (path.next()?, sensor_type) {
        ("temperature", "Temperature") => TEMPERATURE,
        ("power", "Power") => POWER,
        _ => return None,
    };
    path.next()?.parse::<u32>().ok()?;
    if path.next().is_some() {
        return None;
    }
    Channel::parse(mask, kind, socket, format!("lhm{id}"), label, value)
}

fn parse(row: &IWbemClassObject, mask: u32) -> Option<Channel> {
    let v = get(row, w!("Value"))?;
    if !matches!(v.vt(), VT_R4 | VT_R8) {
        return None;
    }
    channel(
        mask,
        &string(row, w!("Identifier"))?,
        &string(row, w!("SensorType"))?,
        &string(row, w!("Name"))?,
        f64::try_from(&v).ok()?,
    )
}

pub(super) fn read(mask: u32) -> Option<Vec<Channel>> {
    let filter = match mask {
        POWER => "SensorType='Power'",
        TEMPERATURE => "SensorType='Temperature'",
        _ => "SensorType='Power' OR SensorType='Temperature'",
    };
    let sql = format!("SELECT Name, Identifier, SensorType, Value FROM Sensor WHERE {filter}");
    let mut channels = Vec::new();
    query(r"ROOT\LibreHardwareMonitor", &sql, |row| {
        if let Some(c) = parse(row, mask) {
            channels.push(c);
        }
    })?;
    Some(channels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::SENSORS;
    #[test]
    fn require_cpu_path_type_and_exact_package_name() {
        let temp = |id, name, value| channel(SENSORS, id, "Temperature", name, value);
        let id = "/amdcpu/0/temperature/4";
        assert_eq!(
            temp(id, "Core (Tctl/Tdie)", 63.5).unwrap().id,
            "lhm/amdcpu/0/temperature/4"
        );
        assert_eq!(
            temp("/intelcpu/1/temperature/3", "CPU Package", 43.)
                .unwrap()
                .label,
            "CPU #1 package"
        );
        for n in [
            "Core (Tctl)",
            "CPU Package Max",
            "Distance to TjMax",
            "CPU Package Limit",
            "Core #1",
            "Thermal Zone",
        ] {
            assert!(temp(id, n, 99.).is_none());
        }
        for v in [0., -1., 151., f64::INFINITY, f64::NAN] {
            assert!(temp(id, "CPU Package", v).is_none());
        }
        for path in [
            "/gpu-amd/0/temperature/0",
            "/amdcpu/0/power/1",
            "/amdcpu/0/temperature/1/more",
        ] {
            assert!(temp(path, "CPU Package", 40.).is_none());
        }
        assert!(channel(TEMPERATURE, "/amdcpu/0/power/0", "Power", "Package", 45.).is_none());
        assert_eq!(
            channel(POWER, "/amdcpu/0/power/0", "Power", "Package", 45.)
                .unwrap()
                .value,
            45.
        );
    }

    #[test]
    fn local_query_and_in_memory_wmi_sensor() {
        let mut seen = false;
        query(r"ROOT\CIMV2", "SELECT Name FROM Win32_Processor", |r| {
            seen |= string(r, w!("Name")).is_some_and(|s| !s.is_empty());
        })
        .expect("local WMI");
        assert!(seen);
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let _apartment = Apartment;
            let locator: IWbemLocator =
                CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).unwrap();
            let e = BSTR::new();
            let service = locator
                .ConnectServer(&r"ROOT\CIMV2".into(), &e, &e, &e, 0, &e, None)
                .unwrap();
            // A blank object exists only in this process. Never register a class.
            let mut object = None;
            service
                .GetObject(&e, WBEM_GENERIC_FLAG_TYPE(0), None, Some(&mut object), None)
                .unwrap();
            let r = object.unwrap();
            for (key, text) in [
                (w!("Name"), "Core (Tctl/Tdie)"),
                (w!("SensorType"), "Temperature"),
                (w!("Identifier"), "/amdcpu/0/temperature/1"),
            ] {
                r.Put(key, 0, &VARIANT::from(BSTR::from(text)), CIM_STRING.0)
                    .unwrap();
            }
            r.Put(w!("Value"), 0, &VARIANT::from(68.5f32), CIM_REAL32.0)
                .unwrap();
            assert_eq!(parse(&r, SENSORS).unwrap().value, 68.5);
        }
    }
}

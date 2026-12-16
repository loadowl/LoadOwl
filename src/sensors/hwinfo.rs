//! Existing HWiNFO SM2 publication only. No startup, settings changes or SDK.
use super::{cpu::Channel, *};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::{
    core::{Owned, PCWSTR},
    Win32::{
        Foundation::{HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0},
        System::{Memory::*, Threading::*},
    },
};

const HEADER: usize = 44;
const LIMIT: usize = 16 * 1024 * 1024;

fn field<const N: usize>(b: &[u8], start: usize) -> Option<[u8; N]> {
    b.get(start..start + N)?.try_into().ok()
}
fn number(b: &[u8], start: usize) -> Option<u32> {
    Some(u32::from_le_bytes(field(b, start)?))
}
fn text(bytes: &[u8]) -> &[u8] {
    bytes.split(|&b| b == 0).next().unwrap_or_default()
}

struct Section {
    start: usize,
    stride: usize,
    end: usize,
}
impl Section {
    fn new(header: &[u8], offset: usize, minimum: usize) -> Option<Self> {
        let start = number(header, offset)? as usize;
        let stride = number(header, offset + 4)? as usize;
        let count = number(header, offset + 8)? as usize;
        let end = start.checked_add(stride.checked_mul(count)?)?;
        (start >= HEADER && stride >= minimum && count > 0 && end <= LIMIT).then_some(Self {
            start,
            stride,
            end,
        })
    }
}

fn layout(header: &[u8]) -> Option<(Section, Section)> {
    if header.get(..4)? != b"HWiS" || !matches!(number(header, 4)?, 1 | 2) {
        return None;
    }
    let sensors = Section::new(header, 20, 264)?;
    let readings = Section::new(header, 32, 316)?;
    (sensors.end <= readings.start).then_some((sensors, readings))
}

fn channel(mask: u32, groups: &Section, sensors: &[u8], row: &[u8]) -> Option<Channel> {
    let index = number(row, 4)? as usize;
    let start = index.checked_mul(groups.stride)?;
    let sensor = sensors.get(start..start.checked_add(groups.stride)?)?;
    // Use original names and IDs only. A motherboard's "CPU" input, a
    // distance to TjMax and a user-renamed GPU must never become CPU package.
    let group = text(&sensor[8..136]).strip_prefix(b"CPU [#")?;
    let end = group.iter().position(|&b| b == b']')?;
    let socket = std::str::from_utf8(&group[..end]).ok()?.parse().ok()?;
    let unit = text(&row[268..284]);
    let mut value = f64::from_le_bytes(field(row, 284)?);
    let kind = match (number(row, 0)?, unit) {
        (1, b"\xb0C" | b"\xc2\xb0C" | b"C") => TEMPERATURE,
        (1, b"\xb0F" | b"\xc2\xb0F" | b"F") => {
            value = (value - 32.) / 1.8;
            TEMPERATURE
        }
        (5, b"W") => POWER,
        _ => return None,
    };
    let name = std::str::from_utf8(text(&row[12..140])).ok()?;
    let id = format!(
        "hwinfo/{:x}/{}/{:x}",
        number(sensor, 0)?,
        number(sensor, 4)?,
        number(row, 8)?
    );
    Channel::parse(mask, kind, socket, id, name, value)
}

fn parse(bytes: &[u8], mask: u32, now: u64) -> Option<Vec<Channel>> {
    let (groups, rows) = layout(bytes)?;
    let poll = u64::from_le_bytes(field(bytes, 12)?);
    if poll == 0 || now.checked_sub(poll)? >= STALE.as_secs() {
        return None;
    }
    let sensors = bytes.get(groups.start..groups.end)?;
    Some(
        bytes
            .get(rows.start..rows.end)?
            .chunks_exact(rows.stride)
            .filter_map(|r| channel(mask, &groups, sensors, r))
            .collect(),
    )
}

// Map only the requested bytes and copy into our own bounded buffer. Never
// retain a view or a handle between polls, even if the producer exits.
fn copy(map: HANDLE, size: usize) -> Option<Vec<u8>> {
    unsafe {
        let view = MapViewOfFile(map, FILE_MAP_READ, 0, 0, size);
        if view.Value.is_null() {
            return None;
        }
        let mut info = MEMORY_BASIC_INFORMATION::default();
        let mut data = None;
        if VirtualQuery(Some(view.Value), &mut info, size_of_val(&info)) != 0
            && info.State == MEM_COMMIT
            && info.RegionSize >= size
        {
            let mut buf = vec![0u8; size];
            std::ptr::copy_nonoverlapping(view.Value.cast::<u8>(), buf.as_mut_ptr(), size);
            data = Some(buf);
        }
        let _ = UnmapViewOfFile(view);
        data
    }
}

fn snapshot(map: HANDLE) -> Option<Vec<u8>> {
    let header = copy(map, HEADER)?;
    let (_, readings) = layout(&header)?;
    let bytes = copy(map, readings.end)?;
    (bytes[..HEADER] == header).then_some(bytes)
}

fn read_mapping(name: PCWSTR, mutex: PCWSTR) -> Option<Vec<u8>> {
    unsafe {
        let map = Owned::new(OpenFileMappingW(FILE_MAP_READ.0, false, name).ok()?);
        let Ok(handle) = OpenMutexW(
            SYNCHRONIZATION_SYNCHRONIZE | MUTEX_MODIFY_STATE,
            false,
            mutex,
        ) else {
            // Some configurations expose only the mapping. Reject a moving snapshot.
            let bytes = snapshot(*map)?;
            return (bytes == copy(*map, bytes.len())?).then_some(bytes);
        };
        let lock = Owned::new(handle);
        let wait = WaitForSingleObject(*lock, 100);
        if !matches!(wait, WAIT_OBJECT_0 | WAIT_ABANDONED) {
            return None;
        }
        let bytes = if wait == WAIT_OBJECT_0 {
            snapshot(*map)
        } else {
            None
        };
        let _ = ReleaseMutex(*lock);
        bytes
    }
}

pub(super) fn read(mask: u32) -> Option<Vec<Channel>> {
    let bytes = read_mapping(
        w!("Global\\HWiNFO_SENS_SM2"),
        w!("Global\\HWiNFO_SM2_MUTEX"),
    )?;
    parse(
        &bytes,
        mask,
        SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::SENSORS;
    use windows::{core::HSTRING, Win32::Foundation::INVALID_HANDLE_VALUE};

    fn put(buf: &mut [u8], offset: usize, value: &[u8]) {
        buf[offset..offset + value.len()].copy_from_slice(value);
    }
    fn fixture(recent: bool) -> Vec<u8> {
        let (sensor, stride) = if recent {
            (392usize, 460usize)
        } else {
            (264, 316)
        };
        let base = HEADER + sensor;
        let mut b = vec![0u8; base + stride * 2];
        put(&mut b, 0, b"HWiS");
        put(&mut b, 4, &[if recent { 2 } else { 1 }]);
        put(&mut b, 12, &100u64.to_le_bytes());
        for (i, n) in [HEADER, sensor, 1, base, stride, 2].into_iter().enumerate() {
            put(&mut b, 20 + i * 4, &(n as u32).to_le_bytes());
        }
        put(&mut b, HEADER, &[123]);
        put(&mut b, HEADER + 8, b"CPU [#0]: AMD Ryzen");
        for (i, (kind, name, unit, value)) in [
            (1, "CPU (Tctl/Tdie)", "°C", 61.5f64),
            (5, "CPU Package Power", "W", 25.25),
        ]
        .into_iter()
        .enumerate()
        {
            let start = base + stride * i;
            put(&mut b, start, &[kind]);
            put(&mut b, start + 8, &[11 + i as u8]);
            put(&mut b, start + 12, name.as_bytes());
            put(&mut b, start + 268, unit.as_bytes());
            put(&mut b, start + 284, &value.to_le_bytes());
        }
        b
    }
    #[test]
    fn both_sm2_layouts_preserve_units_ids_and_masks() {
        for recent in [false, true] {
            let mut b = fixture(recent);
            let v = parse(&b, SENSORS, 101).unwrap();
            assert_eq!(v.len(), 2);
            assert_eq!(v[0].id, "hwinfo/7b/0/b");
            assert_eq!(v[0].label, "CPU Tctl/Tdie");
            assert_eq!(v[0].value, 61.5);
            assert_eq!(v[1].value, 25.25);
            assert!(v[1].power);
            assert_eq!(parse(&b, POWER, 101).unwrap().len(), 1);
            let at = layout(&b).unwrap().1.start;
            put(&mut b, at + 268, b"\xb0F\0");
            put(&mut b, at + 284, &113f64.to_le_bytes());
            assert_eq!(parse(&b, TEMPERATURE, 101).unwrap()[0].value, 45.);
            put(&mut b, at + 268, b"%\0");
            assert!(parse(&b, TEMPERATURE, 101).unwrap().is_empty());
            put(&mut b, HEADER + 8, b"GPU");
            assert!(parse(&b, SENSORS, 101).unwrap().is_empty());
        }
    }

    #[test]
    fn reject_corrupt_stale_future_and_incomplete_publications() {
        let b = fixture(true);
        for n in 0..b.len() {
            assert!(parse(&b[..n], SENSORS, 101).is_none());
        }
        for now in [99, 110, 1000] {
            assert!(parse(&b, SENSORS, now).is_none());
        }
        for offset in [0, 4, 20, 24, 28, 32, 36, 40] {
            let mut data = b.clone();
            put(&mut data, offset, &u32::MAX.to_le_bytes());
            assert!(parse(&data, SENSORS, 100).is_none());
        }
        let mut data = b;
        let row = layout(&data).unwrap().1.start;
        put(&mut data, row + 4, &u32::MAX.to_le_bytes());
        assert_eq!(parse(&data, SENSORS, 100).unwrap().len(), 1);
    }

    #[test]
    fn local_publisher_disappearance_and_reopen() {
        let name = HSTRING::from(format!("Local\\LoadOwl.SM2.{}", std::process::id()));
        let mutex = HSTRING::from(format!("{name}.Mutex"));
        let read = || read_mapping(PCWSTR(name.as_ptr()), PCWSTR(mutex.as_ptr()));
        assert!(read().is_none());
        for recent in [false, true] {
            let b = fixture(recent);
            unsafe {
                let map = Owned::new(
                    CreateFileMappingW(
                        INVALID_HANDLE_VALUE,
                        None,
                        PAGE_READWRITE,
                        0,
                        b.len() as u32,
                        &name,
                    )
                    .unwrap(),
                );
                let view = MapViewOfFile(*map, FILE_MAP_WRITE, 0, 0, b.len());
                assert!(!view.Value.is_null());
                std::ptr::copy_nonoverlapping(b.as_ptr(), view.Value.cast::<u8>(), b.len());
                UnmapViewOfFile(view).unwrap();
                let _mutex = recent.then(|| Owned::new(CreateMutexW(None, false, &mutex).unwrap()));
                assert_eq!(read().unwrap(), b);
            }
            assert!(read().is_none(), "reader retained publisher mapping");
        }
    }
}

use super::*;

#[test]
fn no_cross_instance_or_stale_rates() {
    assert!(Worker::start(0).is_none());
    let key = Key::new(22, 100);
    let previous = HashMap::from([(key, Counts::default())]);
    assert!(!previous.contains_key(&Key::new(22, 101)));
    assert!(!previous.contains_key(&Key {
        boot: key.boot + 1,
        ..key
    }));
    assert_eq!(delta(None, Some(20), 1.), None);
    assert_eq!(delta(Some(9), Some(5), 1.), None);
    assert_eq!(delta(Some(10), Some(14), 2.), Some(2.));
    assert_eq!(delta(Some(10), Some(14), 20.), None);
}

#[test]
fn app_totals_keep_partial_and_busiest_engine() {
    let p = Process {
        pid: 1,
        name: "TEST.exe".into(),
        key: None,
        partial: false,
        usage: Usage {
            cpu: Some(10.),
            engines: HashMap::from([("a".into(), 10.), ("b".into(), 30.)]),
            ..Default::default()
        },
    };
    let mut q = p.clone();
    q.pid = 2;
    q.name = "test.exe".into();
    q.partial = true;
    q.usage.engines.insert("a".into(), 25.);
    let rows = grouped(&[p, q]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].1, 2);
    assert_eq!(
        rows[0].2.numbers(),
        [Some(20.), None, None, None, Some(60.)]
    );
    assert!(rows[0].3);
}

#[test]
#[ignore = "same-account live Windows service comparison"]
fn live_inventory() {
    use std::collections::BTreeSet;
    let output=std::process::Command::new("powershell.exe")
        .args(["-NoProfile","-NonInteractive","-Command","[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-Service | ForEach-Object { $_.Name }"])
        .output().unwrap();
    assert!(output.status.success());
    let expected: BTreeSet<_> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::to_lowercase)
        .collect();
    let rows = services().unwrap();
    let actual: BTreeSet<_> = rows.iter().map(|s| s.name.to_lowercase()).collect();
    let mut hosts = HashMap::new();
    for r in &rows {
        if r.pid != 0 {
            *hosts.entry(r.pid).or_insert(0) += 1;
        }
    }
    let stopped = rows.iter().filter(|s| s.state == SERVICE_STOPPED.0).count();
    let shared = hosts.values().filter(|n| **n > 1).count();
    println!("SCM {} Windows {} difference {} stopped {stopped} shared hosts {shared} inaccessible configs {}",actual.len(),expected.len(),expected.symmetric_difference(&actual).count(),rows.iter().filter(|s|s.startup.is_none()).count());
    assert!(stopped > 0);
    assert!(rows
        .iter()
        .all(|s| s.state != SERVICE_STOPPED.0 || s.pid == 0));
    assert!(expected == actual);
}

#[test]
#[ignore = "controlled live CPU test"]
fn workload() {
    let mut history = History::default();
    let mut sample = || {
        let mut rows = history.sample(Instant::now(), HashMap::new()).unwrap();
        rows.sort_by(|a, b| b.usage.cpu.partial_cmp(&a.usage.cpu).unwrap());
        let (rank, p) = rows
            .iter()
            .enumerate()
            .find(|(_, p)| p.pid == std::process::id())
            .unwrap();
        println!(
            "{} processes, {} partial, this PID rank {} {:?}",
            rows.len(),
            rows.iter().filter(|p| p.partial).count(),
            rank + 1,
            p.usage.numbers()
        );
        p.usage.cpu.unwrap_or_default()
    };
    sample();
    std::thread::sleep(Duration::from_secs(1));
    let idle = sample();
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(1500) {
        std::hint::spin_loop();
    }
    let busy = sample();
    std::thread::sleep(Duration::from_millis(1300));
    let after = sample();

    assert!(busy > idle && busy > after);
}

impl Usage {
    pub(crate) fn from_cpu(cpu: Option<f64>) -> Self {
        Self {
            cpu,
            ..Default::default()
        }
    }
}

#[test]
fn exited_process_drops_its_baseline() {
    let mut history = History::default();
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "inspect::tests::short_lived", "--ignored"])
        .env("LOADOWL_SHORT_TEST", "1")
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id();
    let rows = history.sample(Instant::now(), HashMap::new()).unwrap();
    let key = rows
        .into_iter()
        .find(|p| p.pid == pid)
        .unwrap()
        .key
        .unwrap();
    assert!(child.wait().unwrap().success());
    drop(child);
    history.sample(Instant::now(), HashMap::new()).unwrap();
    assert!(!history.previous.contains_key(&key));
}

#[test]
#[ignore = "child of exited_process_drops_its_baseline"]
fn short_lived() {
    if std::env::var_os("LOADOWL_SHORT_TEST").is_some() {
        std::thread::sleep(Duration::from_millis(700));
    }
}

#[test]
#[ignore = "live optional counters and links"]
fn worker_inventory() {
    let all = Worker::start(APPS | PROCESSES | SERVICES).unwrap();
    let next = || all.output.recv_timeout(Duration::from_secs(10)).unwrap();
    let first = next();
    let current = next();
    assert!(!first.process_error && !current.service_error);
    assert!(!current.processes.is_empty() && !current.services.is_empty());
    let links = current.services.iter().filter(|s| s.host.is_some()).count();
    let valid = current
        .processes
        .iter()
        .filter(|p| p.usage.cpu.is_some())
        .count();
    let gpu = current
        .processes
        .iter()
        .filter(|p| p.usage.gpu().is_some())
        .count();
    println!("{valid} valid CPU rates, {gpu} GPU rates, {links} service links, {} physical disk counters",current.disk.iter().flatten().count());
    assert!(valid > 0);
    drop(all);
    let services_only = Worker::start(SERVICES).unwrap();
    let sample = services_only
        .output
        .recv_timeout(Duration::from_secs(10))
        .unwrap();
    assert!(sample.processes.is_empty() && !sample.services.is_empty());
    let apps_only = Worker::start(APPS).unwrap();
    let sample = apps_only
        .output
        .recv_timeout(Duration::from_secs(10))
        .unwrap();
    assert!(sample.services.is_empty() && !sample.processes.is_empty());
}

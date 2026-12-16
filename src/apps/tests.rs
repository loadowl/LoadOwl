use super::*;

#[test]
fn no_cross_instance_or_stale_rates() {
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
    let mut apps = HashMap::new();
    let usage = Usage {
        cpu: Some(10.),
        engines: HashMap::from([("a".into(), 20.), ("b".into(), 30.)]),
        ..Default::default()
    };
    aggregate(&mut apps, "TEST.exe".into(), usage.clone(), false);
    aggregate(&mut apps, "test.exe".into(), usage, true);
    assert_eq!(apps.len(), 1);
    let app = &apps["test.exe"];
    assert!(app.partial);
    assert_eq!(app.count, 2);
    assert_eq!(
        app.usage.numbers(),
        [Some(20.), None, None, None, Some(60.)]
    );
}

#[test]
#[ignore = "controlled live CPU test"]
fn workload() {
    let mut history = History::default();
    let exe = std::env::current_exe().unwrap();
    let name = exe.file_name().unwrap().to_string_lossy();
    let mut sample = || {
        let mut rows = history.sample(Instant::now(), HashMap::new()).unwrap();
        rows.sort_by(|a, b| b.usage.cpu.partial_cmp(&a.usage.cpu).unwrap());
        let (rank, p) = rows
            .iter()
            .enumerate()
            .find(|(_, p)| p.name.eq_ignore_ascii_case(&name))
            .unwrap();
        println!(
            "{} apps, {} partial, this app rank {} {:?}",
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
        .args(["--exact", "apps::tests::short_lived", "--ignored"])
        .env("LOADOWL_SHORT_TEST", "1")
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id();
    history.sample(Instant::now(), HashMap::new()).unwrap();
    let key = *history.previous.keys().find(|k| k.pid == pid).unwrap();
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
#[ignore = "live grouped app counters"]
fn worker_inventory() {
    let worker = Worker::start().unwrap();
    let next = || worker.output.recv_timeout(Duration::from_secs(10)).unwrap();
    let first = next();
    let current = next();
    assert!(!first.failed && !current.failed);
    let names: std::collections::HashSet<_> =
        current.apps.iter().map(|a| a.name.to_lowercase()).collect();
    assert_eq!(names.len(), current.apps.len());
    let valid = current
        .apps
        .iter()
        .filter(|p| p.usage.cpu.is_some())
        .count();
    let gpu = current
        .apps
        .iter()
        .filter(|p| p.usage.gpu().is_some())
        .count();
    println!(
        "{valid} valid app CPU rates, {gpu} GPU rates, {} physical disk counters",
        current.disk.iter().flatten().count()
    );
    assert!(valid > 0);
}

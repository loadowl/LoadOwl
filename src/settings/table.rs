use crate::{
    features::*,
    inspect::{grouped, Key, Snapshot, Usage},
};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Id {
    App(String),
    Process(Option<Key>, u32),
    Service(String, Option<Key>),
}

#[derive(Default, Clone)]
pub(super) enum Filter {
    #[default]
    All,
    App(String),
    Host(Key),
}

pub(super) struct Row {
    pub id: Id,
    pub cells: Vec<String>,
    numbers: Vec<Option<f64>>,
}

fn state(code: u32) -> &'static str {
    match code {
        1 => tr!("Stopped", "Đã dừng"),
        2 => tr!("Starting", "Đang khởi động"),
        3 => tr!("Stopping", "Đang dừng"),
        4 => tr!("Running", "Đang chạy"),
        5 => tr!("Resuming", "Đang tiếp tục"),
        6 => tr!("Pausing", "Đang tạm dừng"),
        7 => tr!("Paused", "Tạm dừng"),
        _ => tr!("Unknown", "Không rõ"),
    }
}

pub(super) fn state_filter(code: u32) -> &'static str {
    if code == 0 {
        tr!("All states", "Mọi trạng thái")
    } else {
        state(code)
    }
}

fn startup(code: Option<u32>) -> &'static str {
    match code {
        Some(0) => "Boot",
        Some(1) => tr!("System", "Hệ thống"),
        Some(2) => tr!("Automatic", "Tự động"),
        Some(3) => tr!("Manual", "Thủ công"),
        Some(4) => tr!("Disabled", "Đã tắt"),
        _ => tr!("Unavailable", "Không có dữ liệu"),
    }
}
fn format_metric(index: usize, v: Option<f64>) -> String {
    match v {
        None => "—".into(),
        Some(n) => match index {
            1 => format!("{:.1}", n / 1048576.),
            2 | 3 => format!("{:.1}", n / 1024.),
            _ => format!("{n:.1}%"),
        },
    }
}
pub(super) fn columns(page: u32) -> Vec<(&'static str, i32, bool)> {
    if page == SERVICES {
        return vec![
            (tr!("Display name", "Tên hiển thị"), 248, false),
            (tr!("Service", "Dịch vụ"), 165, false),
            (tr!("State", "Trạng thái"), 108, false),
            (tr!("Startup", "Khởi động"), 122, false),
            ("PID", 82, true),
            (tr!("In host", "Cùng PID"), 92, true),
        ];
    }
    let app = page == APPS;
    let mut cols = vec![
        (
            if app {
                tr!("App", "Ứng dụng")
            } else {
                tr!("Process", "Tiến trình")
            },
            187,
            false,
        ),
        (
            if app {
                tr!("Count", "Số lượng")
            } else {
                "PID"
            },
            77,
            true,
        ),
        ("CPU", 65, true),
        ("RAM MiB", 88, true),
        (tr!("Read KiB/s", "Đọc KiB/s"), 99, true),
        (tr!("Write KiB/s", "Ghi KiB/s"), 100, true),
        ("GPU", 65, true),
    ];
    if !app && enabled(SERVICES) {
        cols.push((tr!("Services", "Dịch vụ"), 80, true));
    }
    cols.push((tr!("Access", "Truy cập"), 95, false));
    cols
}

fn usage_row(
    id: Id,
    name: String,
    count: usize,
    usage: &Usage,
    partial: bool,
    hosted: Option<usize>,
) -> Row {
    let mut cells = vec![name, count.to_string()];
    let mut numbers = vec![None, Some(count as f64)];
    for (i, n) in usage.numbers().into_iter().enumerate() {
        cells.push(format_metric(i, n));
        numbers.push(n);
    }
    if let Some(n) = hosted {
        cells.push(n.to_string());
        numbers.push(Some(n as f64));
    }
    cells.push(
        if partial {
            tr!("Partial", "Một phần")
        } else {
            ""
        }
        .into(),
    );
    numbers.push(None);
    Row { id, cells, numbers }
}

pub(super) struct View {
    pub page: u32,
    pub filter: Filter,
    pub search: String,
    pub state: u32,
    pub sort: usize,
    pub descending: bool,
}
impl View {
    pub fn new(page: u32, filter: Filter) -> Self {
        let usage = page != SERVICES;
        Self {
            page,
            filter,
            search: String::new(),
            state: 0,
            sort: if usage { 2 } else { 0 },
            descending: usage,
        }
    }
    pub fn rows(&self, data: &Snapshot) -> Vec<Row> {
        let mut rows = Vec::new();
        let mut hosts = HashMap::new();
        let mut linked = HashMap::new();
        for s in &data.services {
            if let Some(k) = s.host {
                *linked.entry(k).or_insert(0usize) += 1;
            }
            if s.pid != 0 {
                *hosts.entry(s.pid).or_insert(0usize) += 1;
            }
        }
        match self.page {
            APPS => {
                for (name, count, usage, partial) in grouped(&data.processes) {
                    rows.push(usage_row(
                        Id::App(name.to_lowercase()),
                        name,
                        count,
                        &usage,
                        partial,
                        None,
                    ));
                }
            }
            PROCESSES => {
                for p in &data.processes {
                    match &self.filter {
                        Filter::App(name) if &p.name.to_lowercase() != name => continue,
                        Filter::Host(key) if p.key != Some(*key) => continue,
                        _ => (),
                    }
                    let hosted = enabled(SERVICES)
                        .then(|| p.key.and_then(|key| linked.get(&key).copied()).unwrap_or(0));
                    rows.push(usage_row(
                        Id::Process(p.key, p.pid),
                        p.name.clone(),
                        p.pid as usize,
                        &p.usage,
                        p.partial,
                        hosted,
                    ));
                }
            }
            SERVICES => {
                for s in &data.services {
                    if self.state != 0 && self.state != s.state {
                        continue;
                    }
                    if let Filter::Host(key) = self.filter {
                        if s.host != Some(key) {
                            continue;
                        }
                    }
                    let count = hosts.get(&s.pid).copied();
                    rows.push(Row {
                        id: Id::Service(s.name.clone(), s.host),
                        cells: vec![
                            s.display.clone(),
                            s.name.clone(),
                            state(s.state).into(),
                            startup(s.startup).into(),
                            if s.pid == 0 {
                                "—".into()
                            } else {
                                s.pid.to_string()
                            },
                            count.map_or("—".into(), |v| v.to_string()),
                        ],
                        numbers: vec![
                            None,
                            None,
                            None,
                            None,
                            (s.pid != 0).then_some(s.pid as f64),
                            count.map(|n| n as f64),
                        ],
                    });
                }
            }
            _ => return rows,
        }
        if !self.search.is_empty() {
            rows.retain(|r| {
                r.cells
                    .iter()
                    .any(|s| s.to_lowercase().contains(&self.search))
            });
        }
        let i = self.sort;
        let numeric = columns(self.page)[i].2;
        rows.sort_by(|a, b| {
            let order = if numeric {
                match (a.numbers[i], b.numbers[i]) {
                    (Some(x), Some(y)) => x.total_cmp(&y),
                    (None, Some(_)) => return std::cmp::Ordering::Greater,
                    (Some(_), None) => return std::cmp::Ordering::Less,
                    _ => std::cmp::Ordering::Equal,
                }
            } else {
                a.cells[i].to_lowercase().cmp(&b.cells[i].to_lowercase())
            };
            let order = if self.descending {
                order.reverse()
            } else {
                order
            };
            order.then_with(|| a.cells[..2].cmp(&b.cells[..2]))
        });
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inspect::{Process, Service};

    #[test]
    fn ranking_search_and_missing_access() {
        let sample = |pid, cpu: Option<f64>| Process {
            pid,
            key: cpu.map(|_| Key::new(pid, 42)),
            name: format!("test{pid}.exe"),
            partial: cpu.is_none(),
            usage: Usage::from_cpu(cpu),
        };
        let data = Snapshot {
            processes: vec![sample(1, None), sample(2, Some(9.)), sample(3, Some(80.))],
            ..Default::default()
        };
        let mut v = View::new(APPS, Filter::All);
        let rows = v.rows(&data);
        assert_eq!(rows[0].cells[0], "test3.exe");
        assert_eq!(rows[2].cells[2], "—");
        assert!(!rows[2].cells.last().unwrap().is_empty());
        v.descending = false;
        assert_eq!(v.rows(&data)[0].cells[0], "test2.exe");
        v.search = "test1".into();
        assert_eq!(v.rows(&data).len(), 1);
    }

    #[test]
    fn shared_host_links_ignore_reused_pid_and_stopped_services() {
        let key = Key::new(15, 30);
        let running = |name: &str| Service {
            name: name.into(),
            display: name.into(),
            host: Some(key),
            state: 4,
            startup: None,
            pid: 15,
        };
        let stopped = Service {
            host: None,
            state: 1,
            pid: 0,
            ..running("stopped")
        };
        let data = Snapshot {
            services: vec![running("one"), running("two"), stopped],
            processes: vec![Process {
                pid: 15,
                key: Some(Key::new(15, 60)),
                name: "new.exe".into(),
                partial: false,
                usage: Usage::default(),
            }],
            ..Default::default()
        };
        let view = View::new(SERVICES, Filter::Host(key));
        let rows = view.rows(&data);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].cells[5], "2");
        assert_eq!(rows[0].cells[3], startup(None));
        let mut all = View::new(SERVICES, Filter::All);
        all.state = 1;
        assert_eq!(all.rows(&data)[0].cells[4], "—");
        assert!(View::new(PROCESSES, Filter::Host(key))
            .rows(&data)
            .is_empty());
    }
}

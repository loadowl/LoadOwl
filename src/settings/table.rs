use crate::apps::{Access, App, Snapshot};

pub(super) struct Row {
    pub id: String,
    pub cells: Vec<String>,
    numbers: Vec<Option<f64>>,
}

fn format_metric(index: usize, v: Option<f64>) -> String {
    match v {
        None => "—".into(),
        Some(n) => match index {
            1 | 5 => format!("{:.1}", n / 1048576.),
            2 | 3 => format!("{:.1}", n / 1024.),
            _ => format!("{n:.1}%"),
        },
    }
}
pub(super) fn columns() -> [(&'static str, i32, bool); 9] {
    [
        (tr!("App", "Ứng dụng"), 200, false),
        (tr!("Count", "Số lượng"), 78, true),
        ("CPU", 60, true),
        ("RAM MiB", 82, true),
        (tr!("Read KiB/s", "Đọc KiB/s"), 92, true),
        (tr!("Write KiB/s", "Ghi KiB/s"), 92, true),
        ("GPU", 58, true),
        ("VRAM MiB", 76, true),
        (tr!("Status", "Trạng thái"), 108, false),
    ]
}

fn usage_row(app: &App) -> Row {
    let id = app.name.to_lowercase();
    let mut cells = vec![app.name.clone(), app.count.to_string()];
    let mut numbers = vec![None, Some(app.count as f64)];
    for (i, n) in app.usage.numbers().into_iter().enumerate() {
        cells.push(format_metric(i, n));
        numbers.push(n);
    }
    cells.push(
        match app.access {
            Access::Complete => "",
            Access::Sampling => tr!("Sampling", "Đang lấy mẫu"),
            Access::Partial => tr!("Partial", "Một phần"),
            Access::Unavailable => tr!("Unavailable", "Không có dữ liệu"),
            Access::Denied => tr!("Access denied", "Truy cập bị từ chối"),
        }
        .into(),
    );
    numbers.push(None);
    Row { id, cells, numbers }
}

pub(super) struct View {
    pub search: String,
    pub sort: usize,
    pub descending: bool,
}
impl View {
    pub fn new() -> Self {
        Self {
            search: String::new(),
            sort: 2,
            descending: true,
        }
    }
    pub fn rows(&self, data: &Snapshot) -> Vec<Row> {
        let mut rows: Vec<_> = data.apps.iter().map(usage_row).collect();
        if !self.search.is_empty() {
            rows.retain(|r| {
                r.id.contains(&self.search)
                    || r.cells[1..8].iter().any(|s| s.contains(&self.search))
                    || r.cells[8].to_lowercase().contains(&self.search)
            });
        }
        let i = self.sort;
        let numeric = columns()[i].2;
        rows.sort_by(|a, b| {
            let order = if numeric {
                match (a.numbers[i], b.numbers[i]) {
                    (Some(x), Some(y)) => x.total_cmp(&y),
                    (None, Some(_)) => return std::cmp::Ordering::Greater,
                    (Some(_), None) => return std::cmp::Ordering::Less,
                    _ => std::cmp::Ordering::Equal,
                }
            } else if i == 0 {
                a.id.cmp(&b.id)
            } else {
                a.cells[i].cmp(&b.cells[i])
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
    use crate::apps::Usage;

    #[test]
    fn ranking_search_and_missing_access() {
        let sample = |i, cpu: Option<f64>| App {
            name: format!("test{i}.exe"),
            count: 1,
            access: if cpu.is_none() {
                Access::Unavailable
            } else {
                Access::Complete
            },
            usage: Usage::from_cpu(cpu),
        };
        let data = Snapshot {
            apps: vec![sample(1, None), sample(2, Some(9.)), sample(3, Some(80.))],
            ..Default::default()
        };
        let mut v = View::new();
        let rows = v.rows(&data);
        assert_eq!(rows[0].cells[0], "test3.exe");
        assert_eq!(rows[2].cells[2], "—");
        assert!(!rows[2].cells.last().unwrap().is_empty());
        v.descending = false;
        assert_eq!(v.rows(&data)[0].cells[0], "test2.exe");
        v.search = "test1".into();
        assert_eq!(v.rows(&data).len(), 1);
    }
}

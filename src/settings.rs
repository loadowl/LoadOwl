//! Native controls and a virtual report list. Sampling lives only for the Apps tab.
pub(crate) mod about;
mod preferences;
mod table;
mod viewport;
use crate::i18n;
use crate::{
    apps::{Access, Snapshot, Worker},
    features::*,
    gdi::{rgb, Canvas, Font},
};
use preferences::{DISPLAYS, SOURCES};
use std::{
    cell::{Cell, RefCell},
    sync::mpsc::TryRecvError,
    time::Instant,
};
use table::{columns, Row, View};
use windows::{
    core::{w, Result, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::{GetSysColorBrush, InvalidateRect, COLOR_BTNFACE},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::*,
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{EnableWindow, SetFocus},
            WindowsAndMessaging::*,
        },
    },
};

const NAV: usize = 100;
const CHECK: usize = 200;
const NOTE: usize = 300;
const TITLE: usize = 400;
const INFO: usize = 401;
const SEARCH: usize = 402;
const LIST: usize = 403;
const STATUS: usize = 404;
const ABOUT: u32 = 103;
const PAGES: [u32; 5] = [0, DISPLAYS, SOURCES, APPS, ABOUT];
fn tabs() -> [&'static str; 5] {
    [
        tr!("&General", "&Chung"),
        tr!("&Taskbar", "&Thanh tác vụ"),
        tr!("&Sensors", "Cảm &biến"),
        tr!("&Apps", "Ứ&ng dụng"),
        tr!("A&bout", "Th&ông tin"),
    ]
}
const OPTIONS: [u32; 10] = [
    POWER,
    TEMPERATURE,
    FAHRENHEIT,
    UTILITY,
    APPS,
    NETWORK,
    CORE_BARS,
    DISK_SPACE,
    RECORDER,
    ALERTS,
];

#[derive(Default)]
struct Session {
    section: u32,
    language: Option<i18n::Lang>,
    worker: Option<Worker>,
    paused: bool,
    data: Snapshot,
    rows: Vec<Row>,
    view: Option<View>,
}
thread_local! {
    static WINDOW:Cell<HWND>=Cell::new(HWND::default());
    static SESSION:RefCell<Session>=RefCell::new(Session::default());
    static FONTS:RefCell<Vec<Font>>=const{RefCell::new(Vec::new())};
    static PENDING_APPS:Cell<Option<usize>>=const{Cell::new(None)};
}

pub fn dialog(msg: &MSG) -> bool {
    let h = WINDOW.get();
    if h.is_invalid() {
        return false;
    }
    unsafe {
        if msg.hwnd != h && !IsChild(h, msg.hwnd).as_bool() {
            return false;
        }
        if page() == DISPLAYS && preferences::save_on_enter(msg) {
            return true;
        }
        if viewport::navigation(msg) {
            return true;
        }
        use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
        let before = matches!(msg.message, WM_KEYDOWN | WM_SYSCHAR).then(|| GetFocus());
        let handled = IsDialogMessageW(h, msg).as_bool();
        if before.is_some_and(|old| old != GetFocus()) {
            viewport::reveal_focus();
        }
        handled
    }
}
unsafe fn control(id: usize) -> HWND {
    GetDlgItem(Some(WINDOW.get()), id as i32).unwrap_or_default()
}
unsafe fn send(id: usize, msg: u32, a: usize, b: isize) -> isize {
    SendMessageW(control(id), msg, Some(WPARAM(a)), Some(LPARAM(b))).0
}
unsafe fn label(id: usize, s: &str) {
    let _ = SetWindowTextW(control(id), &HSTRING::from(s));
}
unsafe fn show(id: usize, on: bool) {
    let _ = ShowWindow(control(id), if on { SW_SHOW } else { SW_HIDE });
}
fn page() -> u32 {
    SESSION.with_borrow(|s| s.section)
}
fn scale(i: i32) -> i32 {
    unsafe { (i * GetDpiForWindow(WINDOW.get()).max(96) as i32 + 48) / 96 }
}

fn options() -> [(&'static str, &'static str); 10] {
    [
        (
            tr!("Power", "Công suất"),
            tr!(
                "Battery and available power meters in watts",
                "Pin và công suất đo được theo watt"
            ),
        ),
        (
            tr!("Temperature", "Nhiệt độ"),
            tr!(
                "Show CPU and GPU temperatures where supported",
                "Hiện nhiệt độ CPU và GPU khi được hỗ trợ"
            ),
        ),
        (
            tr!("Use Fahrenheit", "Dùng độ F"),
            tr!(
                "Show °F instead of °C on all displays",
                "Hiển thị °F thay cho °C trên mọi màn hình"
            ),
        ),
        (
            tr!("Processor utility", "Hiệu năng CPU"),
            tr!(
                "Use speed-adjusted CPU usage instead of busy time",
                "Điều chỉnh theo tốc độ CPU thay vì thời gian bận"
            ),
        ),
        (
            tr!("App ranking", "Xếp hạng ứng dụng"),
            tr!(
                "Compare resource use while the Apps tab is open",
                "So sánh tài nguyên khi mở thẻ Ứng dụng"
            ),
        ),
        (
            tr!("Network speeds", "Tốc độ mạng"),
            tr!(
                "Show download and upload speeds on the taskbar",
                "Hiển thị tốc độ tải xuống và tải lên trên thanh tác vụ"
            ),
        ),
        (
            tr!("CPU core bars", "Thanh từng lõi CPU"),
            tr!(
                "Show activity for each logical processor on the dashboard",
                "Hiển thị hoạt động từng bộ xử lý logic trên bảng điều khiển"
            ),
        ),
        (
            tr!("Disk space (C:)", "Dung lượng ổ C:"),
            tr!(
                "Show used and free space on the dashboard",
                "Hiện dung lượng đã dùng và trống trên bảng điều khiển"
            ),
        ),
        (
            tr!("Spike recorder", "Ghi nhận đợt tăng vọt"),
            tr!(
                "Keep recent spikes and top apps locally (30s before/after)",
                "Lưu các đợt tăng vọt và ứng dụng chính trên máy (30 giây trước/sau)"
            ),
        ),
        (
            tr!("Threshold alerts", "Cảnh báo ngưỡng"),
            tr!(
                "Notify when a critical threshold stays exceeded; requires Spike recorder",
                "Thông báo khi vượt ngưỡng nguy cấp; cần bật Ghi nhận đợt tăng vọt"
            ),
        ),
    ]
}
unsafe fn add(id: usize, class: PCWSTR, s: &str, style: WINDOW_STYLE) -> Result<HWND> {
    CreateWindowExW(
        WINDOW_EX_STYLE(0),
        class,
        &HSTRING::from(s),
        WS_CHILD | style,
        0,
        0,
        0,
        0,
        Some(WINDOW.get()),
        Some(HMENU(id as *mut _)),
        None,
        None,
    )
}
unsafe fn init() -> Result<()> {
    for (i, text) in tabs().iter().enumerate() {
        add(
            NAV + i,
            w!("BUTTON"),
            text,
            WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE((BS_PUSHLIKE | BS_CHECKBOX) as u32),
        )?;
    }
    add(TITLE, w!("STATIC"), "", WS_VISIBLE)?;
    add(
        INFO,
        w!("STATIC"),
        "",
        WS_VISIBLE | WINDOW_STYLE(0x80 /* SS_NOPREFIX */),
    )?;
    // Win32 follows creation order when tabbing through visible controls.
    let add_option = |i: usize| -> Result<()> {
        let (name, note) = options()[i];
        add(
            CHECK + i,
            w!("BUTTON"),
            name,
            WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
        )?;
        add(NOTE + i, w!("STATIC"), note, WINDOW_STYLE(0))?;
        Ok(())
    };
    for i in [0, 1, 7, 4, 5, 8, 9] {
        add_option(i)?;
    }
    preferences::create()?;
    // Advanced options follow the expander. Units follow the source selectors.
    for i in [3, 6, 2] {
        add_option(i)?;
    }
    add(
        SEARCH,
        w!("EDIT"),
        "",
        WS_TABSTOP | WS_BORDER | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
    )?;
    send(SEARCH, EM_SETLIMITTEXT, 255, 0);
    add(
        LIST,
        WC_LISTVIEWW,
        "",
        WS_TABSTOP
            | WS_BORDER
            | WINDOW_STYLE(LVS_REPORT | LVS_OWNERDATA | LVS_SINGLESEL | LVS_SHOWSELALWAYS),
    )?;
    send(
        LIST,
        LVM_SETEXTENDEDLISTVIEWSTYLE,
        0,
        (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize,
    );
    add(
        STATUS,
        w!("STATIC"),
        "",
        WS_VISIBLE | WINDOW_STYLE(0x80 /* SS_NOPREFIX */),
    )?;
    about::create()?;
    fonts();
    localize();
    navigate(0);
    Ok(())
}

unsafe fn localize() {
    SESSION.with_borrow_mut(|s| s.language = Some(i18n::lang()));
    let _ = SetWindowTextW(
        WINDOW.get(),
        &HSTRING::from(tr!("LoadOwl  ·  Settings", "LoadOwl  ·  Cài đặt")),
    );
    for (i, name) in tabs().iter().enumerate() {
        label(NAV + i, name);
    }
    for (i, (name, note)) in options().iter().enumerate() {
        label(CHECK + i, name);
        label(NOTE + i, note);
    }
    send(
        SEARCH,
        EM_SETCUEBANNER,
        1,
        HSTRING::from(tr!("Search…", "Tìm kiếm…")).as_ptr() as isize,
    );
    preferences::localize();
}
unsafe fn fonts() {
    let fonts = vec![
        Font::new(scale(15), 400),
        Font::new(scale(23), 600),
        Font::new(scale(15), 600),
    ];
    for id in (NAV..NAV + PAGES.len())
        .chain(CHECK..CHECK + OPTIONS.len())
        .chain(NOTE..NOTE + OPTIONS.len())
        .chain(TITLE..=STATUS)
        .chain(preferences::controls())
        .chain(about::CONTROLS)
    {
        let index = if id == TITLE {
            1
        } else if id < NOTE
            || id == preferences::START
            || preferences::heading(id)
            || about::heading(id)
        {
            2
        } else {
            0
        };
        send(id, WM_SETFONT, fonts[index].0 .0 as usize, 1);
    }
    FONTS.replace(fonts);
}
fn description_x() -> i32 {
    scale(246)
}

unsafe fn layout() {
    viewport::layout(position_controls);
}

unsafe fn position_controls(r: RECT) {
    let width = r.right - scale(48);
    let place = |id, x, y, w, h| {
        viewport::place(id, x, y, w, h);
    };
    let visible_tabs = PAGES.len() - usize::from(!enabled(APPS));
    let step = (width + scale(8)) / visible_tabs as i32;
    for (slot, i) in (0..PAGES.len())
        .filter(|&i| PAGES[i] != APPS || enabled(APPS))
        .enumerate()
    {
        place(
            NAV + i,
            scale(24) + slot as i32 * step,
            scale(18),
            step - scale(8),
            scale(36),
        );
    }
    place(TITLE, scale(24), scale(72), width, scale(36));
    place(
        INFO,
        scale(24),
        scale(105),
        width,
        scale(if matches!(page(), 0 | DISPLAYS) { 24 } else { 40 }),
    );
    let step = if r.bottom < scale(676) { 30 } else { 33 };
    for (i, row) in [
        (0, 0),
        (1, 1),
        (7, 2),
        (4, 3),
        (5, 4),
        (8, 5),
        (9, 6),
        (3, 10),
        (6, 11),
    ] {
        let y = scale(preferences::general_y(row, step));
        place(CHECK + i, scale(24), y, scale(207), scale(29));
        place(
            NOTE + i,
            description_x(),
            y + scale(5),
            width + scale(24) - description_x(),
            scale(29),
        );
    }
    preferences::layout(width, step);
    about::layout(width, r.bottom);
    place(SEARCH, scale(24), scale(155), width, scale(28));
    place(LIST, scale(24), scale(195), width, r.bottom - scale(277));
    let footer = scale(if page() == APPS {
        68
    } else if step == 30 && matches!(page(), 0 | DISPLAYS) {
        42
    } else {
        48
    });
    let status_width = if page() == ABOUT {
        width - scale(208)
    } else {
        width
    };
    place(STATUS, scale(24), r.bottom - footer, status_width, footer);
}

unsafe fn setup() {
    for (i, flag) in OPTIONS.into_iter().enumerate() {
        send(CHECK + i, BM_SETCHECK, enabled(flag) as usize, 0);
    }
    let _ = EnableWindow(control(CHECK + 2), enabled(TEMPERATURE));
    let _ = EnableWindow(control(CHECK + 9), enabled(RECORDER));
    for (i, flag) in PAGES.into_iter().enumerate() {
        show(NAV + i, flag != APPS || enabled(APPS));
        let _ = EnableWindow(control(NAV + i), flag != APPS || enabled(APPS));
        send(NAV + i, BM_SETCHECK, (page() == flag) as usize, 0);
        let _ = InvalidateRect(Some(control(NAV + i)), None, false);
    }
}
unsafe fn headers() {
    while send(LIST, LVM_DELETECOLUMN, 0, 0) != 0 {}
    if page() != APPS {
        return;
    }
    let (sort, descending) = SESSION.with_borrow(|s| {
        s.view
            .as_ref()
            .map_or((0, false), |v| (v.sort, v.descending))
    });
    for (i, (name, width, right)) in columns().into_iter().enumerate() {
        let title = if i == sort {
            format!("{name} {}", if descending { "↓" } else { "↑" })
        } else {
            name.into()
        };
        let mut wide: Vec<_> = title.encode_utf16().chain([0]).collect();
        let column = LVCOLUMNW {
            mask: LVCF_TEXT | LVCF_WIDTH | LVCF_FMT,
            cx: scale(width),
            pszText: PWSTR(wide.as_mut_ptr()),
            fmt: if right { LVCFMT_RIGHT } else { LVCFMT_LEFT },
            ..Default::default()
        };
        send(LIST, LVM_INSERTCOLUMNW, i, &column as *const _ as isize);
    }
}

unsafe fn navigate(next: u32) {
    preferences::finish_opacity();
    if next == APPS && !enabled(next) {
        return;
    }
    let title = match next {
        APPS => tr!("App ranking", "Xếp hạng ứng dụng"),
        DISPLAYS => tr!("Taskbar", "Tùy chỉnh màn hình"),
        SOURCES => tr!("Hardware sensors", "Cảm biến phần cứng"),
        _ => tr!("General settings", "Cài đặt chung"),
    };
    let help=match next{
        APPS=>tr!("Select a column to sort apps by resource use. Count shows how many instances share the same name.","Chọn một cột để xếp hạng. Số lượng cho biết số phiên bản có cùng tên."),
        DISPLAYS=>tr!("One layout and set of readings for all displays.","Dùng chung bố cục và chỉ số trên mọi màn hình."),
        SOURCES=>tr!("Choose shared sensor sources. Pinned readings stay selected even when unavailable.","Chọn chỉ số dùng trên mọi thanh tác vụ. Nguồn đã ghim vẫn được chọn khi mất dữ liệu."),
        _=>tr!("These settings apply to all displays. Choose shared readings under Taskbar.","Các tùy chọn áp dụng cho mọi màn hình. Tùy chỉnh chỉ số trong Thanh tác vụ."),
    };
    if next != page() {
        viewport::top();
    }
    let active = next == APPS;
    send(LIST, LVM_SETITEMCOUNT, 0, 0);
    SESSION.with_borrow_mut(|s| {
        s.section = next;
        s.rows.clear();
        s.view = active.then(View::new);
        if !active || s.paused {
            s.data = Snapshot::default();
            s.worker = None;
        } else if s.worker.is_none() {
            s.worker = Worker::start();
        }
    });
    setup();
    label(TITLE, title);
    label(INFO, help);
    preferences::show_page(next);
    show(SEARCH, active);
    show(LIST, active);
    label(STATUS, "");
    preferences::sync();
    about::show_page(next == ABOUT);
    label(SEARCH, "");
    headers();
    layout();
    if active {
        render();
    } else if next == 0 {
        label(
            STATUS,
            tr!(
                "Changes are saved automatically on this PC.",
                "Thay đổi được lưu tự động trên máy này."
            ),
        );
    }
}

unsafe fn selected() -> Option<String> {
    let i = send(LIST, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize);
    SESSION.with_borrow(|s| s.rows.get(i as usize).map(|r| r.id.clone()))
}
unsafe fn render() {
    let old = selected();
    let (count,selection,status)=SESSION.with_borrow_mut(|s|{
        let Some(v)=&s.view else{return (0,None,String::new());};
        s.rows=v.rows(&s.data);
        let selection=old.and_then(|id|s.rows.iter().position(|r|r.id==id));
        let text = if s.data.error == Some(Access::Denied) {
            tr!("Windows denied access to app data.", "Windows đã từ chối truy cập dữ liệu ứng dụng.")
        } else if s.data.error.is_some() || s.worker.is_none() {
            tr!("Windows data unavailable", "Không có dữ liệu Windows")
        } else if s.data.sampled.is_none() {
            tr!("Sampling…", "Đang lấy mẫu…")
        } else if s.rows.is_empty() && !v.search.is_empty() {
            tr!("No matching apps. Clear the search to see all apps.",
                "Không có ứng dụng phù hợp. Xóa tìm kiếm để xem tất cả.")
        } else {
            tr!("I/O includes non-disk transfers. — means pending or unavailable. Partial totals omit missing counters.",
                "I/O gồm cả dữ liệu ngoài đĩa. — là chờ hoặc không có dữ liệu. Tổng một phần bỏ số liệu thiếu.")
        };
        let mut status=format!("{}   ·   {text}",s.rows.len());
            if let [Some(read),Some(write)]=s.data.disk{
                status+=&format!("\n{}   ↓ {:.2} MiB/s     ↑ {:.2} MiB/s",tr!("Physical disk · system","Đĩa vật lý · hệ thống"),read/1048576.,write/1048576.);
            }
            if let Some((used, limit)) = crate::with_monitor(|m| m.snap.commit).flatten() {
                if limit > 0 {
                    status += &format!("     ·     {} {:.0}%", tr!("Commit", "Bộ nhớ ảo"), used as f64 / limit as f64 * 100.0);
                }
            }
        (s.rows.len(),selection,status)
    });
    let mut item = LVITEMW {
        stateMask: LIST_VIEW_ITEM_STATE_FLAGS(LVIS_SELECTED.0 | LVIS_FOCUSED.0),
        ..Default::default()
    };
    send(
        LIST,
        LVM_SETITEMSTATE,
        usize::MAX,
        &item as *const _ as isize,
    );
    send(LIST, LVM_SETITEMCOUNT, count, LVSICF_NOSCROLL as isize);
    if let Some(i) = selection {
        item.state = item.stateMask;
        send(LIST, LVM_SETITEMSTATE, i, &item as *const _ as isize);
    }
    let _ = InvalidateRect(Some(control(LIST)), None, false);
    label(STATUS, &status);
}

pub fn preferences_changed() {
    if WINDOW.get().is_invalid() {
        return;
    }
    unsafe {
        if SESSION.with_borrow(|s| s.language != Some(i18n::lang())) {
            localize();
            navigate(page());
        } else {
            setup();
            preferences::show_page(page());
            preferences::sync();
            layout();
        }
    }
}
// Keep the user's query and sort order, but discard the previous sampling
// interval. Restoring the window must never average over the minimized time.
unsafe fn pause_sampling(paused: bool) {
    let changed = SESSION.with_borrow_mut(|s| {
        if s.paused == paused {
            return false;
        }
        s.paused = paused;
        if s.section == APPS {
            s.worker = if paused { None } else { Worker::start() };
            s.data = Snapshot::default();
            s.rows.clear();
        }
        true
    });
    if !changed {
        return;
    }
    if page() == APPS {
        if paused {
            send(LIST, LVM_SETITEMCOUNT, 0, 0);
        } else {
            render();
        }
    } else if !paused {
        refresh();
    }
}

pub(crate) fn update_available() -> bool {
    about::notify()
}

pub(crate) unsafe fn show_update_if_available() {
    if !WINDOW.get().is_invalid() && update_available() {
        navigate(ABOUT);
        let _ = SetFocus(Some(control(NAV + 4)));
    }
}

pub fn refresh() {
    // The monitor tick continues while Settings is closed or minimized.
    unsafe { about::poll() };
    if WINDOW.get().is_invalid() || SESSION.with_borrow(|s| s.paused) {
        return;
    }
    if page() == ABOUT {
        return;
    }
    if page() != APPS {
        unsafe {
            preferences::refresh();
        }

        return;
    }
    let changed = SESSION.with_borrow_mut(|s| {
        if s.worker.is_none() {
            // A transient thread-creation failure must retry without requiring
            // the user to leave and reopen the Apps tab.
            s.worker = Worker::start();
            return false;
        }
        let worker = s.worker.as_ref().unwrap();
        let incoming = worker.output.try_recv();
        let now = Instant::now();
        let interrupted = s.data.sampled.is_some() && !s.data.fresh_at(now);
        match incoming {
            Ok(data) if !interrupted && data.fresh_at(now) => s.data = data,
            Err(TryRecvError::Empty) if !interrupted => return false,
            _ => {
                // A blocked sender can still hold another pre-pause snapshot.
                // Drop the whole queue and start with new CPU, I/O and PDH baselines.
                s.worker = Worker::start();
                s.data = Snapshot::default();
            }
        }
        true
    });
    if changed {
        unsafe { render() };
    }
}

unsafe fn command(h: HWND, id: usize, code: u32) {
    if id == IDCANCEL.0 as usize {
        let _ = DestroyWindow(h);
        return;
    }
    if (NAV..NAV + PAGES.len()).contains(&id) && code == BN_CLICKED {
        let tab = PAGES[id - NAV];
        if page() != tab {
            navigate(tab);
        } else {
            viewport::top();
            layout();
        }
    } else if page() == ABOUT && code == BN_CLICKED && about::CONTROLS.contains(&id) {
        about::click(id);
    } else if (CHECK..CHECK + OPTIONS.len()).contains(&id) && code == BN_CLICKED {
        let flag = OPTIONS[id - CHECK];
        let ok = toggle(flag);
        if flag == RECORDER && !enabled(RECORDER) && enabled(ALERTS) {
            let _ = toggle(ALERTS);
        }
        apply_features();
        if !ok {
            label(
                STATUS,
                tr!(
                    "Windows could not save the change.",
                    "Windows không thể lưu thay đổi."
                ),
            );
        }
    } else if preferences::controls().contains(&id) {
        preferences::command(id, code);
    } else if page() == APPS && id == SEARCH && code == EN_CHANGE {
        let mut buf = [0u16; 256];
        let n = GetWindowTextW(control(SEARCH), &mut buf) as usize;
        SESSION.with_borrow_mut(|s| {
            if let Some(v) = &mut s.view {
                v.search = String::from_utf16_lossy(&buf[..n]).trim().to_lowercase();
            }
        });
        render();
    }
}

pub(crate) unsafe fn apply_features() {
    crate::MONITOR.with_borrow_mut(|m| {
        if let Some(m) = m {
            m.apply_preferences();
        }
    });
    let _ = crate::overlay::sync();
    crate::popup::refresh();
    preferences_changed();
}
unsafe fn notify(l: LPARAM) {
    let hdr = &*(l.0 as *const NMHDR);
    if hdr.idFrom != LIST {
        return;
    }
    match hdr.code {
        LVN_GETDISPINFOW => {
            let item = &mut (*(l.0 as *mut NMLVDISPINFOW)).item;
            if item.mask.contains(LVIF_TEXT) && !item.pszText.is_null() && item.cchTextMax > 0 {
                let cap = item.cchTextMax as usize;
                SESSION.with_borrow(|s| {
                    let cell = s
                        .rows
                        .get(item.iItem as usize)
                        .and_then(|r| r.cells.get(item.iSubItem as usize));
                    let mut n = 0;
                    if let Some(cell) = cell {
                        for c in cell.encode_utf16().take(cap - 1) {
                            *item.pszText.0.add(n) = c;
                            n += 1;
                        }
                    }
                    *item.pszText.0.add(n) = 0;
                });
            }
        }
        LVN_COLUMNCLICK => {
            let i = (*(l.0 as *const NMLISTVIEW)).iSubItem as usize;
            SESSION.with_borrow_mut(|s| {
                if let Some(v) = &mut s.view {
                    if let Some(col) = columns().get(i) {
                        v.descending = if v.sort == i { !v.descending } else { col.2 };
                        v.sort = i;
                    }
                }
            });
            headers();
            render();
        }
        _ => (),
    }
}

// Preserve native focus, accessibility and pointer handling. Only the tab
// and slider surfaces are painted here. Windows draws contrast themes.
unsafe fn draw_control(item: &NMCUSTOMDRAW) -> LRESULT {
    let id = item.hdr.idFrom;
    if item.dwDrawStage != CDDS_PREPAINT
        || (!(NAV..NAV + PAGES.len()).contains(&id) && id != preferences::OPACITY)
        || crate::overlay::skin::system_contrast()
    {
        return LRESULT(0);
    }
    // The trackbar may send an empty rc for CDDS_PREPAINT, especially
    // during WM_PRINTCLIENT. Use its actual bounds for the back buffer.
    let mut bounds = RECT::default();
    if GetClientRect(item.hdr.hwndFrom, &mut bounds).is_err() {
        return LRESULT(0);
    }
    let c = Canvas::new(bounds.right, bounds.bottom);
    let bg = COLORREF(windows::Win32::Graphics::Gdi::GetSysColor(COLOR_BTNFACE));
    c.fill(0, 0, c.w, c.h, bg);
    let blue = rgb(0, 105, 202);
    let focused = windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() == item.hdr.hwndFrom
        && SendMessageW(item.hdr.hwndFrom, WM_QUERYUISTATE, None, None).0 & UISF_HIDEFOCUS as isize
            == 0;
    if id == preferences::OPACITY {
        let mut thumb = RECT::default();
        send(id, TBM_GETTHUMBRECT, 0, &mut thumb as *mut RECT as isize);
        let x = (thumb.left + thumb.right) / 2;
        let y = c.h / 2;
        let r = scale(2);
        let radius = scale(9);
        let active =
            windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(item.hdr.hwndFrom)
                .as_bool();
        let ink = if active { blue } else { rgb(133, 133, 133) };
        let track = |right| RECT {
            left: scale(6),
            top: y - r,
            right,
            bottom: y + r,
        };
        c.rounded(track(c.w - scale(6)), r, rgb(195, 199, 206));
        c.rounded(track(x), r, ink);
        let circle = |r| RECT {
            left: x - r,
            top: y - r,
            right: x + r,
            bottom: y + r,
        };
        let r = radius.min(x).min(c.w - x).max(1);
        c.rounded(circle(r), r, ink);
        let inner = (r - scale(if focused { 4 } else { 2 })).max(1);
        c.rounded(circle(inner), inner, rgb(255, 255, 255));
    } else {
        let selected = PAGES[id - NAV] == page();
        let hot = item.uItemState.contains(CDIS_HOT);
        let rect = |gap| RECT {
            left: gap,
            top: gap,
            right: c.w - gap,
            bottom: c.h - gap,
        };
        c.rounded(
            rect(0),
            scale(5),
            if focused { blue } else { rgb(202, 205, 211) },
        );
        let fill = if selected {
            rgb(220, 235, 253)
        } else if hot {
            rgb(235, 242, 251)
        } else {
            rgb(252, 252, 252)
        };
        c.rounded(rect(if focused { scale(2) } else { 1 }), scale(4), fill);
        if selected {
            c.fill(scale(4), c.h - scale(3), c.w - 2 * scale(4), scale(3), blue);
        }
        let font = Font::new(scale(15), if selected { 600 } else { 400 });
        c.font(&font);
        let raw = tabs()[id - NAV];
        let label = raw.replace('&', "");
        let (w, h) = c.measure(&label);
        let x = (c.w - w) / 2;
        let y = (c.h - h) / 2;
        c.text(x, y, &label, rgb(24, 24, 24));
        if SendMessageW(item.hdr.hwndFrom, WM_QUERYUISTATE, None, None).0
            & UISF_HIDEACCEL as isize == 0
        {
            if let Some((before, key)) = raw.split_once('&') {
                if let Some(letter) = key.chars().next() {
                    let width = c.measure(&letter.to_string()).0;
                    c.fill(x + c.measure(before).0, y + h - 1, width, 1, rgb(24, 24, 24));
                }
            }
        }
        c.release_font();
    }
    c.blit(item.hdc);
    LRESULT(CDRF_SKIPDEFAULT as isize)
}

unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    crate::icon::handle(h, msg, w);
    match msg {
        WM_DRAWITEM if w.0 == about::HERO && l.0 != 0 => {
            about::draw(&*(l.0 as *const DRAWITEMSTRUCT));
            return LRESULT(1);
        }
        WM_DRAWITEM if w.0 == preferences::PREVIEW && l.0 != 0 => {
            preferences::draw(&*(l.0 as *const DRAWITEMSTRUCT));
            return LRESULT(1);
        }
        WM_NOTIFYFORMAT => return LRESULT(NFR_UNICODE as isize),
        WM_GETMINMAXINFO if l.0 != 0 => {
            let info = &mut *(l.0 as *mut MINMAXINFO);
            info.ptMinTrackSize = viewport::minimum(h);
        }
        WM_SIZE if h == WINDOW.get() => {
            let minimized = w.0 == SIZE_MINIMIZED as usize;
            pause_sampling(minimized);
            if !minimized {
                layout();
            }
        }
        WM_DPICHANGED if h == WINDOW.get() && l.0 != 0 => {
            viewport::fit(h, *(l.0 as *const RECT));
            fonts();
            headers();
            layout();
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE if h == WINDOW.get() => {
            viewport::keep_visible(h);
            crate::overlay::skin::invalidate();
            preferences::refresh();
            layout();
        }
        WM_VSCROLL | WM_HSCROLL if l.0 == 0 && h == WINDOW.get() => {
            viewport::scroll_bar(msg, w);
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL if h == WINDOW.get() => {
            viewport::wheel(msg, w);
        }
        WM_HSCROLL if l.0 != 0 && l.0 == control(preferences::OPACITY).0 as isize => {
            preferences::opacity(w.0 as u16 as u32 == TB_THUMBTRACK)
        }
        WM_COMMAND => command(h, w.0 & 65535, (w.0 >> 16) as u32),
        WM_NOTIFY if l.0 != 0 && (*(l.0 as *const NMHDR)).code == NM_CUSTOMDRAW => {
            return draw_control(&*(l.0 as *const NMCUSTOMDRAW))
        }
        WM_NOTIFY if l.0 != 0 => notify(l),
        WM_DESTROY => preferences::finish_opacity(),
        WM_NCDESTROY => {
            preferences::clear();
            viewport::top();
            SESSION.replace(Session::default());
            WINDOW.set(HWND::default());
            FONTS.replace(Vec::new());
            return DefWindowProcW(h, msg, w, l);
        }
        _ => return DefWindowProcW(h, msg, w, l),
    }
    LRESULT(0)
}
pub unsafe fn open_for(display: u64) {
    preferences::select(display);
    open(display);
    if !WINDOW.get().is_invalid() {
        preferences::sync();
    }
}
pub unsafe fn open_apps_for(display: u64, sort: usize) {
    preferences::select(display);
    PENDING_APPS.set(Some(sort));
    open(display);
    let Some(sort) = PENDING_APPS.take() else {
        return;
    };
    if WINDOW.get().is_invalid() {
        return;
    }
    if !enabled(APPS) && !toggle(APPS) {
        label(
            STATUS,
            tr!(
                "Windows could not save the change.",
                "Windows không thể lưu thay đổi."
            ),
        );
        return;
    }
    navigate(APPS);
    SESSION.with_borrow_mut(|s| {
        if let Some(view) = &mut s.view {
            view.sort = sort;
            view.descending = true;
        }
    });
    headers();
    render();
    layout();
}
unsafe fn open(display: u64) {
    if !WINDOW.get().is_invalid() {
        if IsIconic(WINDOW.get()).as_bool() {
            let _ = ShowWindow(WINDOW.get(), SW_RESTORE);
        }
        viewport::keep_visible(WINDOW.get());
        let _ = SetForegroundWindow(WINDOW.get());
        return;
    }
    let Ok(instance) = GetModuleHandleW(None) else {
        return;
    };
    let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_LISTVIEW_CLASSES | ICC_BAR_CLASSES,
    });
    let class = w!("LoadOwl.Settings");
    let _ = RegisterClassW(&WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: instance.into(),
        lpszClassName: class,
        hbrBackground: GetSysColorBrush(COLOR_BTNFACE),
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        ..Default::default()
    });
    let bounds = viewport::initial(display);
    let Ok(h) = CreateWindowExW(
        WS_EX_CONTROLPARENT,
        class,
        &HSTRING::from(tr!("LoadOwl  ·  Settings", "LoadOwl  ·  Cài đặt")),
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        bounds.left,
        bounds.top,
        bounds.right - bounds.left,
        bounds.bottom - bounds.top,
        None,
        None,
        Some(instance.into()),
        None,
    ) else {
        return;
    };
    WINDOW.set(h);
    if init().is_err() {
        let _ = DestroyWindow(h);
        return;
    }
    let _ = ShowWindow(h, SW_SHOW);
    // A hidden startup request can override the first ShowWindow on a
    // top-level frame. Settings is always opened by an explicit user action.
    if !IsWindowVisible(h).as_bool() {
        let _ = ShowWindow(h, SW_RESTORE);
    }
    let _ = SetForegroundWindow(h);
    let _ = SetFocus(Some(control(CHECK)));
}

#[cfg(test)]
pub unsafe fn exercise(menu_change: impl Fn()) {
    assert!(!WINDOW.get().is_invalid());
    assert!(IsWindowVisible(WINDOW.get()).as_bool());
    crate::icon::verify(WINDOW.get());
    preferences::tests::exercise(menu_change);
    assert_eq!(flags(), SENSORS);
    for (i, flag) in PAGES.into_iter().enumerate() {
        assert_eq!(IsWindowVisible(control(NAV + i)).as_bool(), flag != APPS);
    }
    assert!(!IsWindowVisible(control(LIST)).as_bool());
    let click = |id| {
        send(id, BM_CLICK, 0, 0);
    };
    assert_eq!(page(), 0);
    click(NAV + 4);
    assert_eq!(page(), ABOUT);
    about::exercise();
    click(NAV);
    assert!(IsWindowVisible(control(TITLE)).as_bool());
    assert!(!IsWindowVisible(control(CHECK + 3)).as_bool());
    click(preferences::ADVANCED);
    assert!(IsWindowVisible(control(CHECK + 3)).as_bool());
    assert!(IsWindowVisible(control(CHECK + 6)).as_bool());
    for (i, flag) in OPTIONS.into_iter().enumerate() {
        if flag == FAHRENHEIT {
            click(NAV + 2);
        }
        let saved = flags();
        click(CHECK + i);
        assert_eq!(load(), saved ^ flag);
        if flag == CORE_BARS {
            assert_eq!(crate::with_monitor(|m| m.core_bars_active()), Some(true));
        }
        if flag == UTILITY {
            assert_eq!(crate::with_monitor(|m| m.snap.utility), Some(true));
            assert_eq!(crate::with_monitor(|m| m.cpu_hist.len()), Some(0));
        }
        if flag != APPS {
            click(CHECK + i);
        }
        if flag == FAHRENHEIT {
            click(NAV);
        }
    }
    assert_eq!(crate::with_monitor(|m| m.core_bars_active()), Some(false));
    assert!(IsWindowVisible(control(NAV + 3)).as_bool());
    assert_eq!(crate::with_monitor(|m| m.snap.utility), Some(false));
    click(NAV + 3);
    assert_eq!(page(), APPS);
    assert!(IsWindowVisible(control(LIST)).as_bool());
    assert!(IsWindowVisible(control(SEARCH)).as_bool());
    assert!(!IsWindowVisible(control(CHECK)).as_bool());
    let start = std::time::Instant::now();
    while SESSION.with_borrow(|s| s.data.sampled.is_none()) && start.elapsed().as_secs() < 12 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        refresh();
    }
    assert!(send(LIST, LVM_GETITEMCOUNT, 0, 0) > 0);
    let first = SESSION.with_borrow(|s| s.data.sampled);
    while SESSION.with_borrow(|s| s.data.sampled == first) && start.elapsed().as_secs() < 15 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        refresh();
    }
    assert!(SESSION.with_borrow(|s| s.data.apps.iter().any(|p| p.usage.cpu.is_some())));
    let item = LVITEMW {
        state: LVIS_SELECTED,
        stateMask: LVIS_SELECTED,
        ..Default::default()
    };
    send(LIST, LVM_SETITEMSTATE, 0, &item as *const _ as isize);
    assert!(selected().is_some());
    assert!(control(NAV + 5).is_invalid());
    label(SEARCH, "no_such_image_loadowl_test");
    click(NAV + 3);
    assert!(SESSION.with_borrow(|s| s.view.as_ref().is_some_and(|v| !v.search.is_empty())));
    assert_eq!(send(LIST, LVM_GETITEMCOUNT, 0, 0), 0);
    let _ = ShowWindow(WINDOW.get(), SW_MINIMIZE);
    refresh();
    assert!(SESSION.with_borrow(|s| s.paused && s.worker.is_none()
        && s.data.apps.is_empty() && s.rows.is_empty()));
    assert_eq!(send(LIST, LVM_GETITEMCOUNT, 0, 0), 0);
    let _ = ShowWindow(WINDOW.get(), SW_RESTORE);
    assert!(SESSION.with_borrow(|s| !s.paused && s.worker.is_some() && s.data.sampled.is_none()));
    let restored = std::time::Instant::now();
    while SESSION.with_borrow(|s| s.data.sampled.is_none()) && restored.elapsed().as_secs() < 12 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        refresh();
    }
    assert!(SESSION.with_borrow(|s| !s.data.apps.is_empty() && s.data.apps.iter().all(|p| p.usage.cpu.is_none())));
    assert_eq!(send(LIST, LVM_GETITEMCOUNT, 0, 0), 0); // search survived
    label(SEARCH, "");
    assert!(send(LIST, LVM_GETITEMCOUNT, 0, 0) > 0);
    // Simulate the UI waking up to a full queue with an expired sample.
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    SESSION.with_borrow_mut(|s| {
        s.worker.as_mut().unwrap().output = rx;
        let mut old = std::mem::take(&mut s.data);
        old.sampled = Some(Instant::now() - std::time::Duration::from_secs(30));
        old.apps[0].usage.cpu = Some(98.);
        tx.send(old).unwrap();
    });
    refresh();
    assert_eq!(send(LIST, LVM_GETITEMCOUNT, 0, 0), 0);
    assert!(SESSION.with_borrow(|s| s.data.sampled.is_none() && s.worker.is_some()));
    assert!(matches!(
        tx.try_send(Snapshot::default()),
        Err(std::sync::mpsc::TrySendError::Disconnected(_))
    ));
    let restarted = Instant::now();
    while SESSION.with_borrow(|s| s.data.sampled.is_none()) && restarted.elapsed().as_secs() < 12 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        refresh();
    }
    assert!(SESSION.with_borrow(|s| {
        !s.data.apps.is_empty() && s.data.apps.iter().all(|app| {
            app.usage.cpu.is_none() && app.usage.read.is_none() && app.usage.write.is_none()
        })
    }));
    click(NAV);
    assert!(
        SESSION.with_borrow(|s| s.worker.is_none() && s.data.apps.is_empty() && s.rows.is_empty())
    );
    DestroyWindow(WINDOW.get()).unwrap();
    open(0);
    assert_eq!(load(), SENSORS | APPS);
    assert_eq!(send(CHECK + 4, BM_GETCHECK, 0, 0), 1);
    click(NAV + 3);
    let sample = SESSION
        .with_borrow(|s| {
            s.worker
                .as_ref()
                .unwrap()
                .output
                .recv_timeout(std::time::Duration::from_secs(10))
        })
        .unwrap();
    assert!(!sample.apps.is_empty());
    click(NAV);
    click(CHECK + 4);
    assert_eq!(load(), SENSORS);
    DestroyWindow(WINDOW.get()).unwrap();
    assert!(WINDOW.get().is_invalid());
}

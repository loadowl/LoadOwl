//! Native controls and a virtual report list. Sampling lives only for the activity pages.
mod preferences;
mod table;
use crate::i18n;
use crate::{
    features::*,
    gdi::Font,
    inspect::{Snapshot, Worker},
};
use preferences::{DISPLAYS, METRICS, SOURCES};
use std::cell::{Cell, RefCell};
use table::{columns, state_filter, Filter, Id, Row, View};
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
const STATE: usize = 403;
const LIST: usize = 404;
const STATUS: usize = 405;
const PAGES: [u32; 7] = [0, DISPLAYS, METRICS, SOURCES, APPS, PROCESSES, SERVICES];
fn tabs() -> [&'static str; 7] {
    [
        tr!("&General", "&Chung"),
        tr!("&Displays", "&Màn hình"),
        tr!("&Metrics", "C&hỉ số"),
        tr!("&Sensors", "Cảm &biến"),
        tr!("&Apps", "Ứ&ng dụng"),
        tr!("&Processes", "&Tiến trình"),
        tr!("Ser&vices", "&Dịch vụ"),
    ]
}
const OPTIONS: [u32; 8] = [
    POWER,
    TEMPERATURE,
    FAHRENHEIT,
    UTILITY,
    APPS,
    PROCESSES,
    SERVICES,
    NETWORK,
];

#[derive(Default)]
struct Session {
    section: u32,
    language: Option<i18n::Lang>,
    worker: Option<Worker>,
    data: Snapshot,
    rows: Vec<Row>,
    view: Option<View>,
}
thread_local! {
    static WINDOW:Cell<HWND>=Cell::new(HWND::default());
    static SESSION:RefCell<Session>=RefCell::new(Session::default());
    static FONTS:RefCell<Vec<Font>>=const{RefCell::new(Vec::new())};
}

pub fn dialog(msg: &MSG) -> bool {
    let h = WINDOW.get();
    if h.is_invalid() {
        return false;
    }
    unsafe {
        if page() == METRICS && preferences::save_on_enter(msg) {
            return true;
        }
        IsDialogMessageW(h, msg).as_bool()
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
fn activity(section: u32) -> bool {
    matches!(section, APPS | PROCESSES | SERVICES)
}
fn page() -> u32 {
    SESSION.with_borrow(|s| s.section)
}
fn scale(i: i32) -> i32 {
    unsafe { (i * GetDpiForWindow(WINDOW.get()).max(96) as i32 + 48) / 96 }
}

fn options() -> [(&'static str, &'static str); 8] {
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
                "CPU, GPU and thermal zones when supported",
                "CPU, GPU và vùng nhiệt được hỗ trợ"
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
                "Group processes by executable name and rank by resource use",
                "Nhóm theo tên tệp và xếp hạng theo tài nguyên"
            ),
        ),
        (
            tr!("Process inspection", "Kiểm tra tiến trình"),
            tr!(
                "Show individual PIDs and resource usage",
                "Xem PID và tài nguyên của từng tiến trình"
            ),
        ),
        (
            tr!("Service inspection", "Kiểm tra dịch vụ"),
            tr!(
                "List Windows services and shared hosts in read-only mode",
                "Xem các dịch vụ Windows và tiến trình dùng chung"
            ),
        ),
        (
            tr!("Network speeds", "Tốc độ mạng"),
            tr!(
                "Show download and upload speeds on the taskbar",
                "Hiển thị tốc độ tải xuống và tải lên trên thanh tác vụ"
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
    // Keep the units checkbox after the source selectors in the tab order.
    for (i, (name, note)) in options().iter().enumerate().filter(|(i, _)| *i != 2) {
        add(
            CHECK + i,
            w!("BUTTON"),
            name,
            WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
        )?;
        add(NOTE + i, w!("STATIC"), note, WINDOW_STYLE(0))?;
    }
    preferences::create()?;
    add(
        CHECK + 2,
        w!("BUTTON"),
        "",
        WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
    )?;
    add(NOTE + 2, w!("STATIC"), "", WINDOW_STYLE(0))?;
    add(
        SEARCH,
        w!("EDIT"),
        "",
        WS_TABSTOP | WS_BORDER | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
    )?;
    send(SEARCH, EM_SETLIMITTEXT, 255, 0);
    add(
        STATE,
        w!("COMBOBOX"),
        "",
        WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
    )?;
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
    fonts();
    localize();
    navigate(0, Filter::All);
    Ok(())
}

unsafe fn localize() {
    SESSION.with_borrow_mut(|s| s.language = Some(i18n::lang()));
    let _ = SetWindowTextW(
        WINDOW.get(),
        &HSTRING::from(tr!(
            "LoadOwl  ·  Settings and activity",
            "LoadOwl  ·  Cài đặt và hoạt động"
        )),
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
    send(STATE, CB_RESETCONTENT, 0, 0);
    for n in 0..=7 {
        send(
            STATE,
            CB_ADDSTRING,
            0,
            HSTRING::from(state_filter(n)).as_ptr() as isize,
        );
    }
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
    {
        let index = if id == TITLE {
            1
        } else if id < NOTE {
            2
        } else {
            0
        };
        send(id, WM_SETFONT, fonts[index].0 .0 as usize, 1);
    }
    FONTS.replace(fonts);
}
unsafe fn layout() {
    let mut r = RECT::default();
    if GetClientRect(WINDOW.get(), &mut r).is_err() {
        return;
    }
    let width = r.right - scale(48);
    let place = |id, x, y, w, h| {
        let _ = MoveWindow(control(id), x, y, w, h, true);
    };
    let step = (width + scale(8)) / PAGES.len() as i32;
    for i in 0..PAGES.len() {
        place(
            NAV + i,
            scale(24) + i as i32 * step,
            scale(18),
            step - scale(8),
            scale(36),
        );
    }
    place(TITLE, scale(24), scale(72), width, scale(36));
    place(INFO, scale(24), scale(111), width, scale(40));
    for i in 0..OPTIONS.len() {
        if i == 2 {
            continue;
        }
        let row = if i > 2 { i - 1 } else { i };
        let y = scale(146 + row as i32 * 34 + if i >= 4 { 8 } else { 0 });
        place(CHECK + i, scale(24), y, scale(207), scale(29));
        place(
            NOTE + i,
            scale(246),
            y + scale(5),
            width - scale(222),
            scale(29),
        );
    }
    preferences::layout(width);
    let extra = if page() == SERVICES { scale(190) } else { 0 };
    place(SEARCH, scale(24), scale(155), width - extra, scale(28));
    place(
        STATE,
        r.right - scale(202),
        scale(155),
        scale(178),
        scale(260),
    );
    place(LIST, scale(24), scale(195), width, r.bottom - scale(257));
    place(STATUS, scale(24), r.bottom - scale(48), width, scale(46));
}

unsafe fn setup() {
    for (i, flag) in OPTIONS.into_iter().enumerate() {
        send(CHECK + i, BM_SETCHECK, enabled(flag) as usize, 0);
    }
    let _ = EnableWindow(control(CHECK + 2), enabled(TEMPERATURE));
    for (i, flag) in PAGES.into_iter().enumerate() {
        let _ = EnableWindow(control(NAV + i), !activity(flag) || enabled(flag));
        send(NAV + i, BM_SETCHECK, (page() == flag) as usize, 0);
    }
}
unsafe fn headers() {
    while send(LIST, LVM_DELETECOLUMN, 0, 0) != 0 {}
    if !activity(page()) {
        return;
    }
    let (sort, descending) = SESSION.with_borrow(|s| {
        s.view
            .as_ref()
            .map_or((0, false), |v| (v.sort, v.descending))
    });
    for (i, (name, width, right)) in columns(page()).into_iter().enumerate() {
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

unsafe fn navigate(next: u32, filter: Filter) {
    if activity(next) && !enabled(next) {
        return;
    }
    let title = match &filter {
        Filter::App(name) => format!("{}   ·   {name}", tr!("Processes", "Tiến trình")),
        Filter::Host(k) => format!(
            "{}   ·   PID {}",
            if next == SERVICES {
                tr!("Services", "Dịch vụ")
            } else {
                tr!("Process", "Tiến trình")
            },
            k.pid
        ),
        _ => match next {
            APPS => tr!("App ranking", "Xếp hạng ứng dụng"),
            PROCESSES => tr!("Processes", "Tiến trình"),
            SERVICES => tr!("Windows services", "Dịch vụ Windows"),
            DISPLAYS => tr!("Displays and appearance", "Màn hình và giao diện"),
            METRICS => tr!("Taskbar metrics", "Chỉ số trên thanh tác vụ"),
            SOURCES => tr!("Hardware sensors", "Cảm biến phần cứng"),
            _ => tr!("General settings", "Cài đặt chung"),
        }
        .into(),
    };
    let help=match next{
        APPS if enabled(PROCESSES)=>tr!("Double-click an app to see its processes. Select a column to rank by that resource.","Bấm đúp vào ứng dụng để xem tiến trình. Chọn cột để xếp hạng."),
        APPS=>tr!("Select a column to change the ranking. Enable process inspection to open individual instances.","Chọn cột để xếp hạng. Bật kiểm tra tiến trình để xem từng phiên bản."),
        PROCESSES if enabled(SERVICES)=>tr!("Double-click a process to list its services. Select Processes again to clear filters.","Bấm đúp để xem dịch vụ. Chọn lại Tiến trình để xóa bộ lọc."),
        PROCESSES=>tr!("Select a column to sort. Select Processes again to clear filters.","Chọn cột để sắp xếp. Chọn lại Tiến trình để xóa bộ lọc."),
        SERVICES if enabled(PROCESSES)=>tr!("Double-click a running service to see its host. Shared resource use belongs to the host.","Bấm đúp vào dịch vụ đang chạy để xem tiến trình và tài nguyên dùng chung."),
        SERVICES=>tr!("Read-only. Enable process inspection to open a host. In host counts all services sharing its PID.","Chỉ đọc. Bật kiểm tra tiến trình để xem tiến trình chủ. Cùng PID là số dịch vụ dùng chung."),
        DISPLAYS=>tr!("Choose a display to customize its taskbar. Changes apply immediately. Reset affects only this display.","Chọn màn hình để tùy chỉnh thanh tác vụ. Thay đổi và đặt lại chỉ áp dụng cho màn hình này."),
        METRICS=>tr!("Choose which readings appear. Enter warning and critical levels, then save. Leave both boxes empty to turn off alerts.","Hiển thị thay đổi ngay. Lưu ngưỡng để đổi mức cảnh báo và nguy cấp. Để trống cả hai ô để tắt."),
        SOURCES=>tr!("Select the readings used on every taskbar. A pinned source stays selected if it becomes unavailable.","Chọn chỉ số dùng trên mọi thanh tác vụ. Nguồn đã ghim vẫn được chọn khi mất dữ liệu."),
        _=>tr!("These preferences apply to all displays. Choose what appears on each taskbar under Metrics.","Các tùy chọn áp dụng cho mọi màn hình. Chọn nội dung từng thanh tác vụ trong Chỉ số."),
    };
    let active = activity(next);
    send(LIST, LVM_SETITEMCOUNT, 0, 0);
    SESSION.with_borrow_mut(|s| {
        s.section = next;
        s.rows.clear();
        s.view = active.then(|| View::new(next, filter));
        let mask = if active { flags() & INSPECTION } else { 0 };
        if mask == 0 || s.worker.as_ref().is_none_or(|w| w.flags != mask) {
            s.data = Snapshot::default();
            s.worker = Worker::start(mask);
        }
    });
    setup();
    label(TITLE, &title);
    label(INFO, help);
    for i in 0..OPTIONS.len() {
        let visible = if i == 2 { next == SOURCES } else { next == 0 };
        show(CHECK + i, visible);
        show(NOTE + i, visible);
    }
    preferences::show_page(next);
    show(SEARCH, active);
    show(STATE, next == SERVICES);
    show(LIST, active);
    label(STATUS, "");
    preferences::sync(true);
    label(SEARCH, "");
    send(STATE, CB_SETCURSEL, 0, 0);
    headers();
    layout();
    if active {
        render();
    } else if next == 0 {
        label(STATUS,tr!("Activity is sampled only while an activity tab is open. Nothing is saved except your preferences.","Chỉ lấy mẫu khi mở thẻ hoạt động. Chỉ lưu tùy chọn của bạn."));
    }
}

unsafe fn selected() -> Option<Id> {
    let i = send(LIST, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize);
    SESSION.with_borrow(|s| s.rows.get(i as usize).map(|r| r.id.clone()))
}
unsafe fn activate() {
    match selected() {
        Some(Id::App(name)) => navigate(PROCESSES, Filter::App(name)),
        Some(Id::Service(_, Some(key))) => navigate(PROCESSES, Filter::Host(key)),
        Some(Id::Process(Some(key), _)) => navigate(SERVICES, Filter::Host(key)),
        _ => label(
            STATUS,
            tr!(
                "No accessible host for this item.",
                "Không thể truy cập tiến trình chủ."
            ),
        ),
    }
}

unsafe fn render() {
    let old = selected();
    let (count,selection,status)=SESSION.with_borrow_mut(|s|{
        let Some(v)=&s.view else{return (0,None,String::new());};
        let failed=if v.page==SERVICES{s.data.service_error}else{s.data.process_error};
        s.rows=v.rows(&s.data);
        let selection=old.and_then(|id|s.rows.iter().position(|r|r.id==id));
        let text=if failed||s.worker.is_none(){tr!("Windows data unavailable","Không có dữ liệu Windows")}
        else if s.data.sampled.is_none(){tr!("Sampling…","Đang lấy mẫu…")}
        else if v.page==SERVICES{tr!("Services refresh every 5 s. Unavailable means Windows could not return the startup type.","Làm mới mỗi 5 giây. Windows có thể không trả về kiểu khởi động.")}
        else{tr!("I/O includes non-disk transfers. — means pending or unavailable. Partial totals omit missing counters.","I/O gồm cả dữ liệu ngoài đĩa. — là chờ hoặc không có dữ liệu. Tổng một phần bỏ số liệu thiếu.")};
        let mut status=format!("{}   ·   {text}",s.rows.len());
        if v.page!=SERVICES{
            if let [Some(read),Some(write)]=s.data.disk{
                status+=&format!("\n{}   ↓ {:.2} MiB/s     ↑ {:.2} MiB/s",tr!("Physical disk · system","Đĩa vật lý · hệ thống"),read/1048576.,write/1048576.);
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
            navigate(page(), Filter::All);
        } else {
            setup();
            preferences::sync(false);
        }
    }
}
pub fn refresh() {
    if WINDOW.get().is_invalid() {
        return;
    }
    if !activity(page()) {
        unsafe {
            preferences::refresh();
        }

        return;
    }
    let changed = SESSION.with_borrow_mut(|s| {
        let Some(worker) = &s.worker else {
            return false;
        };
        if let Ok(data) = worker.output.try_recv() {
            s.data = data;
            return true;
        }
        if s.data.sampled.is_some_and(|t| t.elapsed().as_secs() > 10) {
            s.data = Snapshot {
                process_error: true,
                service_error: true,
                ..Default::default()
            };
            return true;
        }
        false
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
        navigate(PAGES[id - NAV], Filter::All);
    } else if (CHECK..CHECK + OPTIONS.len()).contains(&id) && code == BN_CLICKED {
        let ok = toggle(OPTIONS[id - CHECK]);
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
    } else if activity(page())
        && ((id == SEARCH && code == EN_CHANGE) || (id == STATE && code == CBN_SELCHANGE))
    {
        let mut buf = [0u16; 256];
        let n = GetWindowTextW(control(SEARCH), &mut buf) as usize;
        let state = send(STATE, CB_GETCURSEL, 0, 0).max(0) as u32;
        SESSION.with_borrow_mut(|s| {
            if let Some(v) = &mut s.view {
                v.search = String::from_utf16_lossy(&buf[..n]).trim().to_lowercase();
                v.state = state;
            }
        });
        render();
    }
}

unsafe fn apply_features() {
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
                    if let Some(col) = columns(v.page).get(i) {
                        v.descending = if v.sort == i { !v.descending } else { col.2 };
                        v.sort = i;
                    }
                }
            });
            headers();
            render();
        }
        NM_DBLCLK | NM_RETURN => activate(),
        _ => (),
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    crate::icon::handle(h, msg, w);
    match msg {
        WM_DRAWITEM if w.0 == preferences::PREVIEW && l.0 != 0 => {
            preferences::draw(&*(l.0 as *const DRAWITEMSTRUCT));
            return LRESULT(1);
        }
        WM_NOTIFYFORMAT => return LRESULT(NFR_UNICODE as isize),
        WM_GETMINMAXINFO => {
            let info = &mut *(l.0 as *mut MINMAXINFO);
            let dpi = GetDpiForWindow(h).max(96) as i32;
            info.ptMinTrackSize = POINT {
                x: 760 * dpi / 96,
                y: 560 * dpi / 96,
            };
        }
        WM_SIZE if h == WINDOW.get() && w.0 != SIZE_MINIMIZED as usize => layout(),
        WM_DPICHANGED if h == WINDOW.get() => {
            let r = &*(l.0 as *const RECT);
            let _ = SetWindowPos(
                h,
                None,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            fonts();
            headers();
            layout();
        }
        WM_COMMAND => command(h, w.0 & 65535, (w.0 >> 16) as u32),
        WM_NOTIFY if l.0 != 0 => notify(l),
        WM_NCDESTROY => {
            preferences::clear();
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
    open();
    preferences::sync(true);
}
unsafe fn open() {
    if !WINDOW.get().is_invalid() {
        let _ = ShowWindow(WINDOW.get(), SW_RESTORE);
        let _ = SetForegroundWindow(WINDOW.get());
        return;
    }
    let Ok(instance) = GetModuleHandleW(None) else {
        return;
    };
    let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_LISTVIEW_CLASSES,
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
    let Ok(h) = CreateWindowExW(
        WS_EX_CONTROLPARENT,
        class,
        &HSTRING::from(tr!(
            "LoadOwl  ·  Settings and activity",
            "LoadOwl  ·  Cài đặt và hoạt động"
        )),
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        975,
        630,
        None,
        None,
        Some(instance.into()),
        None,
    ) else {
        return;
    };
    WINDOW.set(h);
    let _ = SetWindowPos(
        h,
        None,
        0,
        0,
        scale(975),
        scale(630),
        SWP_NOMOVE | SWP_NOZORDER,
    );
    if init().is_err() {
        let _ = DestroyWindow(h);
        return;
    }
    let _ = ShowWindow(h, SW_SHOW);
    let _ = SetForegroundWindow(h);
    let _ = SetFocus(Some(control(CHECK)));
}

#[cfg(test)]
pub unsafe fn exercise(menu_change: impl Fn()) {
    assert!(!WINDOW.get().is_invalid());
    crate::icon::verify(WINDOW.get());
    preferences::tests::exercise(menu_change);
    assert_eq!(flags(), SENSORS);
    for i in 0..PAGES.len() {
        assert!(IsWindowVisible(control(NAV + i)).as_bool());
    }
    assert!(!IsWindowVisible(control(LIST)).as_bool());
    let click = |id| {
        send(id, BM_CLICK, 0, 0);
    };
    click(NAV + 4);
    assert_eq!(page(), 0);
    for (i, flag) in OPTIONS.into_iter().enumerate() {
        if flag == FAHRENHEIT {
            click(NAV + 3);
        }
        let saved = flags();
        click(CHECK + i);
        assert_eq!(load(), saved ^ flag);
        if flag == UTILITY {
            assert_eq!(crate::with_monitor(|m| m.snap.utility), Some(true));
            assert_eq!(crate::with_monitor(|m| m.cpu_hist.len()), Some(0));
        }
        if !activity(flag) {
            click(CHECK + i);
        }
        if flag == FAHRENHEIT {
            click(NAV);
        }
    }
    assert_eq!(crate::with_monitor(|m| m.snap.utility), Some(false));
    click(NAV + 4);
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
    assert!(SESSION.with_borrow(|s| s.data.processes.iter().any(|p| p.usage.cpu.is_some())));
    let item = LVITEMW {
        state: LVIS_SELECTED,
        stateMask: LVIS_SELECTED,
        ..Default::default()
    };
    send(LIST, LVM_SETITEMSTATE, 0, &item as *const _ as isize);
    let Some(Id::App(name)) = selected() else {
        panic!("missing first app");
    };
    activate();
    assert_eq!(page(), PROCESSES);
    assert!(SESSION.with_borrow(
        |s| !s.rows.is_empty() && s.rows.iter().all(|r| r.cells[0].to_lowercase() == name)
    ));
    click(NAV + 5);
    assert_eq!(page(), PROCESSES);
    label(SEARCH, "no_such_image_loadowl_test");
    assert_eq!(send(LIST, LVM_GETITEMCOUNT, 0, 0), 0);
    click(NAV + 6);
    assert_eq!(page(), SERVICES);
    assert!(send(LIST, LVM_GETITEMCOUNT, 0, 0) > 0);
    click(NAV);
    assert!(SESSION.with_borrow(|s| s.worker.is_none()
        && s.data.processes.is_empty()
        && s.data.services.is_empty()
        && s.rows.is_empty()));
    for i in 4..7 {
        click(CHECK + i);
    }
    assert_eq!(load(), SENSORS);
    click(CHECK + 6);
    click(NAV + 6);
    assert!(SESSION.with_borrow(|s| s.worker.as_ref().unwrap().flags == SERVICES));
    DestroyWindow(WINDOW.get()).unwrap();
    assert!(SESSION.with_borrow(|s| s.worker.is_none()));
    open();
    assert_eq!(load(), SENSORS | SERVICES);
    assert_eq!(send(CHECK + 6, BM_GETCHECK, 0, 0), 1);
    click(CHECK + 6);
    click(CHECK + 4);
    click(NAV + 4);
    let sample = SESSION
        .with_borrow(|s| {
            s.worker
                .as_ref()
                .unwrap()
                .output
                .recv_timeout(std::time::Duration::from_secs(10))
        })
        .unwrap();
    assert!(!sample.processes.is_empty() && sample.services.is_empty());
    click(NAV);
    click(CHECK + 4);
    assert_eq!(load(), SENSORS);
    DestroyWindow(WINDOW.get()).unwrap();
    assert!(WINDOW.get().is_invalid());
}

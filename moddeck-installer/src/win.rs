//! The window and the few system services the interface needs, straight from the Win32 API.
use crate::ui::{Action, Cursor, Key, Ui, HEIGHT, WIDTH};
use crate::{install, jpeg};
use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

type Handle = *mut c_void;
type Wide = *const u16;

#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: i32,
    y: i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Bounds {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
#[repr(C)]
struct Msg {
    window: Handle,
    message: u32,
    w: usize,
    l: isize,
    time: u32,
    at: Point,
    private: u32,
}
#[repr(C)]
struct WindowClass {
    size: u32,
    style: u32,
    proc: extern "system" fn(Handle, u32, usize, isize) -> isize,
    class_extra: i32,
    window_extra: i32,
    instance: Handle,
    icon: Handle,
    cursor: Handle,
    brush: Handle,
    menu: Wide,
    name: Wide,
    small_icon: Handle,
}
#[repr(C)]
struct PaintInfo {
    dc: Handle,
    erase: i32,
    area: Bounds,
    restore: i32,
    update: i32,
    reserved: [u8; 32],
}
#[repr(C)]
struct BitmapInfo {
    size: u32,
    w: i32,
    h: i32,
    planes: u16,
    bits: u16,
    compression: u32,
    image_size: u32,
    ppm: [i32; 2],
    colors: [u32; 3],
}
#[repr(C)]
struct MonitorInfo {
    size: u32,
    monitor: Bounds,
    work: Bounds,
    flags: u32,
}
#[repr(C)]
struct TrackMouse {
    size: u32,
    flags: u32,
    window: Handle,
    hover: u32,
}
#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(class: *const WindowClass) -> u16;
    fn CreateWindowExW(ex: u32, class: Wide, title: Wide, style: u32, x: i32, y: i32, w: i32, h: i32, parent: Handle, menu: Handle, instance: Handle, param: Handle) -> Handle;
    fn DefWindowProcW(w: Handle, m: u32, wp: usize, lp: isize) -> isize;
    fn PeekMessageW(m: *mut Msg, w: Handle, min: u32, max: u32, remove: u32) -> i32;
    fn TranslateMessage(m: *const Msg) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
    fn PostQuitMessage(code: i32);
    fn DestroyWindow(w: Handle) -> i32;
    fn ShowWindow(w: Handle, how: i32) -> i32;
    fn SetForegroundWindow(w: Handle) -> i32;
    fn IsIconic(w: Handle) -> i32;
    fn SetWindowPos(w: Handle, after: Handle, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    fn MonitorFromWindow(w: Handle, flags: u32) -> Handle;
    fn GetMonitorInfoW(m: Handle, info: *mut MonitorInfo) -> i32;
    fn LoadCursorW(instance: Handle, name: usize) -> Handle;
    fn LoadImageW(instance: Handle, name: usize, kind: u32, w: i32, h: i32, flags: u32) -> Handle;
    fn GetSystemMetrics(index: i32) -> i32;
    fn SetCursor(c: Handle) -> Handle;
    fn SetCapture(w: Handle) -> Handle;
    fn ReleaseCapture() -> i32;
    fn TrackMouseEvent(t: *mut TrackMouse) -> i32;
    fn ScreenToClient(w: Handle, p: *mut Point) -> i32;
    fn GetKeyState(key: i32) -> i16;
    fn BeginPaint(w: Handle, p: *mut PaintInfo) -> Handle;
    fn EndPaint(w: Handle, p: *const PaintInfo) -> i32;
    fn GetDC(w: Handle) -> Handle;
    fn ReleaseDC(w: Handle, dc: Handle) -> i32;
    fn SetTimer(w: Handle, id: usize, ms: u32, f: Handle) -> usize;
    fn KillTimer(w: Handle, id: usize) -> i32;
    fn OpenClipboard(w: Handle) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn GetClipboardData(format: u32) -> Handle;
    fn SetClipboardData(format: u32, data: Handle) -> Handle;
}
#[link(name = "gdi32")]
extern "system" {
    fn SetDIBitsToDevice(dc: Handle, x: i32, y: i32, w: u32, h: u32, sx: i32, sy: i32, start: u32, lines: u32, bits: *const u32, info: *const BitmapInfo, usage: u32) -> i32;
    fn CreateFontW(h: i32, w: i32, esc: i32, ori: i32, weight: i32, i: u32, u: u32, s: u32, charset: u32, out: u32, clip: u32, quality: u32, pitch: u32, face: Wide) -> Handle;
    fn CreateCompatibleDC(dc: Handle) -> Handle;
    fn DeleteDC(dc: Handle) -> i32;
    fn SelectObject(dc: Handle, o: Handle) -> Handle;
    fn DeleteObject(o: Handle) -> i32;
    fn GetFontData(dc: Handle, table: u32, offset: u32, out: *mut u8, len: u32) -> u32;
    fn GetDeviceCaps(dc: Handle, index: i32) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: Wide) -> Handle;
    fn GetProcAddress(module: Handle, name: *const u8) -> *mut c_void;
    fn GetDiskFreeSpaceExW(dir: Wide, available: *mut u64, total: *mut u64, free: *mut u64) -> i32;
    fn SetErrorMode(mode: u32) -> u32;
    fn GlobalAlloc(flags: u32, bytes: usize) -> Handle;
    fn GlobalLock(h: Handle) -> *mut u16;
    fn GlobalUnlock(h: Handle) -> i32;
    fn GlobalSize(h: Handle) -> usize;
}
#[link(name = "dwmapi")]
extern "system" {
    fn DwmExtendFrameIntoClientArea(w: Handle, margins: *const Bounds) -> i32;
    fn DwmSetWindowAttribute(w: Handle, attribute: u32, value: *const u32, size: u32) -> i32;
    fn DwmFlush() -> i32;
}
#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: Handle, flags: u32) -> i32;
    fn CoCreateInstance(class: *const Guid, outer: Handle, context: u32, interface: *const Guid, out: *mut Handle) -> i32;
    fn CoTaskMemFree(p: Handle);
}
#[link(name = "shell32")]
extern "system" {
    fn SHCreateItemFromParsingName(path: Wide, bind: Handle, interface: *const Guid, out: *mut Handle) -> i32;
}

/// Set when Windows itself rounds the window corners (Windows 11).
pub static ROUNDED: AtomicBool = AtomicBool::new(false);

struct App {
    ui: Ui,
    last: Instant,
    /// The first half of a surrogate pair typed into the path field.
    surrogate: Option<u16>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Runs `f` unless the app is not ready or is already busy further up the stack.
fn with<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

// ---- Services for the interface ---------------------------------------------------------

pub fn default_folder() -> String {
    let root = std::env::var("ProgramW6432").or_else(|_| std::env::var("ProgramFiles"));
    install::inside(&root.unwrap_or_else(|_| r"C:\Program Files".into()))
}

/// Bytes available on a drive, or None if it cannot be read.
pub fn free_space(root: &str) -> Option<u64> {
    let mut free = 0;
    (unsafe { GetDiskFreeSpaceExW(wide(root).as_ptr(), &mut free, null_mut(), null_mut()) } != 0).then_some(free)
}

/// The file of Segoe UI, for characters the brand font lacks.
pub fn system_font() -> Option<Vec<u8>> {
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let font = CreateFontW(-16, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 0, 0, wide("Segoe UI").as_ptr());
        let old = SelectObject(dc, font);
        let size = GetFontData(dc, 0, 0, null_mut(), 0);
        let mut data = Vec::new();
        if size != u32::MAX && size > 0 {
            data = vec![0; size as usize];
            if GetFontData(dc, 0, 0, data.as_mut_ptr(), size) != size {
                data.clear();
            }
        }
        SelectObject(dc, old);
        DeleteObject(font);
        DeleteDC(dc);
        (!data.is_empty()).then_some(data)
    }
}

const UNICODE_TEXT: u32 = 13;

pub fn clipboard() -> Option<String> {
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return None;
        }
        let data = GetClipboardData(UNICODE_TEXT);
        let text = (!data.is_null()).then(|| GlobalLock(data)).filter(|p| !p.is_null()).map(|p| {
            let all = std::slice::from_raw_parts(p, GlobalSize(data) / 2);
            let text = String::from_utf16_lossy(all.split(|&c| c == 0).next().unwrap_or(&[]));
            GlobalUnlock(data);
            text
        });
        CloseClipboard();
        text
    }
}

pub fn set_clipboard(text: &str) {
    let text = wide(text);
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return;
        }
        EmptyClipboard();
        let memory = GlobalAlloc(2, text.len() * 2);
        if !memory.is_null() {
            GlobalLock(memory).copy_from_nonoverlapping(text.as_ptr(), text.len());
            GlobalUnlock(memory);
            SetClipboardData(UNICODE_TEXT, memory);
        }
        CloseClipboard();
    }
}

const FILE_OPEN_DIALOG: Guid = Guid(0xdc1c5a9c, 0xe88a, 0x4dde, [0xa5, 0xa1, 0x60, 0xf8, 0x2a, 0x20, 0xae, 0xf7]);
const I_FILE_OPEN_DIALOG: Guid = Guid(0xd57c7288, 0xd4ad, 0x4768, [0xbe, 0x02, 0x9d, 0x96, 0x95, 0x32, 0xd9, 0x60]);
const I_SHELL_ITEM: Guid = Guid(0x43826d1e, 0xe718, 0x42ee, [0xbc, 0x55, 0xa1, 0xe2, 0x61, 0xc3, 0x7b, 0xfe]);

/// Calls method number `$slot` of a COM object.
macro_rules! com {
    ($object:expr, $slot:expr $(, $arg:expr => $type:ty)*) => {{
        let object: Handle = $object;
        let table = *(object as *const *const Handle);
        let method: extern "system" fn(Handle $(, $type)*) -> i32 = std::mem::transmute(*table.add($slot));
        method(object $(, $arg)*)
    }};
}
const RELEASE: usize = 2;

/// The standard Windows folder picker.
fn pick_folder(owner: Handle, current: &str) -> Option<String> {
    unsafe {
        let mut dialog = null_mut();
        if CoCreateInstance(&FILE_OPEN_DIALOG, null_mut(), 1, &I_FILE_OPEN_DIALOG, &mut dialog) < 0 {
            return None;
        }
        // SetOptions: pick folders | file system only | path must exist
        com!(dialog, 9, 0x20 | 0x40 | 0x800 => u32);
        com!(dialog, 17, wide("Choose where to install Moddeck").as_ptr() => Wide);
        // Open at the nearest folder that already exists.
        let start = std::path::Path::new(current).ancestors().find(|p| p.is_dir());
        if let Some(start) = start {
            let mut item = null_mut();
            let path = wide(&start.to_string_lossy());
            if SHCreateItemFromParsingName(path.as_ptr(), null_mut(), &I_SHELL_ITEM, &mut item) >= 0 {
                com!(dialog, 12, item => Handle); // SetFolder
                com!(item, RELEASE);
            }
        }
        let mut chosen = None;
        if com!(dialog, 3, owner => Handle) >= 0 {
            let mut item: Handle = null_mut();
            if com!(dialog, 20, &mut item => *mut Handle) >= 0 {
                let mut name: *mut u16 = null_mut();
                // GetDisplayName(SIGDN_FILESYSPATH)
                if com!(item, 5, 0x80058000 => u32, &mut name => *mut *mut u16) >= 0 {
                    let length = (0..).take_while(|&i| *name.add(i) != 0).count();
                    chosen = Some(String::from_utf16_lossy(std::slice::from_raw_parts(name, length)));
                    CoTaskMemFree(name.cast());
                }
                com!(item, RELEASE);
            }
        }
        com!(dialog, RELEASE);
        chosen
    }
}

// ---- Window -----------------------------------------------------------------------------

const STYLE: u32 = 0x80000000 | 0x00C00000 | 0x00080000 | 0x00020000; // popup, caption, system menu, minimize
const TIMER: usize = 1;

pub fn run() {
    unsafe {
        SetErrorMode(1); // no "insert a disk" boxes while checking drives
        CoInitializeEx(null_mut(), 2 | 4);
        let _gdi = jpeg::start();
        let instance = GetModuleHandleW(null());
        let icon = |w, h| LoadImageW(instance, 1, 1, GetSystemMetrics(w), GetSystemMetrics(h), 0);
        let name = wide("ModdeckSetup");
        let class = WindowClass {
            size: size_of::<WindowClass>() as u32,
            style: 8, // double clicks
            proc: window_proc,
            class_extra: 0,
            window_extra: 0,
            instance,
            icon: icon(11, 12),
            cursor: null_mut(),
            brush: null_mut(),
            menu: null(),
            name: name.as_ptr(),
            small_icon: icon(49, 50),
        };
        RegisterClassExW(&class);
        let window = CreateWindowExW(0, name.as_ptr(), wide("Moddeck Setup").as_ptr(), STYLE, 0, 0, 960, 640, null_mut(), null_mut(), instance, null_mut());
        if window.is_null() {
            return;
        }
        // Dark frame, rounded corners on Windows 11 and the system shadow everywhere.
        DwmSetWindowAttribute(window, 20, &1, 4);
        ROUNDED.store(DwmSetWindowAttribute(window, 33, &2, 4) >= 0, Ordering::Relaxed);
        DwmSetWindowAttribute(window, 34, &0x003a2c30, 4);
        DwmExtendFrameIntoClientArea(window, &Bounds { left: 0, top: 0, right: 1, bottom: 0 });

        let mut info: MonitorInfo = zeroed();
        info.size = size_of::<MonitorInfo>() as u32;
        GetMonitorInfoW(MonitorFromWindow(window, 1), &mut info);
        let work = info.work;
        let scale = fit(window_dpi(window), work);
        let (w, h) = ((WIDTH * scale).round() as i32, (HEIGHT * scale).round() as i32);
        let mut ui = Ui::new(scale);
        ui.tick(0.0);
        APP.with(|a| *a.borrow_mut() = Some(App { ui, last: Instant::now(), surrogate: None }));
        let (x, y) = ((work.left + work.right - w) / 2, (work.top + work.bottom - h) / 2);
        SetWindowPos(window, null_mut(), x, y, w, h, 0x4 | 0x20); // no z-order change, new frame
        ShowWindow(window, 5);
        SetForegroundWindow(window);

        let mut msg: Msg = zeroed();
        loop {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, 1) != 0 {
                if msg.message == 0x12 {
                    return;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if IsIconic(window) != 0 {
                std::thread::sleep(Duration::from_millis(60));
            }
            let started = Instant::now();
            frame(window);
            // Follow the display, but no faster than about 70 frames a second.
            if DwmFlush() < 0 || started.elapsed() < Duration::from_millis(14) {
                std::thread::sleep(Duration::from_millis(14).saturating_sub(started.elapsed()));
            }
        }
    }
}

/// The window's DPI. GetDpiForWindow exists only on Windows 10 1607+, so it is
/// resolved at run time; on older Windows the system DPI stands in. This keeps the
/// program from failing to start with "entry point GetDpiForWindow not found".
unsafe fn window_dpi(window: Handle) -> u32 {
    let user32 = GetModuleHandleW(wide("user32.dll").as_ptr());
    if !user32.is_null() {
        let proc = GetProcAddress(user32, b"GetDpiForWindow\0".as_ptr());
        if !proc.is_null() {
            let get: extern "system" fn(Handle) -> u32 = std::mem::transmute(proc);
            let dpi = get(window);
            if dpi != 0 {
                return dpi;
            }
        }
    }
    let dc = GetDC(null_mut());
    let dpi = GetDeviceCaps(dc, 88); // LOGPIXELSX
    ReleaseDC(null_mut(), dc);
    if dpi > 0 { dpi as u32 } else { 96 }
}

/// The monitor's scale, reduced if the window would not fit on the screen.
fn fit(dpi: u32, work: Bounds) -> f32 {
    let (w, h) = ((work.right - work.left) as f32, (work.bottom - work.top) as f32);
    let most = (w / (WIDTH + 24.0)).min(h / (HEIGHT + 24.0));
    (dpi.max(96) as f32 / 96.0).min(most).max(0.6)
}

fn frame(window: Handle) {
    with(|app| {
        let now = Instant::now();
        let dt = (now - app.last).as_secs_f32().min(0.1);
        app.last = now;
        app.ui.tick(dt);
        unsafe {
            let dc = GetDC(window);
            present(dc, &app.ui);
            ReleaseDC(window, dc);
        }
    });
}

unsafe fn present(dc: Handle, ui: &Ui) {
    let (pixels, w, h) = ui.pixels();
    let mut info: BitmapInfo = zeroed();
    info.size = 40;
    (info.w, info.h) = (w as i32, -(h as i32)); // top-down
    (info.planes, info.bits) = (1, 32);
    SetDIBitsToDevice(dc, 0, 0, w as u32, h as u32, 0, 0, 0, h as u32, pixels.as_ptr(), &info, 0);
}

/// Runs outside of `with`, because each of these sends messages back to the window.
unsafe fn perform(window: Handle, action: Option<Action>) {
    match action {
        Some(Action::Minimize) => {
            ShowWindow(window, 6);
        }
        Some(Action::Close) => {
            DestroyWindow(window);
        }
        Some(Action::Browse) => {
            let current = with(|a| a.ui.folder()).unwrap_or_default();
            SetTimer(window, TIMER, 16, null_mut());
            let chosen = pick_folder(window, &current);
            KillTimer(window, TIMER);
            if let Some(folder) = chosen {
                with(|a| a.ui.set_path(&install::inside(&folder)));
            }
        }
        None => {}
    }
}

fn logical(app: &App, l: isize) -> (f32, f32) {
    let scale = app.ui.pixels().1 as f32 / WIDTH;
    ((l as i16 as f32 + 0.5) / scale, ((l >> 16) as i16 as f32 + 0.5) / scale)
}

extern "system" fn window_proc(window: Handle, message: u32, w: usize, l: isize) -> isize {
    unsafe {
        let shift = || GetKeyState(0x10) < 0;
        let ctrl = || GetKeyState(0x11) < 0 && GetKeyState(0x12) >= 0;
        match message {
            // WM_DESTROY
            0x02 => {
                PostQuitMessage(0);
                0
            }
            // WM_PAINT
            0x0F => {
                let mut info: PaintInfo = zeroed();
                let dc = BeginPaint(window, &mut info);
                with(|a| present(dc, &a.ui));
                EndPaint(window, &info);
                0
            }
            // WM_ERASEBKGND
            0x14 => 1,
            // WM_SETCURSOR over the client area
            0x20 if l & 0xffff == 1 => {
                let name = match with(|a| a.ui.cursor()).unwrap_or(Cursor::Arrow) {
                    Cursor::Arrow => 32512,
                    Cursor::Text => 32513,
                    Cursor::Hand => 32649,
                };
                SetCursor(LoadCursorW(null_mut(), name));
                1
            }
            // WM_NCCALCSIZE: the whole window is ours, no system caption
            0x83 if w != 0 => 0,
            // WM_NCACTIVATE: keep Windows from painting its caption
            0x86 => DefWindowProcW(window, message, w, -1),
            // WM_NCHITTEST
            0x84 => {
                let mut p = Point { x: l as i16 as i32, y: (l >> 16) as i16 as i32 };
                ScreenToClient(window, &mut p);
                let at = (p.x & 0xffff | p.y << 16) as isize;
                let drag = with(|a| {
                    let (x, y) = logical(a, at);
                    a.ui.is_drag_area(x, y)
                });
                if drag == Some(true) { 2 } else { 1 }
            }
            // WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE: Windows runs its own loop while dragging
            0x231 => {
                SetTimer(window, TIMER, 16, null_mut());
                0
            }
            0x232 => {
                KillTimer(window, TIMER);
                0
            }
            // WM_TIMER
            0x113 => {
                frame(window);
                0
            }
            // WM_MOUSEMOVE
            0x200 => {
                TrackMouseEvent(&mut TrackMouse { size: size_of::<TrackMouse>() as u32, flags: 2, window, hover: 0 });
                with(|a| {
                    let (x, y) = logical(a, l);
                    a.ui.mouse_move(x, y);
                });
                0
            }
            // WM_MOUSELEAVE
            0x2A3 => {
                with(|a| a.ui.mouse_move(-1.0, -1.0));
                0
            }
            // WM_LBUTTONDOWN, WM_LBUTTONDBLCLK
            0x201 | 0x203 => {
                SetCapture(window);
                with(|a| {
                    let (x, y) = logical(a, l);
                    a.ui.mouse_down(x, y, shift(), message == 0x203);
                });
                0
            }
            // WM_LBUTTONUP
            0x202 => {
                ReleaseCapture();
                let action = with(|a| {
                    let (x, y) = logical(a, l);
                    a.ui.mouse_up(x, y)
                });
                perform(window, action.flatten());
                0
            }
            // WM_KEYDOWN
            0x100 => {
                let key = match w {
                    0x08 => Key::Backspace,
                    0x09 => Key::Tab,
                    0x0D => Key::Enter,
                    0x20 => Key::Space,
                    0x23 => Key::End,
                    0x24 => Key::Home,
                    0x25 => Key::Left,
                    0x27 => Key::Right,
                    0x2E => Key::Delete,
                    0x41 if ctrl() => Key::SelectAll,
                    0x43 if ctrl() => Key::Copy,
                    0x56 if ctrl() => Key::Paste,
                    0x58 if ctrl() => Key::Cut,
                    _ => return DefWindowProcW(window, message, w, l),
                };
                let action = with(|a| a.ui.key(key, shift()));
                perform(window, action.flatten());
                0
            }
            // WM_CHAR, in UTF-16 units
            0x102 => {
                with(|a| {
                    let unit = w as u16;
                    let units = match a.surrogate.take() {
                        Some(high) => vec![high, unit],
                        None if (0xD800..0xDC00).contains(&unit) => return a.surrogate = Some(unit),
                        None => vec![unit],
                    };
                    char::decode_utf16(units).flatten().for_each(|c| a.ui.character(c));
                });
                0
            }
            // WM_DPICHANGED: moved to a monitor with another scale
            0x2E0 => {
                let r = *(l as *const Bounds);
                let mut info: MonitorInfo = zeroed();
                info.size = size_of::<MonitorInfo>() as u32;
                GetMonitorInfoW(MonitorFromWindow(window, 2), &mut info);
                let scale = fit((w & 0xffff) as u32, info.work);
                with(|a| {
                    a.ui.set_scale(scale);
                    a.ui.tick(0.0);
                });
                SetWindowPos(window, null_mut(), r.left, r.top, (WIDTH * scale).round() as i32, (HEIGHT * scale).round() as i32, 0x4 | 0x10);
                0
            }
            _ => DefWindowProcW(window, message, w, l),
        }
    }
}

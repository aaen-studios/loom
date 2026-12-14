//! The mouse and keys on Windows (pc_control.rs): the windows from Win32, the input
//! through enigo's SendInput, and the person's own clicks and keys from low-level hooks,
//! which tell them from what was sent (`LLMHF_INJECTED`, `LLKHF_INJECTED`). The app is
//! DPI aware, so every point is the screen's own pixel.

use super::{program_name, Win};
use serde_json::{json, Value};
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::mpsc::Sender;
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows_sys::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, EnumWindows, GetAncestor, GetClassNameW, GetForegroundWindow,
    GetMessageW, GetWindowLongPtrW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
    IsIconic, IsWindowVisible, PostThreadMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, WindowFromPoint, GA_ROOT, GWL_EXSTYLE, KBDLLHOOKSTRUCT, LLKHF_INJECTED,
    LLMHF_INJECTED, MSG, MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_MBUTTONDOWN, WM_MOUSEWHEEL, WM_QUIT, WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_XBUTTONDOWN,
    WS_EX_TOOLWINDOW,
};

pub fn available() -> bool {
    true
}

pub fn main_screen_name() -> Option<String> {
    None
}

pub fn enigo_settings() -> enigo::Settings {
    enigo::Settings::default()
}

pub fn input_origin() -> (i32, i32) {
    (0, 0)
}

pub fn run_input<T, F: FnOnce() -> T>(f: F) -> T {
    f()
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn class_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn title_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 512];
    let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn pid_of(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    pid
}

fn exe_of(pid: u32) -> String {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        if ok == 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
    }
}

/// A program's own name for itself, its FileDescription: "Microsoft Excel".
fn description(exe: &str) -> Option<String> {
    unsafe {
        let path = wide(exe);
        let size = GetFileVersionInfoSizeW(path.as_ptr(), null_mut());
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        if GetFileVersionInfoW(path.as_ptr(), 0, size, buf.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let mut at: *mut c_void = null_mut();
        let mut len = 0u32;
        if VerQueryValueW(
            buf.as_ptr().cast(),
            wide("\\VarFileInfo\\Translation").as_ptr(),
            &mut at,
            &mut len,
        ) == 0
            || len < 4
        {
            return None;
        }
        let (lang, page) = (*(at as *const u16), *(at as *const u16).add(1));
        let key = wide(&format!(
            "\\StringFileInfo\\{lang:04x}{page:04x}\\FileDescription"
        ));
        if VerQueryValueW(buf.as_ptr().cast(), key.as_ptr(), &mut at, &mut len) == 0 || len == 0 {
            return None;
        }
        let text = std::slice::from_raw_parts(at as *const u16, len as usize);
        let s = String::from_utf16_lossy(text)
            .trim_end_matches('\0')
            .trim()
            .to_string();
        (!s.is_empty()).then_some(s)
    }
}

/// The taskbar, the desktop, Start and the notification area.
const SHELL: [&str; 7] = [
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Progman",
    "WorkerW",
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "Windows.UI.Core.CoreWindow",
];

fn rect_of(hwnd: HWND) -> (i32, i32, i32, i32) {
    let mut r = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let framed = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&mut r as *mut RECT).cast(),
            std::mem::size_of::<RECT>() as u32,
        )
    } == 0;
    if !framed {
        unsafe { GetWindowRect(hwnd, &mut r) };
    }
    (r.left, r.top, r.right - r.left, r.bottom - r.top)
}

fn describe(hwnd: HWND) -> Win {
    if hwnd.is_null() {
        return Win::shell();
    }
    let class = class_of(hwnd);
    let app = exe_of(pid_of(hwnd));
    let shell = SHELL.contains(&class.as_str())
        && !(class == "Windows.UI.Core.CoreWindow"
            && !app.to_lowercase().contains("experiencehost")
            && !app.to_lowercase().contains("searchhost"));
    Win {
        id: format!("0x{:x}", hwnd as usize),
        name: description(&app).unwrap_or_else(|| program_name(&app)),
        app,
        title: title_of(hwnd),
        shell,
        rect: rect_of(hwnd),
    }
}

unsafe extern "system" fn each(hwnd: HWND, list: LPARAM) -> i32 {
    let list = &mut *(list as *mut Vec<HWND>);
    let mut cloaked = 0u32;
    DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED as u32,
        (&mut cloaked as *mut u32).cast(),
        4,
    );
    let tool = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0;
    if IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 && cloaked == 0 && !tool {
        list.push(hwnd);
    }
    1
}

/// The windows, front to back, as Windows keeps them.
pub fn windows() -> Vec<Win> {
    let mut list: Vec<HWND> = Vec::new();
    unsafe { EnumWindows(Some(each), &mut list as *mut Vec<HWND> as LPARAM) };
    list.into_iter()
        .map(describe)
        .filter(|w| w.shell || !w.title.is_empty())
        .collect()
}

pub fn at(x: i32, y: i32) -> Win {
    describe(unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) })
}

pub fn focused() -> Win {
    describe(unsafe { GetForegroundWindow() })
}

// --- The person's own presses ---

/// The hooks' thread, and where a press goes.
static HEARING: Mutex<Option<(u32, Sender<Value>)>> = Mutex::new(None);

fn tell(over_loom: bool) {
    if let Ok(h) = HEARING.lock() {
        if let Some((_, to)) = h.as_ref() {
            let _ = to.send(json!({"t": "control.person", "over_loom": over_loom}));
            crate::wake::wake();
        }
    }
}

fn ours(hwnd: HWND) -> bool {
    !hwnd.is_null()
        && pid_of(unsafe { GetAncestor(hwnd, GA_ROOT) }) == unsafe { GetCurrentProcessId() }
}

unsafe extern "system" fn mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 {
        let m = &*(l as *const MSLLHOOKSTRUCT);
        let pressed = matches!(
            w as u32,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN | WM_MOUSEWHEEL
        );
        if pressed && m.flags & LLMHF_INJECTED == 0 {
            tell(ours(WindowFromPoint(m.pt)));
        }
    }
    CallNextHookEx(null_mut(), code, w, l)
}

unsafe extern "system" fn keys(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 {
        let k = &*(l as *const KBDLLHOOKSTRUCT);
        if matches!(w as u32, WM_KEYDOWN | WM_SYSKEYDOWN) && k.flags & LLKHF_INJECTED == 0 {
            tell(ours(GetForegroundWindow()));
        }
    }
    CallNextHookEx(null_mut(), code, w, l)
}

/// Low-level hooks only while an agent has the mouse and keys, on a thread of their
/// own with its message loop, as Windows calls them there.
pub fn hear_person(on: bool, to: Sender<Value>) {
    let Ok(mut h) = HEARING.lock() else {
        return;
    };
    if !on {
        if let Some((thread, _)) = h.take() {
            unsafe { PostThreadMessageW(thread, WM_QUIT, 0, 0) };
        }
        return;
    }
    if h.is_some() {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel::<u32>();
    std::thread::spawn(move || unsafe {
        let _ = tx.send(GetCurrentThreadId());
        let module = GetModuleHandleW(null_mut());
        let m = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), module, 0);
        let k = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keys), module, 0);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if !m.is_null() {
            UnhookWindowsHookEx(m);
        }
        if !k.is_null() {
            UnhookWindowsHookEx(k);
        }
    });
    if let Ok(thread) = rx.recv() {
        *h = Some((thread, to));
    }
}

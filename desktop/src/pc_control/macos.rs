//! The mouse and keys on a Mac (pc_control.rs): the windows from the window list, the
//! input through enigo's CGEvents, and the person's own clicks and keys from an event
//! tap, which tells them from loom's by the user data enigo's events carry. The window
//! list is in points, and the screen's pictures in pixels: points are made pixels here.
//! Both need loom allowed under Accessibility, and pictures under Screen Recording, in
//! System Settings → Privacy & Security, which macOS asks for the first time.

use super::{program_name, Win, MARK};
use core_foundation::array::CFArray;
use core_foundation::base::{CFType, TCFType};
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::number::CFNumber;
use core_foundation::runloop::CFRunLoop;
use core_foundation::string::CFString;
use core_graphics::display::CGDisplay;
use core_graphics::event::{
    CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType,
    CallbackResult, EventField,
};
use core_graphics::geometry::CGRect;
use core_graphics::window::{
    copy_window_info, kCGNullWindowID, kCGWindowBounds, kCGWindowLayer,
    kCGWindowListExcludeDesktopElements, kCGWindowListOptionOnScreenOnly, kCGWindowName,
    kCGWindowNumber, kCGWindowOwnerName, kCGWindowOwnerPID,
};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Mutex;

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

/// Runs an enigo input step on the main dispatch queue, where macOS requires
/// HIToolbox/TSM keyboard layout lookups and AppKit calls to run.
pub fn run_input<T, F: FnOnce() -> T>(f: F) -> T {
    use std::ffi::c_void;
    use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};

    if objc2::MainThreadMarker::new().is_some() {
        return f();
    }

    #[repr(C)]
    struct DispatchQueue {
        _private: [u8; 0],
    }

    extern "C" {
        static _dispatch_main_q: DispatchQueue;
        fn dispatch_sync_f(
            queue: *const DispatchQueue,
            context: *mut c_void,
            work: extern "C" fn(*mut c_void),
        );
    }

    struct Packet<F, T> {
        func: Option<F>,
        result: Option<std::thread::Result<T>>,
    }

    extern "C" fn trampoline<F: FnOnce() -> T, T>(ctx: *mut c_void) {
        let packet = unsafe { &mut *ctx.cast::<Packet<F, T>>() };
        if let Some(func) = packet.func.take() {
            packet.result = Some(catch_unwind(AssertUnwindSafe(func)));
        }
    }

    let mut packet = Packet {
        func: Some(f),
        result: None,
    };
    unsafe {
        dispatch_sync_f(
            std::ptr::addr_of!(_dispatch_main_q),
            std::ptr::addr_of_mut!(packet).cast::<c_void>(),
            trampoline::<F, T>,
        );
    }
    match packet.result.expect("main queue ran input step") {
        Ok(value) => value,
        Err(payload) => resume_unwind(payload),
    }
}

/// How many of the screen's pixels make one of its points.
fn scale() -> f64 {
    let points = CGDisplay::main().bounds().size.width;
    let pixels = super::screen()
        .map(|(w, _, _)| f64::from(w))
        .unwrap_or(points);
    if points > 0.0 {
        pixels / points
    } else {
        1.0
    }
}

fn exe_of(pid: i32) -> String {
    let mut buf = vec![0u8; 4096];
    let n = unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
    if n <= 0 {
        return String::new();
    }
    String::from_utf8_lossy(&buf[..n as usize]).into_owned()
}

fn value(
    d: &CFDictionary<CFString, CFType>,
    key: core_foundation::string::CFStringRef,
) -> Option<CFType> {
    d.find(unsafe { CFString::wrap_under_get_rule(key) })
        .map(|v| v.clone())
}

fn number(d: &CFDictionary<CFString, CFType>, key: core_foundation::string::CFStringRef) -> i64 {
    value(d, key)
        .and_then(|v| v.downcast::<CFNumber>())
        .and_then(|n| n.to_i64())
        .unwrap_or(0)
}

fn text(d: &CFDictionary<CFString, CFType>, key: core_foundation::string::CFStringRef) -> String {
    value(d, key)
        .and_then(|v| v.downcast::<CFString>())
        .map(|s| s.to_string())
        .unwrap_or_default()
}

/// The windows on screen, front to back: those of layer 0 are apps', the rest (the
/// menu bar, the Dock, the notification centre) are the shell.
pub fn windows() -> Vec<Win> {
    let Some(list) = copy_window_info(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,
        kCGNullWindowID,
    ) else {
        return Vec::new();
    };
    let list: CFArray = list;
    let s = scale();
    let mine = std::process::id() as i64;
    list.iter()
        .filter_map(|item| {
            let d: CFDictionary<CFString, CFType> =
                unsafe { CFDictionary::wrap_under_get_rule(*item as CFDictionaryRef) };
            let bounds = value(&d, unsafe { kCGWindowBounds })?;
            let raw: CFDictionary = unsafe {
                CFDictionary::wrap_under_get_rule(bounds.as_CFTypeRef() as CFDictionaryRef)
            };
            let r: CGRect = CGRect::from_dict_representation(&raw)?;
            let pid = number(&d, unsafe { kCGWindowOwnerPID });
            let app = exe_of(pid as i32);
            let owner = text(&d, unsafe { kCGWindowOwnerName });
            // loom's own ring, and windows too small to be one, aren't windows to the agent.
            if pid == mine && r.size.height < 40.0 {
                return None;
            }
            Some(Win {
                id: number(&d, unsafe { kCGWindowNumber }).to_string(),
                name: if owner.is_empty() {
                    program_name(&app)
                } else {
                    owner
                },
                app,
                title: text(&d, unsafe { kCGWindowName }),
                shell: number(&d, unsafe { kCGWindowLayer }) != 0,
                rect: (
                    (r.origin.x * s) as i32,
                    (r.origin.y * s) as i32,
                    (r.size.width * s) as i32,
                    (r.size.height * s) as i32,
                ),
            })
        })
        .collect()
}

pub fn at(x: i32, y: i32) -> Win {
    windows()
        .into_iter()
        .find(|w| w.contains(x, y))
        .unwrap_or_else(Win::shell)
}

/// The front app's front window, which is the first of layer 0.
pub fn focused() -> Win {
    windows()
        .into_iter()
        .find(|w| !w.shell)
        .unwrap_or_else(Win::shell)
}

// --- The person's own presses ---

static ON: AtomicBool = AtomicBool::new(false);
static TO: Mutex<Option<Sender<Value>>> = Mutex::new(None);

/// One event tap for as long as the app runs, listening only, which says a press only
/// while an agent has the mouse and keys.
pub fn hear_person(on: bool, to: Sender<Value>) {
    ON.store(on, Ordering::SeqCst);
    let Ok(mut kept) = TO.lock() else {
        return;
    };
    let started = kept.is_some();
    *kept = Some(to);
    if started {
        return;
    }
    std::thread::spawn(|| {
        let presses = vec![
            CGEventType::LeftMouseDown,
            CGEventType::RightMouseDown,
            CGEventType::OtherMouseDown,
            CGEventType::KeyDown,
            CGEventType::ScrollWheel,
        ];
        let tapped = CGEventTap::with_enabled(
            CGEventTapLocation::Session,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::ListenOnly,
            presses,
            |_, kind, event| {
                if ON.load(Ordering::SeqCst)
                    && event.get_integer_value_field(EventField::EVENT_SOURCE_USER_DATA)
                        != MARK as i64
                {
                    let over_loom = !matches!(kind, CGEventType::KeyDown) && {
                        let p = event.location();
                        let s = scale();
                        at((p.x * s) as i32, (p.y * s) as i32).app
                            == std::env::current_exe()
                                .map(|e| e.to_string_lossy().into_owned())
                                .unwrap_or_default()
                    };
                    if let Ok(t) = TO.lock() {
                        if let Some(to) = t.as_ref() {
                            let _ = to.send(json!({"t": "control.person", "over_loom": over_loom}));
                            crate::wake::wake();
                        }
                    }
                }
                CallbackResult::Keep
            },
            CFRunLoop::run_current,
        );
        if tapped.is_err() {
            eprintln!("loom: the person's own presses can't be heard; Accessibility isn't allowed for loom");
        }
    });
}

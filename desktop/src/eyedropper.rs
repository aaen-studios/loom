//! The colour of a pixel anywhere on the screen, picked by the person, for a view's
//! colour input (weft/draw/colour.rs): macOS's own colour sampler on a Mac; on Windows,
//! a still picture of each screen over it, with a loupe under the pointer, which the
//! person picks a pixel of with a click, or leaves with Escape or a right click.

/// Whether this computer can pick a colour from the screen.
pub fn can() -> bool {
    cfg!(any(windows, target_os = "macos"))
}

/// Starts picking, the loupe in the app's theme (`dark` or not): the colour the person
/// picks, or None when they let it be. None when this computer can't.
pub fn pick(dark: bool) -> Option<async_channel::Receiver<Option<[u8; 3]>>> {
    if !can() {
        return None;
    }
    let (tx, rx) = async_channel::bounded(1);
    #[cfg(target_os = "macos")]
    {
        let _ = dark;
        mac::pick(tx);
    }
    #[cfg(windows)]
    win::pick(tx, dark);
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (tx, dark);
    }
    Some(rx)
}

/// A colour from 0 to 1 a channel as 0 to 255.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn byte(x: f64) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[cfg(target_os = "macos")]
mod mac {
    use std::cell::RefCell;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSColor, NSColorSampler, NSColorSpace};

    thread_local! {
        /// The sampler last shown, kept until the next, so it lives through its session
        /// whether or not AppKit keeps it.
        static SAMPLER: RefCell<Option<Retained<NSColorSampler>>> = const { RefCell::new(None) };
    }

    /// macOS's own sampler: its loupe follows the pointer, a click picks, Escape lets it
    /// be. It answers on the main thread.
    pub fn pick(tx: async_channel::Sender<Option<[u8; 3]>>) {
        let sampler = NSColorSampler::new();
        let picked = RcBlock::new(move |c: *mut NSColor| {
            // SAFETY: a non-null `c` is a valid NSColor for the length of the call.
            let c = unsafe { c.as_ref() }.and_then(srgb);
            let _ = tx.try_send(c);
        });
        // SAFETY: the block lives as long as the session needs it; AppKit copies it.
        unsafe { sampler.showSamplerWithSelectionHandler(&picked) };
        SAMPLER.with(|s| *s.borrow_mut() = Some(sampler));
    }

    /// A colour as sRGB's red, green and blue, whatever space it was picked in.
    pub fn srgb(c: &NSColor) -> Option<[u8; 3]> {
        let c = c.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
        Some([
            super::byte(c.redComponent()),
            super::byte(c.greenComponent()),
            super::byte(c.blueComponent()),
        ])
    }

    #[cfg(test)]
    mod tests {
        use objc2_app_kit::NSColor;

        #[test]
        fn a_colour_is_read_in_srgb_whatever_space_it_was_picked_in() {
            let pink = NSColor::colorWithSRGBRed_green_blue_alpha(
                232.0 / 255.0,
                147.0 / 255.0,
                201.0 / 255.0,
                1.0,
            );
            assert_eq!(super::srgb(&pink), Some([0xe8, 0x93, 0xc9]));
            // Display P3's pure red is outside sRGB: it comes back as sRGB's reddest.
            let p3 = NSColor::colorWithDisplayP3Red_green_blue_alpha(1.0, 0.0, 0.0, 1.0);
            let [r, g, b] = super::srgb(&p3).unwrap();
            assert_eq!(r, 255);
            assert!(g < 10 && b < 10, "{g} {b}");
            // A grey made of white alone.
            let grey = NSColor::colorWithWhite_alpha(0.5, 1.0);
            let [r, g, b] = super::srgb(&grey).unwrap();
            assert!(r == g && g == b, "{r} {g} {b}");
        }
    }
}

/// The loupe, in its screen's pixels at a scale of one: `GRID` pixels across, each drawn
/// `CELL` square, its corners and line as loom's popovers have them, and under it the
/// colour and its `#rrggbb` on a chip.
const GRID: i32 = 9;
const CELL: f32 = 12.0;
const LOUPE_R: f32 = 10.0;
const CHIP_GAP: f32 = 8.0;
const CHIP_H: f32 = 24.0;
const CHIP_W: f32 = 96.0;
const CHIP_R: f32 = 6.0;
const SWATCH: f32 = 12.0;
#[cfg_attr(not(windows), allow(dead_code))]
const TEXT: f32 = 12.0;
/// The soft shadow round it.
const SHADOW: f32 = 4.0;

/// Where the loupe and its chip go over the pointer at `x`, `y` on a screen `w` by `h`,
/// at `scale`: the loupe's box, centred on the pointer, the chip's under it (over it at
/// the screen's foot), and the box round both and their shadow, kept on the screen.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    loupe: (i32, i32, i32, i32),
    chip: (i32, i32, i32, i32),
    all: (i32, i32, i32, i32),
}

#[cfg_attr(not(windows), allow(dead_code))]
fn place(x: i32, y: i32, w: i32, h: i32, scale: f32) -> Place {
    let cell = (CELL * scale).round().max(1.0) as i32;
    let side = cell * GRID;
    let loupe = (x - side / 2, y - side / 2, side, side);
    let (cw, ch) = (
        (CHIP_W * scale).round() as i32,
        (CHIP_H * scale).round() as i32,
    );
    let gap = (CHIP_GAP * scale).round() as i32;
    let under = loupe.1 + side + gap;
    let cy = if under + ch <= h {
        under
    } else {
        loupe.1 - gap - ch
    };
    let chip = (x - cw / 2, cy, cw, ch);
    let pad = (SHADOW * scale).ceil() as i32 + 1;
    let x0 = loupe.0.min(chip.0) - pad;
    let y0 = loupe.1.min(chip.1) - pad;
    let x1 = (loupe.0 + side).max(chip.0 + cw) + pad;
    let y1 = (loupe.1 + side).max(chip.1 + ch) + pad;
    let (x0, y0, x1, y1) = (x0.max(0), y0.max(0), x1.min(w), y1.min(h));
    Place {
        loupe,
        chip,
        all: (x0, y0, (x1 - x0).max(0), (y1 - y0).max(0)),
    }
}

#[cfg(windows)]
mod win {
    use std::cell::RefCell;
    use std::sync::OnceLock;

    use async_channel::Sender;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        AddFontMemResourceEx, BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection,
        CreateFontW, DeleteDC, DeleteObject, DrawTextW, EndPaint, ExcludeClipRect, InvalidateRect,
        SelectClipRgn, SelectObject, SetBkMode, SetTextColor, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_LEFT,
        DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FF_MODERN, FIXED_PITCH, FW_NORMAL, HBITMAP, HDC,
        HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SRCCOPY, TRANSPARENT,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, RegisterClassW, SetCursor,
        SetForegroundWindow, ShowWindow, SW_SHOW, SW_SHOWNOACTIVATE, WM_ACTIVATEAPP, WM_CLOSE,
        WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT, WM_PRINTCLIENT,
        WM_RBUTTONDOWN, WM_SETCURSOR, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        WS_POPUP,
    };

    use super::{place, Place};

    /// Where a build for measuring puts its pictures: far off every screen.
    const AWAY: (i32, i32) = (-30000, -10000);

    /// One screen's picture: its window, where it is, and its pixels.
    struct Screen {
        hwnd: HWND,
        w: i32,
        h: i32,
        scale: f32,
        /// RGBA, top row first.
        rgba: Vec<u8>,
        /// The same as GDI draws it, selected into its own DC.
        dc: HDC,
        bitmap: HBITMAP,
        was: HGDIOBJ,
        /// Where the pointer is on it, while it's on it, and where the loupe was drawn.
        at: Option<(i32, i32)>,
        drawn: Option<Place>,
    }

    struct Picking {
        screens: Vec<Screen>,
        tx: Sender<Option<[u8; 3]>>,
        look: Look,
        font: HFONT,
        /// Whether the windows are a build for measuring's, off screen, which never take
        /// the focus or answer to the app losing it.
        away: bool,
    }

    /// The loupe's colours, in the app's theme, as RGB.
    #[derive(Clone, Copy)]
    struct Look {
        raised: u32,
        line: u32,
        ink: u32,
    }

    thread_local! {
        static PICKING: RefCell<Option<Picking>> = const { RefCell::new(None) };
    }

    /// A picture of a screen: where it is, its scale, and its RGBA.
    struct Shot {
        x: i32,
        y: i32,
        w: u32,
        h: u32,
        scale: f32,
        rgba: Vec<u8>,
    }

    /// Each screen as it is now; for a build for measuring, the picture `LOOM_EYEDROPPER`
    /// names, off screen, and nothing without one.
    fn shots() -> (Vec<Shot>, bool) {
        if cfg!(feature = "perf") {
            let Some(pic) = std::env::var("LOOM_EYEDROPPER")
                .ok()
                .and_then(|p| image::open(p).ok())
            else {
                return (Vec::new(), true);
            };
            let pic = pic.to_rgba8();
            let (w, h) = pic.dimensions();
            let shot = Shot {
                x: AWAY.0,
                y: AWAY.1,
                w,
                h,
                scale: 1.0,
                rgba: pic.into_raw(),
            };
            return (vec![shot], true);
        }
        let shots = xcap::Monitor::all()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|m| {
                let pic = m.capture_image().ok()?;
                let (w, h) = pic.dimensions();
                Some(Shot {
                    x: m.x().ok()?,
                    y: m.y().ok()?,
                    w,
                    h,
                    scale: m.scale_factor().unwrap_or(1.0),
                    rgba: pic.into_raw(),
                })
            })
            .collect();
        (shots, false)
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    const CLASS: &str = "loom-eyedropper";

    fn class() -> *const u16 {
        static NAME: OnceLock<usize> = OnceLock::new();
        let name = *NAME.get_or_init(|| {
            let name = Box::leak(wide(CLASS).into_boxed_slice());
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                // SAFETY: the module handle of the running exe.
                hInstance: unsafe { GetModuleHandleW(std::ptr::null()) },
                hIcon: std::ptr::null_mut(),
                hCursor: std::ptr::null_mut(),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: name.as_ptr(),
            };
            // SAFETY: wc is filled in and its name lives for good.
            unsafe { RegisterClassW(&wc) };
            name.as_ptr() as usize
        });
        name as *const u16
    }

    /// Loom's mono font for GDI, from the app's own copy, once.
    fn mono() {
        static ADDED: OnceLock<()> = OnceLock::new();
        ADDED.get_or_init(|| {
            let bytes = crate::FONTS[3];
            let mut n = 0u32;
            // SAFETY: GDI copies the font's bytes; `n` is written.
            unsafe {
                AddFontMemResourceEx(
                    bytes.as_ptr() as _,
                    bytes.len() as u32,
                    std::ptr::null(),
                    (&raw mut n).cast_const(),
                )
            };
        });
    }

    fn info(w: i32, h: i32) -> BITMAPINFO {
        // SAFETY: an all-zero BITMAPINFO is valid; the header is filled in below.
        let mut bmi: BITMAPINFO = unsafe { std::mem::zeroed() };
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            // Top row first.
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..unsafe { std::mem::zeroed() }
        };
        bmi
    }

    /// `rgba` as a bitmap GDI draws, in a DC of its own: the DC, the bitmap and what the DC
    /// had before.
    fn bitmap(rgba: &[u8], w: i32, h: i32) -> Option<(HDC, HBITMAP, HGDIOBJ)> {
        let bmi = info(w, h);
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        // SAFETY: bmi describes a w × h 32-bit DIB; `bits` is written.
        let bitmap = unsafe {
            CreateDIBSection(
                std::ptr::null_mut(),
                &bmi,
                DIB_RGB_COLORS,
                &mut bits,
                std::ptr::null_mut(),
                0,
            )
        };
        if bitmap.is_null() || bits.is_null() {
            return None;
        }
        // SAFETY: the DIB has w × h × 4 bytes at `bits`.
        let out = unsafe { std::slice::from_raw_parts_mut(bits as *mut u8, rgba.len()) };
        for (o, i) in out
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(rgba.as_chunks::<4>().0)
        {
            o.copy_from_slice(&[i[2], i[1], i[0], 255]);
        }
        // SAFETY: a memory DC, which the bitmap is put in.
        let dc = unsafe { CreateCompatibleDC(std::ptr::null_mut()) };
        let was = unsafe { SelectObject(dc, bitmap) };
        Some((dc, bitmap, was))
    }

    pub fn pick(tx: Sender<Option<[u8; 3]>>, dark: bool) {
        if PICKING.with(|p| p.borrow().is_some()) {
            let _ = tx.try_send(None);
            return;
        }
        let (shots, away) = shots();
        if shots.is_empty() {
            let _ = tx.try_send(None);
            return;
        }
        mono();
        let look = if dark {
            use crate::tokens::color_dark as c;
            Look {
                raised: c::RAISED,
                line: c::LINE_STRONG,
                ink: c::INK,
            }
        } else {
            use crate::tokens::color_light as c;
            Look {
                raised: c::RAISED,
                line: c::LINE_STRONG,
                ink: c::INK,
            }
        };
        let mut pointer = POINT { x: 0, y: 0 };
        // SAFETY: `pointer` is written.
        unsafe { GetCursorPos(&mut pointer) };
        let mut screens = Vec::new();
        let mut under = None;
        for s in shots {
            let (w, h) = (s.w as i32, s.h as i32);
            let Some((dc, bitmap, was)) = bitmap(&s.rgba, w, h) else {
                continue;
            };
            let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | if away { WS_EX_NOACTIVATE } else { 0 };
            // SAFETY: the class is registered; the window is ours until it's destroyed.
            let hwnd = unsafe {
                CreateWindowExW(
                    ex,
                    class(),
                    std::ptr::null(),
                    WS_POPUP,
                    s.x,
                    s.y,
                    w,
                    h,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    GetModuleHandleW(std::ptr::null()),
                    std::ptr::null(),
                )
            };
            if hwnd.is_null() {
                // SAFETY: the bitmap and its DC are ours and in no window.
                unsafe {
                    SelectObject(dc, was);
                    DeleteObject(bitmap);
                    DeleteDC(dc);
                }
                continue;
            }
            let on = (pointer.x - s.x, pointer.y - s.y);
            let at = (!away && on.0 >= 0 && on.1 >= 0 && on.0 < w && on.1 < h).then_some(on);
            if at.is_some() {
                under = Some(hwnd);
            }
            screens.push(Screen {
                hwnd,
                w,
                h,
                scale: s.scale,
                rgba: s.rgba,
                dc,
                bitmap,
                was,
                at,
                drawn: None,
            });
        }
        if screens.is_empty() {
            let _ = tx.try_send(None);
            return;
        }
        let size = -((super::TEXT * screens[0].scale).round() as i32);
        let name = wide("Geist Mono");
        // SAFETY: a font by name; GDI falls back when it hasn't got it.
        let font = unsafe {
            CreateFontW(
                size,
                0,
                0,
                0,
                FW_NORMAL as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                (FIXED_PITCH | FF_MODERN) as u32,
                name.as_ptr(),
            )
        };
        let hwnds: Vec<HWND> = screens.iter().map(|s| s.hwnd).collect();
        PICKING.with(|p| {
            *p.borrow_mut() = Some(Picking {
                screens,
                tx,
                look,
                font,
                away,
            })
        });
        for hwnd in hwnds {
            // SAFETY: our own windows.
            unsafe { ShowWindow(hwnd, if away { SW_SHOWNOACTIVATE } else { SW_SHOW }) };
        }
        if let Some(hwnd) = under {
            // SAFETY: our own window, so its keys come to it: Escape lets it be.
            unsafe { SetForegroundWindow(hwnd) };
        }
    }

    /// Ends the picking, with what was picked.
    fn finish(picked: Option<[u8; 3]>) {
        // Out of the cell first: destroying a window calls `proc` again.
        let Some(p) = PICKING.with(|p| p.borrow_mut().take()) else {
            return;
        };
        for s in &p.screens {
            // SAFETY: each window, DC and bitmap is ours, made in `pick`.
            unsafe {
                DestroyWindow(s.hwnd);
                SelectObject(s.dc, s.was);
                DeleteObject(s.bitmap);
                DeleteDC(s.dc);
            }
        }
        // SAFETY: the font made in `pick`.
        unsafe { DeleteObject(p.font) };
        let _ = p.tx.try_send(picked);
    }

    /// The colour of pixel `x`, `y` of `s`.
    fn colour_at(s: &Screen, x: i32, y: i32) -> Option<[u8; 3]> {
        if x < 0 || y < 0 || x >= s.w || y >= s.h {
            return None;
        }
        let k = ((y * s.w + x) * 4) as usize;
        Some([s.rgba[k], s.rgba[k + 1], s.rgba[k + 2]])
    }

    fn rect((x, y, w, h): (i32, i32, i32, i32)) -> RECT {
        RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        }
    }

    fn lparam_xy(l: LPARAM) -> (i32, i32) {
        (
            (l & 0xffff) as u16 as i16 as i32,
            ((l >> 16) & 0xffff) as u16 as i16 as i32,
        )
    }

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match msg {
            WM_ERASEBKGND => 1,
            WM_SETCURSOR => {
                // The loupe is the pointer.
                // SAFETY: no cursor, over our own window.
                unsafe { SetCursor(std::ptr::null_mut()) };
                1
            }
            WM_MOUSEMOVE => {
                moved(hwnd, lparam_xy(l));
                0
            }
            WM_LBUTTONDOWN => {
                let (x, y) = lparam_xy(l);
                let c = PICKING.with(|p| {
                    let p = p.try_borrow().ok()?;
                    let s = p.as_ref()?.screens.iter().find(|s| s.hwnd == hwnd)?;
                    colour_at(s, x, y)
                });
                finish(c);
                0
            }
            WM_RBUTTONDOWN | WM_CLOSE => {
                finish(None);
                0
            }
            WM_KEYDOWN if w == VK_ESCAPE as usize => {
                finish(None);
                0
            }
            WM_ACTIVATEAPP if w == 0 => {
                let away =
                    PICKING.with(|p| p.try_borrow().ok().and_then(|p| p.as_ref().map(|p| p.away)));
                if away == Some(false) {
                    finish(None);
                }
                0
            }
            WM_PAINT => {
                // SAFETY: an all-zero PAINTSTRUCT is valid; BeginPaint fills it in.
                let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
                // SAFETY: our own window, in its WM_PAINT.
                let dc = unsafe { BeginPaint(hwnd, &mut ps) };
                paint(hwnd, dc, ps.rcPaint, true);
                // SAFETY: the end of BeginPaint's paint.
                unsafe { EndPaint(hwnd, &ps) };
                0
            }
            // A picture of it asked for, as a build for measuring's is taken.
            WM_PRINTCLIENT => {
                let whole = PICKING.with(|p| {
                    let p = p.try_borrow().ok()?;
                    let s = p.as_ref()?.screens.iter().find(|s| s.hwnd == hwnd)?;
                    Some(rect((0, 0, s.w, s.h)))
                });
                if let Some(r) = whole {
                    paint(hwnd, w as HDC, r, false);
                }
                0
            }
            // SAFETY: what Windows does with the rest.
            _ => unsafe { DefWindowProcW(hwnd, msg, w, l) },
        }
    }

    /// The pointer moved to `at` on `hwnd`'s screen: the loupe moves with it, and leaves
    /// the screen it was on.
    fn moved(hwnd: HWND, at: (i32, i32)) {
        PICKING.with(|p| {
            let Ok(mut p) = p.try_borrow_mut() else {
                return;
            };
            let Some(p) = p.as_mut() else {
                return;
            };
            for s in p.screens.iter_mut() {
                let here = s.hwnd == hwnd;
                if !here && s.at.is_none() {
                    continue;
                }
                s.at = here.then_some(at);
                let now = s.at.map(|(x, y)| place(x, y, s.w, s.h, s.scale));
                for b in [s.drawn, now].into_iter().flatten() {
                    let r = rect(b.all);
                    // SAFETY: our own window; nothing erased, `paint` draws it all.
                    unsafe { InvalidateRect(s.hwnd, &r, 0) };
                }
            }
        });
    }

    /// Draws `hwnd`'s screen into `dc` within `r`, and the loupe over it. `shown` is
    /// whether it's the window's own paint, which the next move erases the loupe of.
    fn paint(hwnd: HWND, dc: HDC, r: RECT, shown: bool) {
        PICKING.with(|p| {
            let Ok(mut p) = p.try_borrow_mut() else {
                return;
            };
            let Some(p) = p.as_mut() else {
                return;
            };
            let (look, font) = (p.look, p.font);
            let Some(s) = p.screens.iter_mut().find(|s| s.hwnd == hwnd) else {
                return;
            };
            let loupe = s.at.and_then(|(x, y)| {
                let at = place(x, y, s.w, s.h, s.scale);
                let pixels = super::loupe_pixels(
                    &s.rgba,
                    s.w,
                    s.h,
                    s.scale,
                    x,
                    y,
                    at,
                    look.raised,
                    look.line,
                )?;
                Some((at, pixels, colour_at(s, x, y)))
            });
            // SAFETY: `dc` is the window's paint DC and `s.dc` holds its picture.
            unsafe {
                if let Some((at, _, _)) = &loupe {
                    let (x, y, w, h) = at.all;
                    ExcludeClipRect(dc, x, y, x + w, y + h);
                }
                BitBlt(
                    dc,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    s.dc,
                    r.left,
                    r.top,
                    SRCCOPY,
                );
                SelectClipRgn(dc, std::ptr::null_mut());
            }
            if shown {
                s.drawn = loupe.as_ref().map(|l| l.0);
            }
            let Some((at, pixels, c)) = loupe else {
                return;
            };
            let (x, y, w, h) = at.all;
            if let Some((ldc, lbitmap, lwas)) = bitmap(&pixels, w, h) {
                // SAFETY: our DCs; the loupe's is freed after.
                unsafe {
                    BitBlt(dc, x, y, w, h, ldc, 0, 0, SRCCOPY);
                    SelectObject(ldc, lwas);
                    DeleteObject(lbitmap);
                    DeleteDC(ldc);
                }
            }
            if let Some(c) = c {
                let (cx, cy, cw, ch) = at.chip;
                let k = s.scale;
                let left = cx + ((8.0 + super::SWATCH + 6.0) * k).round() as i32;
                let mut tr = RECT {
                    left,
                    top: cy,
                    right: cx + cw,
                    bottom: cy + ch,
                };
                let mut words = wide(&format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]));
                words.pop();
                let ink = look.ink;
                // SAFETY: the window's paint DC and the font made in `pick`.
                unsafe {
                    SetBkMode(dc, TRANSPARENT as i32);
                    // COLORREF is 0x00bbggrr.
                    SetTextColor(dc, (ink & 0xff) << 16 | (ink & 0xff00) | (ink >> 16) & 0xff);
                    let old = SelectObject(dc, font);
                    DrawTextW(
                        dc,
                        words.as_ptr(),
                        words.len() as i32,
                        &mut tr,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                    );
                    SelectObject(dc, old);
                }
            }
        });
    }
}

/// The loupe over the screen `rgba` (`w` by `h`, at `scale`) with the pointer at `x`,
/// `y`, as RGBA the size of `at.all`: the screen there, the loupe's pixels each a square
/// `CELL` across, the one under the pointer framed, and its chip with the colour, in the
/// theme's `raised` and `line`, with a soft shadow; the chip's words are drawn after.
#[allow(clippy::too_many_arguments)]
#[cfg_attr(not(windows), allow(dead_code))]
fn loupe_pixels(
    rgba: &[u8],
    w: i32,
    h: i32,
    scale: f32,
    x: i32,
    y: i32,
    at: Place,
    raised: u32,
    line: u32,
) -> Option<Vec<u8>> {
    use tiny_skia as sk;
    let (ax, ay, aw, ah) = at.all;
    let mut pix = sk::Pixmap::new(aw.max(1) as u32, ah.max(1) as u32)?;
    // The screen under it.
    {
        let data = pix.data_mut();
        for row in 0..ah {
            let from = (((ay + row) * w + ax) * 4) as usize;
            let to = (row * aw * 4) as usize;
            data[to..to + (aw * 4) as usize].copy_from_slice(&rgba[from..from + (aw * 4) as usize]);
        }
    }
    let colour = |c: u32, a: f32| {
        sk::Color::from_rgba8(
            (c >> 16) as u8,
            (c >> 8) as u8,
            c as u8,
            (a.clamp(0.0, 1.0) * 255.0) as u8,
        )
    };
    let paint_of = |c: sk::Color| {
        let mut p = sk::Paint::default();
        p.set_color(c);
        p.anti_alias = true;
        p
    };
    let off = sk::Transform::from_translate(-(ax as f32), -(ay as f32));
    let rounded = |(bx, by, bw, bh): (i32, i32, i32, i32), r: f32, grow: f32| {
        let mut b = sk::PathBuilder::new();
        let (x, y, w, h) = (
            bx as f32 - grow,
            by as f32 - grow,
            bw as f32 + 2.0 * grow,
            bh as f32 + 2.0 * grow,
        );
        let r = (r + grow).min(w / 2.0).min(h / 2.0).max(0.0);
        let k = 0.552_284_8 * r;
        b.move_to(x + r, y);
        b.line_to(x + w - r, y);
        b.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
        b.line_to(x + w, y + h - r);
        b.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
        b.line_to(x + r, y + h);
        b.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
        b.line_to(x, y + r);
        b.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
        b.close();
        b.finish()
    };
    let k = scale;
    let (lr, cr) = (LOUPE_R * k, CHIP_R * k);
    // A soft shadow under both: rings of black, fainter further out.
    let steps = (SHADOW * k).ceil().max(1.0) as i32;
    for i in (1..=steps).rev() {
        let a = 0.05 * (1.0 - i as f32 / (steps as f32 + 1.0));
        for (b, r) in [(at.loupe, lr), (at.chip, cr)] {
            if let Some(p) = rounded((b.0, b.1 + (k as i32).max(1), b.2, b.3), r, i as f32) {
                pix.fill_path(
                    &p,
                    &paint_of(colour(0, a)),
                    sk::FillRule::Winding,
                    off,
                    None,
                );
            }
        }
    }
    // The loupe: its pixels, clipped to its corners.
    let mut mask = sk::Mask::new(aw as u32, ah as u32)?;
    if let Some(p) = rounded(at.loupe, lr, 0.0) {
        mask.fill_path(&p, sk::FillRule::Winding, true, off);
    }
    let cell = at.loupe.2 / GRID;
    for j in 0..GRID {
        for i in 0..GRID {
            let (px, py) = (x - GRID / 2 + i, y - GRID / 2 + j);
            let c = if px >= 0 && py >= 0 && px < w && py < h {
                let q = ((py * w + px) * 4) as usize;
                sk::Color::from_rgba8(rgba[q], rgba[q + 1], rgba[q + 2], 255)
            } else {
                colour(raised, 1.0)
            };
            if let Some(r) = sk::Rect::from_xywh(
                (at.loupe.0 + i * cell) as f32,
                (at.loupe.1 + j * cell) as f32,
                cell as f32,
                cell as f32,
            ) {
                let mut p = paint_of(c);
                p.anti_alias = false;
                pix.fill_rect(r, &p, off, Some(&mask));
            }
        }
    }
    let stroke = |pix: &mut sk::Pixmap, path: &sk::Path, c: sk::Color, width: f32| {
        let s = sk::Stroke {
            width,
            ..Default::default()
        };
        pix.stroke_path(path, &paint_of(c), &s, off, None);
    };
    // The pixel under the pointer, framed white inside, dark outside.
    let mid = (
        at.loupe.0 + (GRID / 2) * cell,
        at.loupe.1 + (GRID / 2) * cell,
        cell,
        cell,
    );
    if let Some(p) = rounded(mid, 0.0, -0.75 * k) {
        stroke(&mut pix, &p, colour(0xffffff, 1.0), 1.5 * k);
    }
    if let Some(p) = rounded(mid, 0.0, 0.5 * k) {
        stroke(&mut pix, &p, colour(0, 0.55), 1.0 * k);
    }
    // Its line, as loom's popovers have.
    if let Some(p) = rounded(at.loupe, lr, -0.5 * k) {
        stroke(&mut pix, &p, colour(line, 1.0), 1.0 * k);
    }
    // The chip: the colour, and room for its #rrggbb.
    if let Some(p) = rounded(at.chip, cr, -0.5 * k) {
        pix.fill_path(
            &p,
            &paint_of(colour(raised, 1.0)),
            sk::FillRule::Winding,
            off,
            None,
        );
        stroke(&mut pix, &p, colour(line, 1.0), 1.0 * k);
    }
    let under = if x >= 0 && y >= 0 && x < w && y < h {
        let q = ((y * w + x) * 4) as usize;
        Some(sk::Color::from_rgba8(
            rgba[q],
            rgba[q + 1],
            rgba[q + 2],
            255,
        ))
    } else {
        None
    };
    if let Some(c) = under {
        let side = (SWATCH * k).round() as i32;
        let sw = (
            at.chip.0 + (8.0 * k).round() as i32,
            at.chip.1 + (at.chip.3 - side) / 2,
            side,
            side,
        );
        if let Some(p) = rounded(sw, 3.0 * k, 0.0) {
            pix.fill_path(&p, &paint_of(c), sk::FillRule::Winding, off, None);
        }
        if let Some(p) = rounded(sw, 3.0 * k, -0.5 * k) {
            stroke(&mut pix, &p, colour(line, 1.0), 1.0 * k);
        }
    }
    Some(pix.data().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_loupe_is_centred_on_the_pointer_with_its_chip_under_it() {
        let at = place(500, 400, 1920, 1080, 1.0);
        assert_eq!(at.loupe, (500 - 54, 400 - 54, 108, 108));
        assert_eq!(at.chip, (500 - 48, 400 + 54 + 8, 96, 24));
        // The box round both, and the shadow's room.
        assert_eq!(
            at.all,
            (500 - 54 - 5, 400 - 54 - 5, 108 + 10, 108 + 8 + 24 + 10)
        );
        // At the screen's foot the chip goes over it, and nothing leaves the screen.
        let low = place(500, 1070, 1920, 1080, 1.0);
        assert!(low.chip.1 + low.chip.3 <= low.loupe.1);
        let (x, y, w, h) = low.all;
        assert!(x >= 0 && y >= 0 && x + w <= 1920 && y + h <= 1080);
        // At twice the scale, twice as big.
        assert_eq!(place(500, 400, 3840, 2160, 2.0).loupe.2, 216);
    }

    #[test]
    fn the_loupe_shows_the_pixels_round_the_pointer_and_frames_the_one_under_it() {
        // A screen of four quarters: red, green, blue and white.
        let (w, h) = (200, 200);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let c = match (x < 100, y < 100) {
                    (true, true) => [255, 0, 0],
                    (false, true) => [0, 255, 0],
                    (true, false) => [0, 0, 255],
                    (false, false) => [255, 255, 255],
                };
                let k = ((y * w + x) * 4) as usize;
                rgba[k..k + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        // The pointer on the last red pixel before green and blue.
        let at = place(99, 99, w, h, 1.0);
        let pix = loupe_pixels(&rgba, w, h, 1.0, 99, 99, at, 0x161618, 0x2e2e33).unwrap();
        let (ax, ay, aw, _) = at.all;
        let px = |x: i32, y: i32| {
            let k = (((y - ay) * aw + (x - ax)) * 4) as usize;
            [pix[k], pix[k + 1], pix[k + 2]]
        };
        let cell = at.loupe.2 / GRID;
        let middle = |i: i32, j: i32| {
            (
                at.loupe.0 + i * cell + cell / 2,
                at.loupe.1 + j * cell + cell / 2,
            )
        };
        // The pointer's pixel is red, the one right of it green, the one under it blue,
        // and the one down and right white, each drawn a cell across.
        let (cx, cy) = middle(GRID / 2, GRID / 2);
        assert_eq!(px(cx, cy), [255, 0, 0]);
        let (gx, gy) = middle(GRID / 2 + 1, GRID / 2);
        assert_eq!(px(gx, gy), [0, 255, 0]);
        let (bx, by) = middle(GRID / 2, GRID / 2 + 1);
        assert_eq!(px(bx, by), [0, 0, 255]);
        let (wx, wy) = middle(GRID / 2 + 1, GRID / 2 + 1);
        assert_eq!(px(wx, wy), [255, 255, 255]);
        // The pointer's pixel is framed in white.
        let edge = at.loupe.0 + (GRID / 2) * cell;
        assert_eq!(px(edge, cy), [255, 255, 255]);
        // Outside the loupe and its shadow, the screen as it was.
        let (fx, fy) = (ax + 1, at.chip.1 + at.chip.3 + 4);
        if fy < ay + at.all.3 {
            assert_eq!(px(fx, fy), [0, 0, 255]);
        }
    }
}

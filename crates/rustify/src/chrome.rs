use super::*;

#[cfg(windows)]
use rust_glass::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
#[cfg(windows)]
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::InvalidateRect,
    UI::{
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

#[cfg(windows)]
#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: isize,
        attr: u32,
        value: *const core::ffi::c_void,
        size: u32,
    ) -> i32;
}

#[cfg(windows)]
pub fn show_minimized(w: &Window) {
    if let Ok(handle) = w.window_handle() {
        if let RawWindowHandle::Win32(raw) = handle.as_raw() {
            unsafe {
                let _ = ShowWindow(HWND(raw.hwnd.get() as _), SW_SHOWMINNOACTIVE);
            }
            return;
        }
    }
    w.set_visible(true);
    w.set_minimized(true);
}

/// Width of one button of the title bar, as in other programs of Windows 11.
const BUTTON: f32 = 46.;
/// What the buttons take of the title bar.
pub const BUTTONS: f32 = BUTTON * 3.;
/// The strip the window is moved by, where the layout has no title bar of its own.
const STRIP: f32 = 36.;

/// The title bar in points of the interface.
#[derive(Clone, Copy)]
struct Bar {
    /// Height of the strip that moves the window.
    height: f32,
    /// Height of the buttons in it.
    buttons: f32,
    /// From where to where it has controls of its own, which get their clicks.
    holes: [(f32, f32); 3],
    zoom: f32,
}
impl Bar {
    const PLAIN: Self = Self { height: STRIP, buttons: 32., holes: [(0., 0.); 3], zoom: 1. };
}
/// The bar that is drawn in this frame, and the one the hit test below goes by.
static NEXT: std::sync::Mutex<Bar> = std::sync::Mutex::new(Bar::PLAIN);
#[cfg(windows)]
static SHOWN: std::sync::Mutex<Bar> = std::sync::Mutex::new(Bar::PLAIN);
/// Windows itself watches the pointer over the maximize button, to offer its window layouts there.
#[cfg(windows)]
static OVER_MAXIMIZE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Makes this frame draw a title bar of `height` with controls at `holes`.
pub fn title_bar(height: f32, holes: [(f32, f32); 3]) {
    *NEXT.lock().unwrap_or_else(|e| e.into_inner()) = Bar { height, buttons: height, holes, zoom: 1. }
}

/// What a press at `x`, `y` from the corner of a window that is `w` wide does. `None` leaves it
/// to the interface.
#[cfg(windows)]
fn title_part(bar: &Bar, x: f32, y: f32, w: f32) -> Option<u32> {
    let (x, y, w) = (x / bar.zoom, y / bar.zoom, w / bar.zoom);
    let from_end = w - x;
    if from_end <= BUTTONS {
        return (y < bar.buttons && (BUTTON..BUTTON * 2.).contains(&from_end)).then_some(HTMAXBUTTON);
    }
    (y < bar.height && !bar.holes.iter().any(|(a, b)| (*a..*b).contains(&x))).then_some(HTCAPTION)
}

// Native non-client hit tests run before press/move events can be batched
// by the frame limiter. No Rust pointers are retained by the window.
#[cfg(windows)]
pub fn native_frame(w: &Window, enabled: bool) {
    if let Ok(handle) = w.window_handle() {
        if let RawWindowHandle::Win32(raw) = handle.as_raw() {
            let hwnd = HWND(raw.hwnd.get() as _);
            unsafe {
                if enabled {
                    let _ = SetWindowSubclass(hwnd, Some(test_frame), 1, 0);
                    // Windows 11 DWM rounds the borderless window corners.
                    let corner: i32 = 2; // DWMWCP_ROUND
                    let _ = DwmSetWindowAttribute(
                        hwnd.0 as isize,
                        33, // DWMWA_WINDOW_CORNER_PREFERENCE
                        (&corner as *const i32).cast(),
                        std::mem::size_of::<i32>() as u32,
                    );
                } else {
                    let _ = RemoveWindowSubclass(hwnd, Some(test_frame), 1);
                }
            }
        }
    }
}

#[cfg(not(windows))]
pub fn native_frame(_w: &Window, _enabled: bool) {}

#[cfg(windows)]
unsafe extern "system" fn test_frame(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(hwnd, Some(test_frame), id);
    }
    use std::sync::atomic::Ordering::Relaxed;
    // The maximize button belongs to Windows, so its presses never reach the interface.
    let over = wp.0 as u32 == HTMAXBUTTON;
    let hot = match msg {
        WM_NCMOUSEMOVE => Some(over),
        WM_NCMOUSELEAVE | WM_MOUSEMOVE => Some(false),
        _ => None,
    };
    if let Some(hot) = hot {
        if OVER_MAXIMIZE.swap(hot, Relaxed) != hot {
            if hot {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE | TME_NONCLIENT,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut track);
            }
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
    match msg {
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if over => return LRESULT(0),
        WM_NCLBUTTONUP if over => {
            let _ = ShowWindow(hwnd, if IsZoomed(hwnd).as_bool() { SW_RESTORE } else { SW_MAXIMIZE });
            return LRESULT(0);
        }
        _ => {}
    }
    if msg == WM_NCHITTEST {
        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r).is_ok() {
            let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.;
            let x = (lp.0 as i16 as i32 - r.left) as f32 / scale;
            let y = ((lp.0 >> 16) as i16 as i32 - r.top) as f32 / scale;
            let w = (r.right - r.left) as f32 / scale;
            let h = (r.bottom - r.top) as f32 / scale;
            if !IsZoomed(hwnd).as_bool() {
                let edge = match (x < 7., x > w - 7., y < 7., y > h - 7.) {
                    (true, _, true, _) => Some(HTTOPLEFT),
                    (true, _, _, true) => Some(HTBOTTOMLEFT),
                    (_, true, true, _) => Some(HTTOPRIGHT),
                    (_, true, _, true) => Some(HTBOTTOMRIGHT),
                    (true, _, _, _) => Some(HTLEFT),
                    (_, true, _, _) => Some(HTRIGHT),
                    (_, _, true, _) => Some(HTTOP),
                    (_, _, _, true) => Some(HTBOTTOM),
                    _ => None,
                };
                if let Some(code) = edge {
                    return LRESULT(code as isize);
                }
            }
            let bar = *SHOWN.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(part) = title_part(&bar, x, y, w) {
                return LRESULT(part as isize);
            }
        }
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

/// Name and buttons of the window, above everything else.
#[cfg(windows)]
pub fn controls(ctx: &mut Context, w: &Window) {
    let bar = Bar { zoom: ctx.pixels_per_point / w.scale_factor() as f32, ..std::mem::replace(&mut *NEXT.lock().unwrap_or_else(|e| e.into_inner()), Bar::PLAIN) };
    *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = bar;
    if w.fullscreen().is_some() {
        return;
    }
    let over = OVER_MAXIMIZE.load(std::sync::atomic::Ordering::Relaxed);
    match buttons(ctx, bar.height == STRIP, bar.buttons, w.is_maximized(), over) {
        Some(0) => w.set_minimized(true),
        Some(1) => w.set_maximized(!w.is_maximized()),
        Some(_) => ctx.host_commands.push(rust_glass::context::HostCommand::Close),
        None => {}
    }
}
/// The three buttons, `h` tall. Returns the one that was pressed, from the left.
#[cfg(windows)]
fn buttons(ctx: &mut Context, name: bool, h: f32, maximized: bool, over_maximize: bool) -> Option<usize> {
    let a = ctx.screen;
    let id = Id::new("chrome");
    let layer = ctx.layer(id, Order::Bar);
    let strip = sub(a, 0., 0., a.width(), h);
    let mut ui = Ui::new(ctx, layer, id, strip);
    if name {
        text(&mut ui, rect(24., 7., 100., 26.), "Rustify", 13., Weight::Bold, WHITE);
    }
    let awake = if ui.ctx.input.focused { 1. } else { 0.45 };
    let mut pressed = None;
    let larger = if maximized { "Restore window" } else { "Maximize window" };
    for (n, label) in ["Minimize window", larger, "Close window"].into_iter().enumerate() {
        let b = rect(a.right() - BUTTONS + n as f32 * BUTTON, 0., BUTTON, h);
        let (r, _) = hit(&mut ui, n, b, tr(label));
        ui.ctx.cursor = if r.hovered { rust_glass::context::Cursor::Default } else { ui.ctx.cursor };
        let t = ui.ctx.animate_bool(r.id.with("lit"), r.hovered || n == 1 && over_maximize, Tuning::SNAP);
        let d = press(&mut ui, &r);
        let color = Color::white((1. - 0.3 * d) * awake + (1. - awake) * t);
        let ppp = ui.ctx.pixels_per_point;
        let mut p = ui.painter();
        let face = if n == 2 { Color::hex(0xc42b1c).fade(1. - 0.2 * d) } else { Color::white(0.1 - 0.03 * d) };
        p.fill(b, 0., face.fade(t));
        // Whole pixels keep the thin lines sharp.
        let g = Rect::from_center_size(b.center(), vec2(10., 10.)).snap(ppp);
        match n {
            0 => p.fill(rect(g.left(), g.center().y - 0.5, g.width(), 1.), 0., color),
            1 if maximized => {
                p.stroke(rect(g.left(), g.top() + 2., 8., 8.), Corner::Circular(1.5), 1., color);
                p.fill(rect(g.left() + 3., g.top(), 5.5, 1.), 0., color);
                p.fill(rect(g.right() - 1., g.top() + 1.5, 1., 5.5), 0., color)
            }
            1 => p.stroke(g, Corner::Circular(1.5), 1., color),
            _ => {
                p.line(g.min, g.max, 1.1, color);
                p.line(vec2(g.right(), g.top()), vec2(g.left(), g.bottom()), 1.1, color)
            }
        }
        if r.clicked() {
            pressed = Some(n)
        }
    }
    pressed
}
/// The buttons for a walk, which has no window.
#[cfg(all(windows, feature = "lab"))]
pub fn show_buttons(ctx: &mut Context) {
    let bar = std::mem::replace(&mut *NEXT.lock().unwrap_or_else(|e| e.into_inner()), Bar::PLAIN);
    *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = bar;
    buttons(ctx, bar.height == STRIP, bar.buttons, false, false);
}

/// Whether a press there would move the window and never reach the interface.
#[cfg(all(test, windows, feature = "lab"))]
pub fn moves_window(p: Vec2, w: f32) -> bool {
    title_part(&SHOWN.lock().unwrap_or_else(|e| e.into_inner()), p.x, p.y, w) == Some(HTCAPTION)
}

#[cfg(not(windows))]
pub fn controls(_ctx: &mut Context, _w: &Window) {}

/// The logo, 256 pixels wide.
pub fn logo() -> image::RgbaImage {
    image::load_from_memory(include_bytes!("../../../assets/rustify_logo_256.png")).expect("bundled logo").into_rgba8()
}

/// The logo for the window and the taskbar.
pub fn app_icon() -> rust_glass::WindowIcon {
    let small = image::imageops::thumbnail(&logo(), 64, 64);
    rust_glass::WindowIcon { width: 64, height: 64, rgba: small.into_raw() }
}

#[cfg(all(test, windows))]
#[test]
fn the_title_bar_moves_the_window_except_where_it_has_controls() {
    let bar = Bar { height: 48., buttons: 48., holes: [(0., 90.), (300., 700.), (820., 862.)], zoom: 2. };
    let at = |x: f32, y: f32| title_part(&bar, x * 2., y * 2., 2000.);
    assert_eq!(at(120., 20.), Some(HTCAPTION));
    assert_eq!(at(40., 20.), None, "back and forward");
    assert_eq!(at(500., 20.), None, "the search field");
    assert_eq!(at(120., 60.), None, "below the bar");
    assert_eq!(at(1000. - 69., 20.), Some(HTMAXBUTTON), "where Windows shows its layouts");
    assert_eq!((at(1000. - 20., 20.), at(1000. - 120., 20.)), (None, None), "close and minimize");
    assert_eq!(at(1000. - 69., 50.), None);
}

//! The Windows title bar a program draws itself, the way VS Code, Chrome and Windows
//! Terminal draw theirs: the window keeps the system's frame (its shadow,
//! resize edges and snapping), the caption is taken into the client area,
//! and the window tells the system what each point of it is
//! (`WM_NCHITTEST`). The title bar's empty space is the caption: the system
//! moves the window, maximizes it on a double click and shows the window
//! menu on a right click. The maximize button is the maximize button, over
//! which Windows 11 shows its snap layouts. The top edge resizes.
//!
//! Moving onto a screen of another scale works too: winit 0.30 would place
//! the window as if it had the system's caption and bounce it at the edge
//! between two screens; the system's suggested place is taken instead
//! (`WM_DPICHANGED`). One copy for every program built on Trellis.
//!
//! The program says where the caption and the maximize button are each
//! frame ([`set_regions`]); the rest of the window stays the program's. It
//! also keeps the program's window ([`window`]): what a system dialog (the
//! Microsoft Store's purchase window) is shown over. Elsewhere than Windows
//! every call does nothing and [`installed`] is false.
//!
//! The window's other ties to the system live here too: the system's material
//! behind a window ([`apply_system_backdrop`]: Mica or Acrylic on Windows,
//! vibrancy on macOS, none on Linux) and its settings about a window's look
//! ([`system_look`]: high contrast, less transparency).
//!
//! The only crate here allowed `unsafe` code, in its `ffi` module alone: a
//! window's messages and the system's settings are had only through Win32.

// The answers to the system's questions about a point and a press: only the Win32 window
// procedure asks them, but they are plain arithmetic the tests check on every system.
#[cfg(any(windows, test))]
mod hit;
mod material;
mod preferences;

pub use material::{Backdrop, Unavailable, apply_backdrop, apply_system_backdrop, clear_backdrop, preferred};
pub use preferences::{SystemLook, system_look};

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use raw_window_handle::HasWindowHandle;

/// A rectangle of the window's client area, in physical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Area {
    /// The area from the corners `min` (left, top) and `max` (right, bottom)
    /// in the UI's logical points, rounded to physical pixels at
    /// `pixels_per_point`: how a UI toolkit's rectangle becomes what
    /// [`set_regions`] takes.
    pub fn from_points(min: [f32; 2], max: [f32; 2], pixels_per_point: f32) -> Self {
        let pixel = |value: f32| (value * pixels_per_point).round() as i32;
        Self { left: pixel(min[0]), top: pixel(min[1]), right: pixel(max[0]), bottom: pixel(max[1]) }
    }
}

/// Where the UI last said the caption and the maximize button are.
#[derive(Clone, Copy, Debug, Default)]
struct Regions {
    caption: Option<Area>,
    maximize: Option<Area>,
    /// The app's own controls over the caption (the command centre): the
    /// app's, not the caption's.
    holes: [Option<Area>; MOST_HOLES],
}

/// Most controls over the caption [`set_regions_with_holes`] takes.
pub const MOST_HOLES: usize = 4;

/// The regions [`set_regions`] gave, read on each `WM_NCHITTEST`. Its critical
/// sections only copy a value in or out, so a panic never poisons it; were it
/// poisoned, reads fall back to no regions and writes are dropped.
static REGIONS: Mutex<Regions> = Mutex::new(Regions { caption: None, maximize: None, holes: [None; MOST_HOLES] });
/// The pointer is over the maximize button: the system has it then, and
/// the app hears nothing, so the button's highlight comes from here.
static HOVERED: AtomicBool = AtomicBool::new(false);

/// How to ask the UI to draw again, given to [`install`].
type Repaint = Arc<dyn Fn() + Send + Sync>;

/// The window taken over and how to have its UI draw again: written once the
/// system took the window ([`begin`]), cleared when the window is destroyed
/// ([`end`]).
struct Session {
    /// The app's window (a Win32 `HWND`).
    window: isize,
    /// How to ask the UI to draw again.
    #[cfg_attr(not(any(windows, test)), expect(dead_code, reason = "only Win32 says when the UI must draw again"))]
    repaint: Repaint,
}

/// The session, none while no window is taken over. Its critical sections
/// only move a value in or out (the app's closure is called outside it).
static SESSION: Mutex<Option<Session>> = Mutex::new(None);

/// The session locked; a lock poisoned by a panic elsewhere is still the
/// session, which is only ever replaced whole.
fn session() -> MutexGuard<'static, Option<Session>> {
    SESSION.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Take over `window` with `take` (the system's subclassing) unless a window
/// is taken over already; the session is written only once `take` succeeded,
/// so a failed attempt leaves nothing behind and a later one keeps its own
/// `repaint`. Whether a window is taken over. The lock is not held while
/// `take` runs: the system sends the window messages during it.
fn begin(window: isize, repaint: Repaint, take: impl FnOnce(isize) -> bool) -> bool {
    if session().is_some() {
        return true;
    }
    if !take(window) {
        return false;
    }
    session().get_or_insert(Session { window, repaint });
    true
}

/// The window `window` is gone: its session ends (when it is the one taken
/// over), and a later [`install`] may take over another.
#[cfg(any(windows, test))]
fn end(window: isize) {
    let mut session = session();
    if session.as_ref().is_some_and(|session| session.window == window) {
        *session = None;
        HOVERED.store(false, Ordering::SeqCst);
    }
}

/// Take over `window`'s caption; `repaint` asks the UI to draw again
/// (the maximize button's highlight changed).
///
/// The state is the whole process's: a process serves one program, and only
/// one window at a time is taken over. The answer is whether the process has
/// a window taken over ([`installed`]), not whether it is `window`: once one
/// is, a later call with any window changes nothing and answers `true`. When
/// the system refuses, nothing is kept and a later call tries again with its
/// own `repaint`; when the window taken over is destroyed, its state goes
/// with it. Elsewhere than Windows it answers `false`.
pub fn install(window: &impl HasWindowHandle, repaint: impl Fn() + Send + Sync + 'static) -> bool {
    if installed() {
        return true;
    }
    let Ok(handle) = window.window_handle() else { return false };
    let raw_window_handle::RawWindowHandle::Win32(handle) = handle.as_raw() else { return false };
    #[cfg(windows)]
    let take = ffi::install;
    #[cfg(not(windows))]
    let take = |_| false;
    begin(handle.hwnd.get(), Arc::new(repaint), take)
}

/// The program's window as a Win32 `HWND`, while [`install`] has it taken
/// over: what a system dialog would be shown over. One for the whole process.
pub fn window() -> Option<isize> {
    session().as_ref().map(|session| session.window)
}

/// Whether the system's frame is kept and asks the app where the caption is,
/// for the one window of the process [`install`] took over.
pub fn installed() -> bool {
    session().is_some()
}

/// Where the caption (the menu bar's empty space) and the maximize button
/// are now, in the window [`install`] took over: one set for the whole
/// process.
pub fn set_regions(caption: Option<Area>, maximize: Option<Area>) {
    set_regions_with_holes(caption, maximize, &[]);
}

/// [`set_regions`] with the app's own controls that lie over the caption
/// (`holes`, at most [`MOST_HOLES`]; the command centre in the middle of
/// the title bar): those stay the app's. More than [`MOST_HOLES`] is the
/// program's mistake: debug builds stop on it, release builds keep the first.
pub fn set_regions_with_holes(caption: Option<Area>, maximize: Option<Area>, holes: &[Area]) {
    debug_assert!(holes.len() <= MOST_HOLES, "at most {MOST_HOLES} controls over the caption, not {}", holes.len());
    let mut kept = [None; MOST_HOLES];
    for (slot, hole) in kept.iter_mut().zip(holes) {
        *slot = Some(*hole);
    }
    if let Ok(mut regions) = REGIONS.lock() {
        *regions = Regions { caption, maximize, holes: kept };
    }
}

/// Where the program last said the caption, the maximize button and its
/// own controls over the caption are ([`set_regions_with_holes`]): what the
/// system's questions are answered from. A program's tests read it to check
/// what its title bar reported; it works everywhere, like `set_regions`.
pub fn current_regions() -> (Option<Area>, Option<Area>, Vec<Area>) {
    let regions = regions();
    (regions.caption, regions.maximize, regions.holes.iter().flatten().copied().collect())
}

/// Whether the pointer is over the maximize button.
pub fn maximize_hovered() -> bool {
    HOVERED.load(Ordering::SeqCst)
}

/// Note whether the pointer is over the maximize button, and have the UI
/// draw again when that changed.
#[cfg(any(windows, test))]
fn hover(over: bool) {
    if HOVERED.swap(over, Ordering::SeqCst) != over {
        repaint();
    }
}

/// Ask the UI to draw again, through the app's `repaint`, called outside
/// the session's lock. It runs inside the window procedure, which the system
/// calls across a boundary no panic may cross: a panic in it is stopped here
/// (the panic hook has reported it), and only that repaint is lost.
#[cfg(any(windows, test))]
fn repaint() {
    let repaint = session().as_ref().map(|session| Arc::clone(&session.repaint));
    if let Some(repaint) = repaint {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| repaint()));
    }
}

/// The regions as the UI last set them.
fn regions() -> Regions {
    REGIONS.lock().map(|regions| *regions).unwrap_or_default()
}

/// The window's messages, through Win32: the only code here that is
/// `unsafe`.
#[cfg(windows)]
#[allow(unsafe_code, reason = "the Win32 calls; the only unsafe code Trellis allows")]
mod ffi {
    use std::cell::Cell;

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
    use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetDoubleClickTime, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent,
    };
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnableMenuItem, GetClientRect, GetMessageTime, GetSystemMenu, HTCAPTION, HTCLIENT, HTMAXBUTTON, HTTOP,
        HTTOPLEFT, HTTOPRIGHT, IsZoomed, MF_BYCOMMAND, MF_ENABLED, MF_GRAYED, NCCALCSIZE_PARAMS, PostMessageW,
        SC_CLOSE, SC_MAXIMIZE, SC_MOVE, SC_RESTORE, SC_SIZE, SM_CXDOUBLECLK, SM_CXPADDEDBORDER, SM_CYDOUBLECLK,
        SM_CYFRAME, SW_MAXIMIZE, SW_RESTORE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
        SetMenuDefaultItem, SetWindowPos, ShowWindow, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_DPICHANGED,
        WM_MOUSEMOVE, WM_NCCALCSIZE, WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP,
        WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WM_NCRBUTTONUP, WM_SYSCOMMAND,
    };

    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW};

    use super::hit::{Hit, Press};

    thread_local! {
        /// The last press on the caption, for double clicks.
        static PRESSED: Cell<Option<Press>> = const { Cell::new(None) };
        /// The left button went down on the maximize button and has not come up
        /// or left it since: only its release there is a click.
        static MAXIMIZE_PRESSED: Cell<bool> = const { Cell::new(false) };
    }

    /// This subclass among the window's.
    const SUBCLASS: usize = 0x5752_4D46;

    /// Subclass the window and have its frame computed again without the
    /// caption; whether the subclass was taken.
    pub(crate) fn install(hwnd: HWND) -> bool {
        PRESSED.set(None);
        MAXIMIZE_PRESSED.set(false);
        // SAFETY: `hwnd` is the app's live window and this runs on its
        // thread (the UI's creator); `subclass` has SUBCLASSPROC's signature.
        let taken = unsafe { SetWindowSubclass(hwnd, Some(subclass), SUBCLASS, 0) } != 0;
        if taken {
            // The frame is computed again at once, without the caption.
            // SAFETY: as above; only the frame changes (no move, size or order).
            unsafe {
                SetWindowPos(
                    hwnd,
                    0,
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                )
            };
        }
        taken
    }

    /// Whether a high-contrast theme is on; `None` when the system does not say.
    pub(crate) fn high_contrast() -> Option<bool> {
        let mut info = HIGHCONTRASTW {
            cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
            dwFlags: 0,
            lpszDefaultScheme: std::ptr::null_mut(),
        };
        // SAFETY: a query of the system into a filled local of the size it is told.
        let read = unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, info.cbSize, (&raw mut info).cast(), 0) } != 0;
        read.then_some(info.dwFlags & HCF_HIGHCONTRASTON != 0)
    }

    /// Whether the user's "transparency effects" are on (the Personalize setting
    /// `EnableTransparency`); `None` where the system has no such setting.
    pub(crate) fn transparency_effects() -> Option<bool> {
        let key = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let name = wide("EnableTransparency");
        let mut value: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        // SAFETY: null-terminated names that outlive the call, and a DWORD local of the
        // size it is told; only a DWORD is accepted.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&raw mut value).cast(),
                &mut size,
            )
        };
        (status == ERROR_SUCCESS).then_some(value != 0)
    }

    /// `text` as a null-terminated UTF-16 string, as Win32 takes names.
    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Whether the window is maximized.
    fn maximized(hwnd: HWND) -> bool {
        // SAFETY: a query of the live window.
        unsafe { IsZoomed(hwnd) != 0 }
    }

    /// The resize border's thickness at the window's DPI: what a maximized
    /// window reaches past the screen by.
    fn border(hwnd: HWND) -> i32 {
        // SAFETY: queries of the live window and of the system.
        unsafe {
            let dpi = GetDpiForWindow(hwnd);
            GetSystemMetricsForDpi(SM_CYFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
        }
    }

    /// Hand a message on to the window's next procedure.
    fn next(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        // SAFETY: the message as it came, to the window's next procedure.
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }

    /// The point of a mouse message (signed screen coordinates).
    fn point(lparam: LPARAM) -> POINT {
        POINT { x: i32::from((lparam & 0xFFFF) as u16 as i16), y: i32::from(((lparam >> 16) & 0xFFFF) as u16 as i16) }
    }

    /// Restore a maximized window, maximize any other.
    fn toggle_maximized(hwnd: HWND) {
        let command = if maximized(hwnd) { SW_RESTORE } else { SW_MAXIMIZE };
        // SAFETY: the live window.
        unsafe { ShowWindow(hwnd, command) };
    }

    /// Whether this press on the caption completes a double click. winit
    /// cancels the system's caption loop on each press (a dummy mouse
    /// move, so its event loop does not stall), and the system then misses
    /// the second click: the window counts them itself.
    fn caption_double_click(hwnd: HWND, lparam: LPARAM) -> bool {
        let at = point(lparam);
        // SAFETY: queries of the system and of the current message.
        let (time, limit, reach) = unsafe {
            let dpi = GetDpiForWindow(hwnd);
            (
                GetMessageTime() as u32,
                GetDoubleClickTime(),
                (GetSystemMetricsForDpi(SM_CXDOUBLECLK, dpi), GetSystemMetricsForDpi(SM_CYDOUBLECLK, dpi)),
            )
        };
        let press = Press { time, x: at.x, y: at.y };
        let double = super::hit::double_click(PRESSED.get(), press, limit, reach);
        PRESSED.set(if double { None } else { Some(press) });
        double
    }

    /// The window menu (restore, move, size, minimize, maximize, close)
    /// where the caption was right-clicked, as the system's caption shows it.
    fn window_menu(hwnd: HWND, lparam: LPARAM) {
        let at = point(lparam);
        let zoomed = maximized(hwnd);
        let state = |enabled: bool| MF_BYCOMMAND | if enabled { MF_ENABLED } else { MF_GRAYED };
        // SAFETY: the live window's own menu, shown modally on its thread;
        // the chosen command goes back to the window as the system's would.
        unsafe {
            let menu = GetSystemMenu(hwnd, 0);
            if menu == 0 {
                return;
            }
            EnableMenuItem(menu, SC_RESTORE, state(zoomed));
            EnableMenuItem(menu, SC_MOVE, state(!zoomed));
            EnableMenuItem(menu, SC_SIZE, state(!zoomed));
            EnableMenuItem(menu, SC_MAXIMIZE, state(!zoomed));
            SetMenuDefaultItem(menu, SC_CLOSE, 0);
            let command = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, 0, hwnd, std::ptr::null());
            if command != 0 {
                PostMessageW(hwnd, WM_SYSCOMMAND, command as WPARAM, 0);
            }
        }
    }

    /// The caption is the client's (`WM_NCCALCSIZE` with `wparam` true):
    /// keep the system's left, right and bottom edges, and the top where
    /// the window begins (below the screen's top when maximized, past which
    /// the window reaches).
    fn calc_size(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        let params = lparam as *mut NCCALCSIZE_PARAMS;
        if params.is_null() {
            return next(hwnd, message, wparam, lparam);
        }
        // SAFETY: with `wparam` true, `lparam` is this call's NCCALCSIZE_PARAMS, not null.
        let top = unsafe { (*params).rgrc[0].top };
        let result = next(hwnd, message, wparam, lparam);
        if result != 0 {
            return result;
        }
        let inset = if maximized(hwnd) { border(hwnd) } else { 0 };
        // SAFETY: as above.
        unsafe { (*params).rgrc[0].top = top + inset };
        0
    }

    /// Onto a screen of another scale (`WM_DPICHANGED`): winit takes the new
    /// scale, then places the window as if it had the system's caption, a
    /// caption taller than the window it gives back and nudged until wholly
    /// on the new screen. Its centre then falls back on the old screen, whose
    /// scale it takes again: the window bounces at the edge and never
    /// crosses. The system's suggested place, as WM_DPICHANGED asks, keeps
    /// the pointer where it is on the window.
    fn dpi_changed(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        let suggested = lparam as *const RECT;
        if suggested.is_null() {
            return next(hwnd, message, wparam, lparam);
        }
        // SAFETY: WM_DPICHANGED's `lparam` is the suggested RECT, valid during the call, not null.
        let suggested = unsafe { *suggested };
        let result = next(hwnd, message, wparam, lparam);
        let (width, height) = (suggested.right - suggested.left, suggested.bottom - suggested.top);
        // SAFETY: the live window, moved and sized only.
        unsafe { SetWindowPos(hwnd, 0, suggested.left, suggested.top, width, height, SWP_NOZORDER | SWP_NOACTIVATE) };
        result
    }

    /// What a point of the window is (`WM_NCHITTEST`): the system's answer
    /// unless it says client, where the app's regions decide.
    fn hit_test(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        let system = next(hwnd, message, wparam, lparam);
        if system != HTCLIENT as LRESULT {
            return system;
        }
        let mut at = point(lparam);
        let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: the live window, and locals that outlive the calls.
        unsafe {
            ScreenToClient(hwnd, &mut at);
            GetClientRect(hwnd, &mut client);
        }
        let code = match super::hit::hit(&super::regions(), at.x, at.y, client.right, border(hwnd), maximized(hwnd)) {
            Hit::Client => HTCLIENT,
            Hit::Top => HTTOP,
            Hit::TopLeft => HTTOPLEFT,
            Hit::TopRight => HTTOPRIGHT,
            Hit::Caption => HTCAPTION,
            Hit::Maximize => HTMAXBUTTON,
        };
        code as LRESULT
    }

    /// The pointer moved over the frame (`WM_NCMOUSEMOVE`): the maximize
    /// button's hover, and hearing when the pointer leaves it for outside
    /// the window.
    fn frame_mouse_move(hwnd: HWND, over_maximize: bool) {
        if over_maximize {
            let mut track = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE | TME_NONCLIENT,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            // SAFETY: a filled local for the live window.
            unsafe { TrackMouseEvent(&mut track) };
        }
        super::hover(over_maximize);
    }

    /// The left button over the frame (`WM_NCLBUTTON*`) where it is the
    /// maximize button's: the button is the app's to draw and to press (the
    /// system would draw its own old one over it), and a release on it
    /// maximizes only after a press on it. Other presses and releases end a
    /// press on it and go on as they came.
    fn maximize_button(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        let over = wparam == HTMAXBUTTON as WPARAM;
        let mut pressed = MAXIMIZE_PRESSED.get();
        let clicked = super::hit::maximize_click(&mut pressed, message != WM_NCLBUTTONUP, over);
        MAXIMIZE_PRESSED.set(pressed);
        if clicked {
            toggle_maximized(hwnd);
        }
        if over { 0 } else { next(hwnd, message, wparam, lparam) }
    }

    /// The window is being destroyed (`WM_NCDESTROY`, its last message): the
    /// subclass is taken off and the session ends, so a window made later
    /// may be taken over afresh.
    fn destroyed(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        PRESSED.set(None);
        MAXIMIZE_PRESSED.set(false);
        // SAFETY: the live window's own subclass, removed on its thread.
        unsafe { RemoveWindowSubclass(hwnd, Some(subclass), SUBCLASS) };
        super::end(hwnd);
        next(hwnd, message, wparam, lparam)
    }

    /// The window's subclass procedure: the frame without the caption, what
    /// each point is (`WM_NCHITTEST`), double clicks and the window menu on the
    /// caption, the maximize button's hover and the place after a change of
    /// scale; every other message goes on as it came.
    extern "system" fn subclass(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        let maximize = HTMAXBUTTON as WPARAM;
        let caption = HTCAPTION as WPARAM;
        if matches!(message, WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK | WM_NCLBUTTONUP) && wparam != caption {
            return maximize_button(hwnd, message, wparam, lparam);
        }
        match message {
            WM_NCLBUTTONDOWN if caption_double_click(hwnd, lparam) => {
                MAXIMIZE_PRESSED.set(false);
                toggle_maximized(hwnd);
                0
            }
            WM_NCLBUTTONDBLCLK => {
                MAXIMIZE_PRESSED.set(false);
                PRESSED.set(None);
                toggle_maximized(hwnd);
                0
            }
            WM_NCRBUTTONUP if wparam == caption => {
                window_menu(hwnd, lparam);
                0
            }
            WM_NCCALCSIZE if wparam != 0 => calc_size(hwnd, message, wparam, lparam),
            WM_DPICHANGED => dpi_changed(hwnd, message, wparam, lparam),
            WM_NCHITTEST => hit_test(hwnd, message, wparam, lparam),
            // A press on the caption ends one on the maximize button.
            WM_NCLBUTTONDOWN | WM_NCLBUTTONUP => {
                MAXIMIZE_PRESSED.set(false);
                next(hwnd, message, wparam, lparam)
            }
            WM_NCDESTROY => destroyed(hwnd, message, wparam, lparam),
            WM_NCMOUSEMOVE => {
                frame_mouse_move(hwnd, wparam == maximize);
                next(hwnd, message, wparam, lparam)
            }
            WM_NCMOUSELEAVE | WM_MOUSEMOVE => {
                MAXIMIZE_PRESSED.set(false);
                super::hover(false);
                next(hwnd, message, wparam, lparam)
            }
            _ => next(hwnd, message, wparam, lparam),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_regions_set_are_read_back() {
        let area = |left| Area { left, top: 0, right: left + 10, bottom: 40 };
        set_regions_with_holes(Some(area(0)), Some(area(100)), &[area(20), area(40)]);
        assert_eq!(current_regions(), (Some(area(0)), Some(area(100)), vec![area(20), area(40)]));
        set_regions(None, None);
        assert_eq!(current_regions(), (None, None, vec![]));
    }

    #[test]
    fn points_become_rounded_physical_pixels() {
        let area = Area::from_points([10.2, 0.0], [100.5, 35.0], 1.5);
        assert_eq!(area, Area { left: 15, top: 0, right: 151, bottom: 53 });
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "at most 4 controls over the caption")]
    fn more_controls_over_the_caption_than_kept_stop_a_debug_build() {
        let hole = Area { left: 0, top: 0, right: 10, bottom: 10 };
        set_regions_with_holes(None, None, &[hole; MOST_HOLES + 1]);
    }

    /// A repaint that counts its calls in `count`.
    fn counting(count: &Arc<std::sync::atomic::AtomicUsize>) -> Repaint {
        let count = Arc::clone(count);
        Arc::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        })
    }

    /// The one test of the process's session (tests run in parallel threads).
    #[test]
    fn a_session_begins_once_taken_ends_with_its_window_and_outlives_a_panicking_repaint() {
        let (refused, taken) = (Arc::default(), Arc::default());
        assert!(!begin(7, counting(&refused), |_| false));
        assert_eq!((installed(), window()), (false, None), "a refusal leaves nothing behind");
        assert!(begin(7, counting(&taken), |_| true));
        assert_eq!((installed(), window()), (true, Some(7)));
        hover(true);
        hover(true);
        hover(false);
        assert_eq!((refused.load(Ordering::SeqCst), taken.load(Ordering::SeqCst)), (0, 2), "the taken one's repaint");

        let mut asked = false;
        assert!(begin(8, counting(&refused), |_| {
            asked = true;
            true
        }));
        assert_eq!((asked, window()), (false, Some(7)), "one window at a time");
        hover(true);
        end(8);
        assert_eq!((window(), maximize_hovered()), (Some(7), true), "another window's end changes nothing");
        end(7);
        assert_eq!((installed(), window(), maximize_hovered()), (false, None, false), "the window's end ends it");

        assert!(begin(9, Arc::new(|| panic!("the app's repaint")), |_| true));
        hover(true);
        hover(false);
        assert_eq!(window(), Some(9), "a panicking repaint is stopped, and the session stays usable");
        end(9);
        assert!(!installed());
    }
}

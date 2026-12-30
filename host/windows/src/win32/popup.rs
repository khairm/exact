//! A window without a frame, above the others (LLP 1271.008 D11).
use super::*;
use windows_sys::Win32::Graphics::Dwm::*;

const POPUP: u32 = WM_APP + 55;
/// The parts of a frame. The system menu stays, which neither an overlay nor a full screen has.
const FRAME: WINDOW_STYLE = WS_OVERLAPPEDWINDOW & !WS_SYSMENU;

/// Take the frame of `window` and keep it above the others, or undo both. The outer size stays.
/// False for an overlay and in full screen.
pub fn set_popup(window: HWND, popup: bool) -> bool {
    unsafe { SendMessageW(window, POPUP, popup.into(), 0) != 0 }
}

/// Only the window's own thread can write the style: it also holds whether the window shows.
pub(super) unsafe fn handle(hwnd: HWND, message: u32, w: usize) -> Option<isize> {
    if message != POPUP {
        return None;
    }
    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
    if style & WS_SYSMENU == 0 {
        return Some(0);
    }
    let extra = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    let (style, extra, order, corners) = match w {
        0 => (
            style & !WS_POPUP | FRAME,
            extra & !WS_EX_TOOLWINDOW,
            HWND_NOTOPMOST,
            DWMWCP_DEFAULT,
        ),
        _ => (
            style & !FRAME | WS_POPUP,
            extra | WS_EX_TOOLWINDOW,
            HWND_TOPMOST,
            DWMWCP_ROUND,
        ),
    };
    SetWindowLongW(hwnd, GWL_STYLE, style as i32);
    SetWindowLongW(hwnd, GWL_EXSTYLE, extra as i32);
    // Windows 10 has no round corners and refuses.
    let attribute = DWMWA_WINDOW_CORNER_PREFERENCE as u32;
    DwmSetWindowAttribute(hwnd, attribute, (&raw const corners).cast(), 4);
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED;
    Some((SetWindowPos(hwnd, order, 0, 0, 0, 0, flags) != 0).into())
}

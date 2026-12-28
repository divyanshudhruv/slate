use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, IsIconic, IsWindowVisible, SetWindowPos, GWL_EXSTYLE, GWL_HWNDPARENT,
    HWND_NOTOPMOST, HWND_TOP, SWP_NOACTIVATE, SWP_SHOWWINDOW, WS_EX_NOACTIVATE,
};

use super::{geometry::content_rect_screen, lifecycle::set_long_ptr};
use crate::win::stack::scale_factor;

use crate::core::overlay::clamp_popup;

pub(crate) fn popup_rect(
    host: isize,
    anchor: (f32, f32),
    size: (f32, f32),
) -> Option<(i32, i32, i32, i32)> {
    let (x, y, _, _) = content_rect_screen(host, 0.0)?;
    let scale = scale_factor(host);
    unsafe {
        let hwnd = HWND(host as *mut _);
        if IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
            return None;
        }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return None;
        }
        let r = info.rcWork;
        Some(clamp_popup(
            (
                x + (anchor.0 * scale).round() as i32,
                y + (anchor.1 * scale).round() as i32,
            ),
            (
                (size.0 * scale).ceil() as i32,
                (size.1 * scale).ceil() as i32,
            ),
            (r.left, r.top, r.right, r.bottom),
        ))
    }
}

/// Attach a GPUI popup to its host, demoting GPUI's globally topmost popup style.
/// The owned window stays above the Slate group, but can sit below unrelated foreground apps.
pub(crate) fn place_popup(
    popup: isize,
    host: isize,
    rect: (i32, i32, i32, i32),
    passive: bool,
    initial: bool,
) -> bool {
    let hwnd = HWND(popup as *mut _);
    let (x, y, w, h) = rect;
    unsafe {
        if initial {
            if !set_long_ptr(hwnd, GWL_HWNDPARENT, host) {
                return false;
            }
            if passive {
                let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                if !set_long_ptr(hwnd, GWL_EXSTYLE, style | WS_EX_NOACTIVATE.0 as isize) {
                    return false;
                }
            }
            if SetWindowPos(hwnd, Some(HWND_NOTOPMOST), x, y, w, h, SWP_NOACTIVATE).is_err() {
                return false;
            }
        }
        SetWindowPos(
            hwnd,
            Some(HWND_TOP),
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        )
        .is_ok()
    }
}

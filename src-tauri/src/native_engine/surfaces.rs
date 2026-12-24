use std::ffi::c_void;
use std::mem::size_of;

use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
    IsIconic, IsWindow, IsWindowVisible, GWL_EXSTYLE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

use super::behavior::WorkArea;

#[derive(Debug, Clone, Copy)]
pub struct PerchSurface {
    pub hwnd: HWND,
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PerchSurface {
    pub fn width(self) -> i32 {
        self.right - self.left
    }
}

fn get_visible_rect(hwnd: HWND) -> Option<RECT> {
    let mut rc: RECT = unsafe { std::mem::zeroed() };
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut rc as *mut RECT as *mut c_void,
            size_of::<RECT>() as u32,
        )
    };
    if hr == 0 && rc.right > rc.left && rc.bottom > rc.top {
        return Some(rc);
    }
    if unsafe { GetWindowRect(hwnd, &mut rc) } != 0 && rc.right > rc.left && rc.bottom > rc.top {
        return Some(rc);
    }
    None
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            &mut cloaked as *mut u32 as *mut c_void,
            size_of::<u32>() as u32,
        )
    };
    hr == 0 && cloaked != 0
}

fn is_ignored_shell_class(hwnd: HWND) -> bool {
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return true;
    }
    let name = String::from_utf16_lossy(&buf[..len as usize]);
    matches!(
        name.as_str(),
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "NotifyIconOverflowWindow"
            | "Windows.UI.Core.CoreWindow"
            | "ApplicationFrameInputSinkWindow"
            | "KoorStudioPerepetWindow"
            | "KoorStudioPerepetToy"
            | "KoorStudioPerepetAimCapture"
    )
}

struct EnumCtx {
    exclude_pid: u32,
    wa: WorkArea,
    min_top: i32,
    max_top: i32,
    min_w: i32,
    min_h: i32,
    out: Vec<PerchSurface>,
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam as *mut EnumCtx);
    if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
        return 1;
    }
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == ctx.exclude_pid {
        return 1;
    }
    let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    if (ex & WS_EX_TOOLWINDOW) != 0 || (ex & WS_EX_NOACTIVATE) != 0 {
        return 1;
    }
    if is_cloaked(hwnd) || is_ignored_shell_class(hwnd) {
        return 1;
    }
    let Some(rc) = get_visible_rect(hwnd) else {
        return 1;
    };
    if (rc.right - rc.left) < ctx.min_w || (rc.bottom - rc.top) < ctx.min_h {
        return 1;
    }
    // Keep windows that intersect the active monitor horizontally even if their top is high
    // (we still need higher z-order windows for occlusion checking!).
    if rc.right <= ctx.wa.left || rc.left >= ctx.wa.right {
        return 1;
    }
    ctx.out.push(PerchSurface {
        hwnd,
        left: rc.left,
        top: rc.top,
        right: rc.right,
        bottom: rc.bottom,
    });
    1
}

/// Enumerates visible top-level application windows in exact front-to-back Z-order.
pub fn enumerate_app_windows(exclude_pid: u32, wa: WorkArea, dpi_scale: f64) -> Vec<PerchSurface> {
    let mut ctx = EnumCtx {
        exclude_pid,
        wa,
        min_top: wa.top + (52.0 * dpi_scale).round() as i32,
        max_top: wa.bottom - (36.0 * dpi_scale).round() as i32,
        min_w: (160.0 * dpi_scale).round() as i32,
        min_h: (80.0 * dpi_scale).round() as i32,
        out: Vec::with_capacity(24),
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), &mut ctx as *mut EnumCtx as LPARAM);
    }
    let _ = (ctx.min_top, ctx.max_top);
    ctx.out
}

/// Returns true if any higher Z-order window covers the point `(x, y)`.
fn is_point_occluded(higher_windows: &[PerchSurface], x: i32, y: i32) -> bool {
    higher_windows
        .iter()
        .any(|w| x >= w.left && x <= w.right && y >= w.top && y <= w.bottom)
}

/// Finds the topmost un-occluded app window whose top edge lies between `y_min` and `y_max`
/// and whose horizontal span contains `center_x`.
pub fn find_landing_surface(
    windows: &[PerchSurface],
    wa: WorkArea,
    center_x: i32,
    y_min: i32,
    y_max: i32,
    dpi_scale: f64,
) -> Option<PerchSurface> {
    let edge_inset = (20.0 * dpi_scale).round() as i32;
    let valid_top_min = wa.top + (52.0 * dpi_scale).round() as i32;
    let valid_top_max = wa.bottom - (34.0 * dpi_scale).round() as i32;

    for (idx, &w) in windows.iter().enumerate() {
        if w.top < valid_top_min || w.top > valid_top_max {
            continue;
        }
        if center_x < w.left + edge_inset || center_x > w.right - edge_inset {
            continue;
        }
        if w.top >= y_min && w.top <= y_max {
            // Check slightly below top edge so a covering window in front blocks landing
            if !is_point_occluded(&windows[..idx], center_x, w.top + 4) {
                return Some(w);
            }
        }
    }
    None
}

/// Validates that a currently perched window still exists, is visible, un-minimized,
/// inside perchable screen bounds, and uncovered at `center_x`.
pub fn validate_perch(
    target: HWND,
    center_x: i32,
    exclude_pid: u32,
    wa: WorkArea,
    dpi_scale: f64,
) -> Option<PerchSurface> {
    unsafe {
        if target.is_null()
            || IsWindow(target) == 0
            || IsWindowVisible(target) == 0
            || IsIconic(target) != 0
        {
            return None;
        }
    }
    if is_cloaked(target) {
        return None;
    }

    let windows = enumerate_app_windows(exclude_pid, wa, dpi_scale);
    let idx = windows.iter().position(|w| w.hwnd == target)?;
    let w = windows[idx];

    let valid_top_min = wa.top + (44.0 * dpi_scale).round() as i32;
    let valid_top_max = wa.bottom - (28.0 * dpi_scale).round() as i32;
    if w.top < valid_top_min || w.top > valid_top_max || w.width() < (140.0 * dpi_scale).round() as i32 {
        return None;
    }

    // If another window moved in front and covers our perch spot, let the pet drop gracefully!
    if is_point_occluded(&windows[..idx], center_x, w.top + 4) {
        return None;
    }
    Some(w)
}

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, POINT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetStockObject, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLACK_BRUSH, BLENDFUNCTION,
    DIB_RGB_COLORS, HBITMAP, HBRUSH, HDC, HGDIOBJ,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, LoadCursorW, RegisterClassExW,
    SetForegroundWindow, SetLayeredWindowAttributes, SetWindowPos, ShowWindow, UpdateLayeredWindow,
    HWND_TOPMOST, IDC_CROSS, LWA_ALPHA, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN, SWP_NOACTIVATE, SWP_NOSIZE, SW_SHOW, SW_SHOWNOACTIVATE, ULW_ALPHA,
    WNDCLASSEXW, WNDPROC, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    WS_POPUP,
};

use super::behavior::WorkArea;
use super::canvas::PremulBgraCanvas;
use super::font::{draw_text_logical, measure_text_logical};
use super::surfaces;
pub use super::toy_art::{draw_toy_art, ToyKind};

const TOY_CLASS: &str = "KoorStudioPerepetToy";
const AIM_PREVIEW_CLASS: &str = "KoorStudioPerepetAimPreview";
const AIM_CAPTURE_CLASS: &str = "KoorStudioPerepetAimCapture";
const TOY_STAGE_LOGICAL: i32 = 44;
const AIM_PREVIEW_W_LOGICAL: i32 = 136;
const AIM_PREVIEW_H_LOGICAL: i32 = 76;
const TOY_GRAVITY_LOGICAL: f64 = 1650.0;
const TOY_LIFETIME_SECS: u64 = 18;

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn register_toy_window_classes(hinstance: HINSTANCE, aim_wnd_proc: WNDPROC) {
    let toy_class_wide = to_wide(TOY_CLASS);
    let wc_toy = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(DefWindowProcW),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: null_mut(),
        hCursor: null_mut(),
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: toy_class_wide.as_ptr(),
        hIconSm: null_mut(),
    };

    let preview_class_wide = to_wide(AIM_PREVIEW_CLASS);
    let wc_preview = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(DefWindowProcW),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: null_mut(),
        hCursor: null_mut(),
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: preview_class_wide.as_ptr(),
        hIconSm: null_mut(),
    };

    let aim_class_wide = to_wide(AIM_CAPTURE_CLASS);
    let wc_aim = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: aim_wnd_proc,
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: null_mut(),
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_CROSS) },
        hbrBackground: unsafe { GetStockObject(BLACK_BRUSH) as HBRUSH },
        lpszMenuName: null(),
        lpszClassName: aim_class_wide.as_ptr(),
        hIconSm: null_mut(),
    };

    unsafe {
        let _ = RegisterClassExW(&wc_toy);
        let _ = RegisterClassExW(&wc_preview);
        let _ = RegisterClassExW(&wc_aim);
    }
}

/// Interactive desktop Aim & Throw session:
/// - `capture_hwnd`: 0 KB invisible fullscreen click/drag catcher (`LWA_ALPHA = 1`)
/// - `preview_hwnd`: tiny floating pixel preview following the cursor with throw-direction dots!
pub struct AimSession {
    pub kind: ToyKind,
    pub capture_hwnd: HWND,
    pub preview_hwnd: HWND,
    pub dpi_scale: f64,
    pub preview_w: i32,
    pub preview_h: i32,
    pub cursor_screen: (i32, i32),
    pub press_screen: Option<(i32, i32)>,
    hdc: HDC,
    bitmap: HBITMAP,
    old_obj: HGDIOBJ,
    bits: *mut u8,
}

impl AimSession {
    pub fn spawn(
        hinstance: HINSTANCE,
        kind: ToyKind,
        cursor_screen: (i32, i32),
        dpi_scale: f64,
    ) -> Option<Self> {
        let vx = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
        let vy = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
        let vw = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) }.max(1920);
        let vh = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) }.max(1080);

        let aim_class_wide = to_wide(AIM_CAPTURE_CLASS);
        let aim_title_wide = to_wide("Perepet Aim");
        let capture_hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                aim_class_wide.as_ptr(),
                aim_title_wide.as_ptr(),
                WS_POPUP,
                vx,
                vy,
                vw,
                vh,
                null_mut(),
                null_mut(),
                hinstance,
                null(),
            )
        };
        if capture_hwnd.is_null() {
            return None;
        }
        unsafe {
            // Alpha = 1/255: completely invisible, 0 KB bitmap, intercepts click/drag/ESC cleanly!
            let _ = SetLayeredWindowAttributes(capture_hwnd, 0, 1, LWA_ALPHA);
            ShowWindow(capture_hwnd, SW_SHOW);
            SetWindowPos(capture_hwnd, HWND_TOPMOST, vx, vy, vw, vh, 0);
            SetForegroundWindow(capture_hwnd);
        }

        let preview_w = (AIM_PREVIEW_W_LOGICAL as f64 * dpi_scale).round() as i32;
        let preview_h = (AIM_PREVIEW_H_LOGICAL as f64 * dpi_scale).round() as i32;
        let preview_class_wide = to_wide(AIM_PREVIEW_CLASS);
        let preview_title_wide = to_wide("Perepet Aim Preview");
        let preview_hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT,
                preview_class_wide.as_ptr(),
                preview_title_wide.as_ptr(),
                WS_POPUP,
                0,
                0,
                preview_w,
                preview_h,
                null_mut(),
                null_mut(),
                hinstance,
                null(),
            )
        };
        if preview_hwnd.is_null() {
            unsafe {
                DestroyWindow(capture_hwnd);
            }
            return None;
        }

        let (hdc, bitmap, old_obj, bits) = unsafe {
            let hdc = CreateCompatibleDC(null_mut());
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = preview_w;
            bmi.bmiHeader.biHeight = -preview_h;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;
            let mut bits: *mut c_void = null_mut();
            let bitmap = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            let old_obj = SelectObject(hdc, bitmap as HGDIOBJ);
            (hdc, bitmap, old_obj, bits as *mut u8)
        };

        let mut session = Self {
            kind,
            capture_hwnd,
            preview_hwnd,
            dpi_scale,
            preview_w,
            preview_h,
            cursor_screen,
            press_screen: None,
            hdc,
            bitmap,
            old_obj,
            bits,
        };
        session.render_and_position();
        unsafe {
            ShowWindow(preview_hwnd, SW_SHOWNOACTIVATE);
            SetWindowPos(
                preview_hwnd,
                HWND_TOPMOST,
                cursor_screen.0 - preview_w / 2,
                cursor_screen.1 - (26.0 * dpi_scale).round() as i32,
                preview_w,
                preview_h,
                SWP_NOACTIVATE,
            );
        }
        Some(session)
    }

    pub fn update_cursor(&mut self, cursor_screen: (i32, i32)) {
        self.cursor_screen = cursor_screen;
        self.render_and_position();
    }

    pub fn render_and_position(&mut self) {
        let len = (self.preview_w as usize) * (self.preview_h as usize) * 4;
        let pixels = unsafe { std::slice::from_raw_parts_mut(self.bits, len) };
        let mut canvas = PremulBgraCanvas {
            width: self.preview_w,
            height: self.preview_h,
            dpi_scale: self.dpi_scale,
            pixels,
        };
        canvas.clear();

        let center_x = AIM_PREVIEW_W_LOGICAL as f64 * 0.5;
        let item_cy = 26.0;

        // Draw directional aim dots while user is dragging to fling!
        if let Some((px, py)) = self.press_screen {
            let dx = (self.cursor_screen.0 - px) as f64 / self.dpi_scale;
            let dy = (self.cursor_screen.1 - py) as f64 / self.dpi_scale;
            let dist = dx.hypot(dy);
            if dist >= 10.0 {
                let ux = dx / dist;
                let uy = dy / dist;
                for step in 1..=3 {
                    let r = 14.0 + step as f64 * 6.5;
                    let dot_x = center_x + ux * r - 2.0;
                    let dot_y = item_cy + uy * r - 2.0;
                    canvas.fill_rect_logical(dot_x - 1.0, dot_y - 1.0, 5.0, 5.0, (0x3B, 0x23, 0x14));
                    canvas.fill_rect_logical(dot_x, dot_y, 3.0, 3.0, (0xFF, 0xE5, 0x7F));
                }
            }
        }

        // Draw the chosen 24x24 pixel snack/toy right at cursor center!
        draw_toy_art(&mut canvas, self.kind, center_x - 12.0, item_cy - 12.0, 2.0);

        // Compact cozy dark-espresso hint pill below the snack/toy
        let hint = if self.press_screen.is_some() {
            "RELEASE TO THROW"
        } else {
            "CLICK / DRAG • ESC"
        };
        // Avoid non-ASCII bullet in 5x7 font -> use "/" cleanly
        let hint_ascii = if self.press_screen.is_some() {
            "RELEASE TO THROW"
        } else {
            "CLICK/DRAG (ESC)"
        };
        let _ = hint;
        let (tw, th) = measure_text_logical(hint_ascii, 1.0);
        let pill_w = tw + 10.0;
        let pill_h = th + 6.0;
        let pill_x = (AIM_PREVIEW_W_LOGICAL as f64 - pill_w) * 0.5;
        let pill_y = 48.0;
        canvas.fill_rect_logical(pill_x, pill_y, pill_w, pill_h, (0x3B, 0x23, 0x14));
        canvas.stroke_rect_logical(
            pill_x + 1.0,
            pill_y + 1.0,
            pill_w - 2.0,
            pill_h - 2.0,
            1.0,
            (0xF4, 0xCC, 0x7C),
        );
        draw_text_logical(
            &mut canvas,
            hint_ascii,
            pill_x + 5.0,
            pill_y + 3.0,
            1.0,
            (0xFF, 0xF6, 0xE5),
        );

        let dst_x = self.cursor_screen.0 - self.preview_w / 2;
        let dst_y = self.cursor_screen.1 - (item_cy * self.dpi_scale).round() as i32;
        let pt_dst = POINT { x: dst_x, y: dst_y };
        let size = SIZE {
            cx: self.preview_w,
            cy: self.preview_h,
        };
        let pt_src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                self.preview_hwnd,
                null_mut(),
                &pt_dst,
                &size,
                self.hdc,
                &pt_src,
                0,
                &blend,
                ULW_ALPHA,
            );
            SetWindowPos(
                self.preview_hwnd,
                HWND_TOPMOST,
                dst_x,
                dst_y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}

impl Drop for AimSession {
    fn drop(&mut self) {
        unsafe {
            if !self.preview_hwnd.is_null() {
                DestroyWindow(self.preview_hwnd);
                self.preview_hwnd = null_mut();
            }
            if !self.capture_hwnd.is_null() {
                DestroyWindow(self.capture_hwnd);
                self.capture_hwnd = null_mut();
            }
            if !self.hdc.is_null() {
                if !self.old_obj.is_null() {
                    SelectObject(self.hdc, self.old_obj);
                }
                if !self.bitmap.is_null() {
                    DeleteObject(self.bitmap as HGDIOBJ);
                }
                DeleteDC(self.hdc);
            }
        }
    }
}

/// Lightweight click-through layered window for a tossed pixel-art snack or bouncy mini toy!
pub struct TossedToy {
    pub hwnd: HWND,
    pub kind: ToyKind,
    pub dpi_scale: f64,
    pub phys_size: i32,
    pub pos_x: f64,
    pub pos_y: f64,
    vel_x: f64,
    vel_y: f64,
    bounces: u8,
    pub grounded: bool,
    pub perch_hwnd: Option<isize>,
    pub perch_bounds: Option<(i32, i32)>,
    pub perch_last_origin: Option<(i32, i32)>,
    expires_at: Instant,
    hdc: HDC,
    bitmap: HBITMAP,
    old_obj: HGDIOBJ,
    bits: *mut u8,
}

impl TossedToy {
    /// Spawns a snack/toy at the exact desktop position & velocity chosen by the user!
    pub fn spawn_thrown(
        hinstance: HINSTANCE,
        kind: ToyKind,
        wa: WorkArea,
        start_cx: i32,
        start_cy: i32,
        vel_x: f64,
        vel_y: f64,
        dpi_scale: f64,
    ) -> Option<Self> {
        let class_wide = to_wide(TOY_CLASS);
        let title_wide = to_wide("Perepet Toy");
        let phys_size = (TOY_STAGE_LOGICAL as f64 * dpi_scale).round() as i32;

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT,
                class_wide.as_ptr(),
                title_wide.as_ptr(),
                WS_POPUP,
                0,
                0,
                phys_size,
                phys_size,
                null_mut(),
                null_mut(),
                hinstance,
                null(),
            )
        };
        if hwnd.is_null() {
            return None;
        }

        let min_x = wa.left as f64 + 12.0 * dpi_scale;
        let max_x = ((wa.right - phys_size) as f64 - 12.0 * dpi_scale).max(min_x);
        let floor_y = (wa.bottom - phys_size) as f64;
        let start_x = ((start_cx - phys_size / 2) as f64).clamp(min_x, max_x);
        let start_y = ((start_cy - phys_size / 2) as f64).clamp(wa.top as f64, floor_y);

        let (hdc, bitmap, old_obj, bits) = unsafe {
            let hdc = CreateCompatibleDC(null_mut());
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = phys_size;
            bmi.bmiHeader.biHeight = -phys_size;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;
            let mut bits: *mut c_void = null_mut();
            let bitmap = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            let old_obj = SelectObject(hdc, bitmap as HGDIOBJ);
            (hdc, bitmap, old_obj, bits as *mut u8)
        };

        let mut toy = Self {
            hwnd,
            kind,
            dpi_scale,
            phys_size,
            pos_x: start_x,
            pos_y: start_y,
            vel_x,
            vel_y,
            bounces: 0,
            grounded: false,
            perch_hwnd: None,
            perch_bounds: None,
            perch_last_origin: None,
            expires_at: Instant::now() + Duration::from_secs(TOY_LIFETIME_SECS),
            hdc,
            bitmap,
            old_obj,
            bits,
        };
        toy.render_once();
        unsafe {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                toy.pos_x.round() as i32,
                toy.pos_y.round() as i32,
                phys_size,
                phys_size,
                SWP_NOACTIVATE,
            );
        }
        Some(toy)
    }

    pub fn center_x_phys(&self) -> f64 {
        self.pos_x + self.phys_size as f64 * 0.5
    }

    pub fn is_expired(&self, now: Instant) -> bool {
        now >= self.expires_at
    }

    pub fn follow_perch_move(&mut self, surf_left: i32, surf_top: i32, surf_right: i32) {
        let Some((prev_left, prev_top)) = self.perch_last_origin else {
            return;
        };
        let dx = surf_left - prev_left;
        let dy = surf_top - prev_top;
        self.perch_bounds = Some((surf_left, surf_right));
        self.perch_last_origin = Some((surf_left, surf_top));
        if dx != 0 || dy != 0 {
            let inset = (8.0 * self.dpi_scale).round() as i32;
            let min_x = (surf_left + inset - self.phys_size / 2) as f64;
            let max_x = ((surf_right - inset - self.phys_size / 2) as f64).max(min_x);
            self.pos_x = (self.pos_x + dx as f64).clamp(min_x, max_x);
            self.pos_y = (surf_top - self.phys_size) as f64;
            unsafe {
                SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    self.pos_x.round() as i32,
                    self.pos_y.round() as i32,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }

    pub fn detach_perch_and_fall(&mut self) {
        self.perch_hwnd = None;
        self.perch_bounds = None;
        self.perch_last_origin = None;
        self.grounded = false;
        self.bounces = 1;
        self.vel_y = 90.0 * self.dpi_scale;
    }

    pub fn tick(&mut self, dt_sec: f64, wa: WorkArea, own_pid: u32) {
        if self.grounded {
            return;
        }
        let dt = dt_sec.clamp(0.0, 0.05);
        let floor_y = (wa.bottom - self.phys_size) as f64;
        let min_x = wa.left as f64 + 12.0 * self.dpi_scale;
        let max_x = ((wa.right - self.phys_size) as f64 - 12.0 * self.dpi_scale).max(min_x);

        let prev_bottom = self.pos_y.round() as i32 + self.phys_size;
        self.vel_y += TOY_GRAVITY_LOGICAL * self.dpi_scale * dt;
        self.pos_x += self.vel_x * dt;
        self.pos_y += self.vel_y * dt;

        // Bounce cleanly off screen walls & ceiling
        if self.pos_x < min_x {
            self.pos_x = min_x;
            self.vel_x = self.vel_x.abs() * 0.65;
        } else if self.pos_x > max_x {
            self.pos_x = max_x;
            self.vel_x = -self.vel_x.abs() * 0.65;
        }
        if self.pos_y < wa.top as f64 {
            self.pos_y = wa.top as f64;
            self.vel_y = self.vel_y.abs() * 0.4;
        }

        // Check landing / bounce on top edges of open application windows while falling!
        let mut hit_surface = false;
        if self.vel_y > 0.0 {
            let new_bottom = self.pos_y.round() as i32 + self.phys_size;
            let toy_cx = self.center_x_phys().round() as i32;
            let windows = surfaces::enumerate_app_windows(own_pid, wa, self.dpi_scale);
            if let Some(surf) = surfaces::find_landing_surface(
                &windows,
                wa,
                toy_cx,
                prev_bottom - 3,
                new_bottom + 3,
                self.dpi_scale,
            ) {
                self.pos_y = (surf.top - self.phys_size) as f64;
                hit_surface = true;
                if self.bounces < 2 && self.vel_y.abs() > 140.0 * self.dpi_scale {
                    self.vel_y = -self.vel_y * 0.48;
                    self.vel_x *= 0.62;
                    self.bounces += 1;
                } else {
                    let inset = (8.0 * self.dpi_scale).round() as i32;
                    let w_min_x = (surf.left + inset - self.phys_size / 2) as f64;
                    let w_max_x = ((surf.right - inset - self.phys_size / 2) as f64).max(w_min_x);
                    self.pos_x = self.pos_x.clamp(w_min_x, w_max_x);
                    self.vel_x = 0.0;
                    self.vel_y = 0.0;
                    self.grounded = true;
                    self.perch_hwnd = Some(surf.hwnd as isize);
                    self.perch_bounds = Some((surf.left, surf.right));
                    self.perch_last_origin = Some((surf.left, surf.top));
                }
            }
        }

        // Bouncy landing on taskbar floor if no open window caught it
        if !hit_surface && self.pos_y >= floor_y {
            self.pos_y = floor_y;
            if self.bounces < 2 && self.vel_y.abs() > 140.0 * self.dpi_scale {
                self.vel_y = -self.vel_y * 0.48;
                self.vel_x *= 0.65;
                self.bounces += 1;
            } else {
                self.vel_x = 0.0;
                self.vel_y = 0.0;
                self.grounded = true;
                self.perch_hwnd = None;
                self.perch_bounds = None;
                self.perch_last_origin = None;
            }
        }

        unsafe {
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                self.pos_x.round() as i32,
                self.pos_y.round() as i32,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    fn render_once(&mut self) {
        let len = (self.phys_size as usize) * (self.phys_size as usize) * 4;
        let pixels = unsafe { std::slice::from_raw_parts_mut(self.bits, len) };
        let mut canvas = PremulBgraCanvas {
            width: self.phys_size,
            height: self.phys_size,
            dpi_scale: self.dpi_scale,
            pixels,
        };
        canvas.clear();

        // Crisp 12x12 chunky pixel snack/toy resting 0 px flush on the bottom of the 44x44 stage!
        let unit = 2.0;
        let ox = (TOY_STAGE_LOGICAL as f64 - 12.0 * unit) * 0.5;
        let oy = TOY_STAGE_LOGICAL as f64 - 12.0 * unit;
        draw_toy_art(&mut canvas, self.kind, ox, oy, unit);

        let pt_dst = POINT {
            x: self.pos_x.round() as i32,
            y: self.pos_y.round() as i32,
        };
        let size = SIZE {
            cx: self.phys_size,
            cy: self.phys_size,
        };
        let pt_src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                self.hwnd,
                null_mut(),
                &pt_dst,
                &size,
                self.hdc,
                &pt_src,
                0,
                &blend,
                ULW_ALPHA,
            );
        }
    }
}

impl Drop for TossedToy {
    fn drop(&mut self) {
        unsafe {
            if !self.hwnd.is_null() {
                DestroyWindow(self.hwnd);
                self.hwnd = null_mut();
            }
            if !self.hdc.is_null() {
                if !self.old_obj.is_null() {
                    SelectObject(self.hdc, self.old_obj);
                }
                if !self.bitmap.is_null() {
                    DeleteObject(self.bitmap as HGDIOBJ);
                }
                DeleteDC(self.hdc);
            }
        }
    }
}

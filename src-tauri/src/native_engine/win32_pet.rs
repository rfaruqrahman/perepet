use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT,
    POINT, RECT, SIZE, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetMonitorInfoW,
    MonitorFromWindow, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, GetCursorPos,
    GetMessageW, GetWindowRect, KillTimer, LoadCursorW, PostMessageW, PostQuitMessage,
    RegisterClassExW, RegisterWindowMessageW, SetCursor, SetForegroundWindow, SetTimer,
    SetWindowPos, ShowWindow, SystemParametersInfoW, TranslateMessage, UpdateLayeredWindow,
    HCURSOR, HWND_TOPMOST, IDC_ARROW, IDC_HAND, MSG, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WA_INACTIVE, WM_ACTIVATE,
    WM_APP, WM_CAPTURECHANGED, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_KEYDOWN, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP, WM_SETCURSOR, WM_TIMER, WNDCLASSEXW,
    WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use super::assets::{
    AssetBank, CharacterId, Direction, PetSize, SPRITE_BOTTOM_MARGIN_PX, SPRITE_FRAME_SIZE,
    STAGE_HEIGHT, STAGE_WIDTH,
};
use super::autostart;
use super::behavior::{BehaviorState, PetBehavior, WorkArea};
use super::canvas::PremulBgraCanvas;
use super::menu::{MenuAction, MenuSide, MenuView, PetMenuState};
use super::prefs::AppPreferences;
use super::tray::{self, TrayCommand, TrayIcon, WM_TRAY_ICON};
use super::updater::{self, UpdateEvent, UpdateState};

const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_SHOW_PETS: u32 = WM_APP + 2;
const WM_UPDATE_EVENT: u32 = WM_APP + 3;

const WINDOW_CLASS: &str = "KoorStudioPerepetWindow";
const WINDOW_TITLE: &str = "Perepet";
const MUTEX_NAME: &str = "Local\\KoorStudio_Perepet_SingleInstance";

const TICK_TIMER_ID: usize = 1;
const DRAG_THRESHOLD_LOGICAL_PX: f64 = 4.0;
const DOUBLE_CLICK_WINDOW_MS: u64 = 280;

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[inline]
fn loword(v: usize) -> u16 {
    (v & 0xFFFF) as u16
}

#[inline]
fn get_x_lparam(lp: LPARAM) -> i32 {
    (lp as u32 & 0xFFFF) as i16 as i32
}

#[inline]
fn get_y_lparam(lp: LPARAM) -> i32 {
    ((lp as u32 >> 16) & 0xFFFF) as i16 as i32
}

/// Reusable 32-bit premultiplied BGRA DIBSection surface for `UpdateLayeredWindow`.
struct LayeredSurface {
    hdc: HDC,
    bitmap: HBITMAP,
    old_obj: HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
}

impl LayeredSurface {
    fn new(width: i32, height: i32) -> Self {
        let w = width.max(1);
        let h = height.max(1);
        unsafe {
            let hdc = CreateCompatibleDC(null_mut());
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = w;
            bmi.bmiHeader.biHeight = -h; // Top-down DIB
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;

            let mut bits: *mut c_void = null_mut();
            let bitmap = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            let old_obj = SelectObject(hdc, bitmap as HGDIOBJ);
            Self {
                hdc,
                bitmap,
                old_obj,
                bits: bits as *mut u8,
                width: w,
                height: h,
            }
        }
    }

    fn pixels_mut(&mut self) -> &mut [u8] {
        let len = (self.width as usize) * (self.height as usize) * 4;
        unsafe { std::slice::from_raw_parts_mut(self.bits, len) }
    }

    fn present(&self, hwnd: HWND, x: i32, y: i32) {
        let pt_dst = POINT { x, y };
        let size = SIZE {
            cx: self.width,
            cy: self.height,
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
                hwnd,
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

impl Drop for LayeredSurface {
    fn drop(&mut self) {
        unsafe {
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

struct PendingPress {
    start_screen: (i32, i32),
    grab_offset: (i32, i32),
}

struct PetInstance {
    slot: u8,
    hwnd: HWND,
    dpi_scale: f64,
    surface: LayeredSurface,
    behavior: PetBehavior,
    menu: PetMenuState,
    pending_press: Option<PendingPress>,
    is_dragging: bool,
    last_click_at: Option<Instant>,
    pending_single_click: Option<Instant>,
    tracking_mouse: bool,
}

impl PetInstance {
    fn phys_w(&self) -> i32 {
        self.surface.width
    }

    fn phys_h(&self) -> i32 {
        self.surface.height
    }

    fn rebuild_surface_for_dpi(&mut self, dpi_scale: f64) {
        let s = dpi_scale.clamp(0.75, 4.0);
        let pw = (STAGE_WIDTH as f64 * s).round() as i32;
        let ph = (STAGE_HEIGHT as f64 * s).round() as i32;
        self.dpi_scale = s;
        if self.surface.width != pw || self.surface.height != ph {
            self.surface = LayeredSurface::new(pw, ph);
        }
    }

    fn render_and_present(
        &mut self,
        assets: &mut AssetBank,
        pet_count: u8,
        pet_size: PetSize,
        autostart_enabled: bool,
        update_state: &UpdateState,
    ) {
        let total_scale = pet_size.scale() * self.dpi_scale;
        let pw = self.surface.width;
        let ph = self.surface.height;

        // Exact 0 px taskbar baseline contact: row 61 of 64x64 lands on row ph - 1!
        let anchor_x = pw / 2;
        let anchor_y = ph + (SPRITE_BOTTOM_MARGIN_PX * total_scale).round() as i32;
        let dst_w = (SPRITE_FRAME_SIZE as f64 * total_scale).round() as i32;
        let dst_h = (SPRITE_FRAME_SIZE as f64 * total_scale).round() as i32;
        let dst_x = anchor_x - dst_w / 2;
        let dst_y = anchor_y - dst_h;
        let flip_x = self.behavior.direction == Direction::Left;

        // Ensure sprite is decoded before borrowing surface pixels
        let character = self.behavior.character;
        let anim = self.behavior.anim;
        let frame_idx = self.behavior.frame_index;
        let overlay_idx = self.behavior.overlay_frame;
        let _ = assets.sprites(character);

        let dpi_scale = self.dpi_scale;
        let mut canvas = PremulBgraCanvas {
            width: pw,
            height: ph,
            dpi_scale,
            pixels: self.surface.pixels_mut(),
        };
        canvas.clear();

        // 1. Draw pet sprite frame (and optional un-mirrored Sleep Zzz overlay)
        {
            let sprites = assets.sprites(character);
            let clip = sprites.clip(anim);
            let frame = &clip.frames[frame_idx.min(clip.frames.len() - 1)];
            canvas.blit_nearest_phys(frame, dst_x, dst_y, dst_w, dst_h, flip_x);

            if let Some(ref ov_frames) = clip.overlay_frames {
                let ov = &ov_frames[overlay_idx.min(ov_frames.len() - 1)];
                let ov_shift = if flip_x {
                    (-38.0 * total_scale).round() as i32
                } else {
                    0
                };
                canvas.blit_nearest_phys(ov, dst_x + ov_shift, dst_y, dst_w, dst_h, false);
            }
        }

        // 2. Draw right-click popup menu on top if open
        if self.menu.open {
            self.menu.render(
                &mut canvas,
                assets,
                character,
                pet_count,
                pet_size,
                autostart_enabled,
                update_state,
            );
        }

        let px = self.behavior.pos_x.round() as i32;
        let py = self.behavior.pos_y.round() as i32;
        self.surface.present(self.hwnd, px, py);
    }

    fn move_window_only(&self, bring_top: bool) {
        let px = self.behavior.pos_x.round() as i32;
        let py = self.behavior.pos_y.round() as i32;
        let mut flags = SWP_NOSIZE | SWP_NOACTIVATE;
        let insert_after = if bring_top {
            HWND_TOPMOST
        } else {
            flags |= SWP_NOZORDER;
            null_mut()
        };
        unsafe {
            SetWindowPos(self.hwnd, insert_after, px, py, 0, 0, flags);
        }
    }
}

struct AppState {
    hinstance: HINSTANCE,
    class_wide: Vec<u16>,
    title_wide: Vec<u16>,
    cursor_arrow: HCURSOR,
    cursor_hand: HCURSOR,
    assets: AssetBank,
    prefs: AppPreferences,
    pets: Vec<PetInstance>,
    tray: Option<TrayIcon>,
    mutex_handle: HANDLE,
    pets_visible: bool,
    autostart_enabled: bool,
    update_state: UpdateState,
    update_status_clear_at: Option<Instant>,
    update_tx: Sender<UpdateEvent>,
    update_rx: Receiver<UpdateEvent>,
    taskbar_created_msg: u32,
    last_tick: Instant,
    timer_interval_ms: u32,
}

impl AppState {
    fn new(hinstance: HINSTANCE, taskbar_created_msg: u32, mutex_handle: HANDLE) -> Self {
        let cursor_arrow = unsafe { LoadCursorW(null_mut(), IDC_ARROW) };
        let cursor_hand = unsafe { LoadCursorW(null_mut(), IDC_HAND) };
        let (update_tx, update_rx) = mpsc::channel();
        Self {
            hinstance,
            class_wide: to_wide(WINDOW_CLASS),
            title_wide: to_wide(WINDOW_TITLE),
            cursor_arrow,
            cursor_hand,
            assets: AssetBank::new(),
            prefs: AppPreferences::load(),
            pets: Vec::with_capacity(3),
            tray: None,
            mutex_handle,
            pets_visible: true,
            autostart_enabled: autostart::is_enabled(),
            update_state: UpdateState::Idle,
            update_status_clear_at: None,
            update_tx,
            update_rx,
            taskbar_created_msg,
            last_tick: Instant::now(),
            timer_interval_ms: 50,
        }
    }

    fn pet_index_by_hwnd(&self, hwnd: HWND) -> Option<usize> {
        self.pets.iter().position(|p| p.hwnd == hwnd)
    }

    fn primary_hwnd(&self) -> Option<HWND> {
        self.pets.iter().find(|p| p.slot == 1).map(|p| p.hwnd)
    }

    fn render_pet(&mut self, idx: usize) {
        let count = self.prefs.pet_count;
        let size = self.prefs.pet_size;
        let auto = self.autostart_enabled;
        let upd = self.update_state.clone();
        self.pets[idx].render_and_present(&mut self.assets, count, size, auto, &upd);
    }

    fn trigger_update_check(&mut self, silent: bool) {
        if matches!(
            self.update_state,
            UpdateState::Checking | UpdateState::Downloading
        ) {
            return;
        }
        let Some(primary) = self.primary_hwnd() else {
            return;
        };
        let primary_raw = primary as usize;
        if !silent {
            self.update_state = UpdateState::Checking;
            self.update_status_clear_at = None;
            self.redraw_open_menus();
        }
        let tx = self.update_tx.clone();
        thread::spawn(move || {
            let res = updater::check_for_update();
            let _ = tx.send(UpdateEvent::CheckFinished(res));
            unsafe {
                PostMessageW(primary_raw as HWND, WM_UPDATE_EVENT, 0, 0);
            }
        });
    }

    fn trigger_update_download(&mut self) {
        let UpdateState::Available {
            download_url,
            sha256,
            ..
        } = self.update_state.clone()
        else {
            return;
        };
        let Some(primary) = self.primary_hwnd() else {
            return;
        };
        let primary_raw = primary as usize;
        self.update_state = UpdateState::Downloading;
        self.update_status_clear_at = None;
        self.redraw_open_menus();
        if let Some(ref mut tray) = self.tray {
            tray.set_tooltip("Perepet - Downloading update...");
        }

        let tx = self.update_tx.clone();
        thread::spawn(move || {
            let res = updater::download_and_verify_update(&download_url, &sha256);
            let _ = tx.send(UpdateEvent::DownloadReady(res));
            unsafe {
                PostMessageW(primary_raw as HWND, WM_UPDATE_EVENT, 0, 0);
            }
        });
    }

    fn handle_check_or_apply_update(&mut self) {
        match self.update_state {
            UpdateState::Available { .. } => self.trigger_update_download(),
            UpdateState::Checking | UpdateState::Downloading => {}
            _ => self.trigger_update_check(false),
        }
    }

    fn release_mutex(&mut self) {
        if !self.mutex_handle.is_null() {
            unsafe {
                CloseHandle(self.mutex_handle);
            }
            self.mutex_handle = null_mut();
        }
    }

    fn take_excess_hwnds(&mut self, desired: u8) -> (u8, Vec<u8>, Vec<HWND>) {
        let count = desired.clamp(1, 3);
        self.prefs.pet_count = count;
        self.prefs.save();

        let to_spawn: Vec<u8> = (2..=count)
            .filter(|&slot| !self.pets.iter().any(|p| p.slot == slot))
            .collect();

        let to_destroy: Vec<HWND> = self
            .pets
            .iter()
            .filter(|p| p.slot > count)
            .map(|p| p.hwnd)
            .collect();
        self.pets.retain(|p| p.slot <= count);

        self.prune_unused_assets();
        self.redraw_open_menus();
        self.update_timer_cadence();
        (count, to_spawn, to_destroy)
    }

    fn apply_pet_size(&mut self, size: PetSize) {
        if self.prefs.pet_size == size {
            return;
        }
        self.prefs.pet_size = size;
        self.prefs.save();

        let count = self.prefs.pet_count;
        let auto = self.autostart_enabled;
        let upd = self.update_state.clone();
        for pet in &mut self.pets {
            pet.render_and_present(&mut self.assets, count, size, auto, &upd);
        }
    }

    fn toggle_autostart(&mut self) {
        self.autostart_enabled = autostart::toggle();
        self.redraw_open_menus();
    }

    fn redraw_open_menus(&mut self) {
        let count = self.prefs.pet_count;
        let size = self.prefs.pet_size;
        let auto = self.autostart_enabled;
        let upd = self.update_state.clone();
        for pet in &mut self.pets {
            if pet.menu.open {
                pet.render_and_present(&mut self.assets, count, size, auto, &upd);
            }
        }
    }

    fn prune_unused_assets(&mut self) {
        let active: Vec<CharacterId> = self.pets.iter().map(|p| p.behavior.character).collect();
        self.assets.retain_only(&active);
    }

    fn update_timer_cadence(&mut self) {
        let Some(primary) = self.primary_hwnd() else {
            return;
        };
        if !self.pets_visible {
            if self.timer_interval_ms != 0 {
                self.timer_interval_ms = 0;
                unsafe {
                    KillTimer(primary, TICK_TIMER_ID);
                }
            }
            return;
        }

        let target_ms = if self.pets.iter().any(|p| {
            matches!(
                p.behavior.state,
                BehaviorState::Falling | BehaviorState::Dragging
            ) || p.pending_single_click.is_some()
        }) {
            16
        } else if self
            .pets
            .iter()
            .any(|p| p.behavior.is_high_frequency() || p.menu.open)
        {
            33
        } else {
            50
        };

        if target_ms != self.timer_interval_ms {
            self.timer_interval_ms = target_ms;
            unsafe {
                SetTimer(primary, TICK_TIMER_ID, target_ms, None);
            }
        }
    }

    fn tick_all(&mut self) {
        if !self.pets_visible {
            return;
        }
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f64();
        self.last_tick = now;

        // Clear transient "UP TO DATE!" / "UPDATE ERR" labels after a few seconds
        if let Some(clear_at) = self.update_status_clear_at {
            if now >= clear_at {
                self.update_status_clear_at = None;
                if matches!(self.update_state, UpdateState::UpToDate | UpdateState::Failed(_)) {
                    self.update_state = UpdateState::Idle;
                    self.redraw_open_menus();
                }
            }
        }

        let count = self.prefs.pet_count;
        let size = self.prefs.pet_size;
        let auto = self.autostart_enabled;
        let upd = self.update_state.clone();

        for pet in &mut self.pets {
            let mut redraw = false;

            // Fire deferred single-click happy reaction once double-click window passes
            if let Some(fire_at) = pet.pending_single_click {
                if now >= fire_at {
                    pet.pending_single_click = None;
                    if pet.behavior.handle_pet_click() {
                        redraw = true;
                    }
                }
            }

            let wa = query_work_area_for_hwnd(pet.hwnd);
            let pw = pet.phys_w();
            let ph = pet.phys_h();
            let dpi = pet.dpi_scale;
            let (anim_redraw, moved) =
                pet.behavior
                    .tick(now, dt, &mut self.assets, wa, pw, ph, dpi);

            if redraw || anim_redraw {
                pet.render_and_present(&mut self.assets, count, size, auto, &upd);
            } else if moved {
                pet.move_window_only(false);
            }
        }

        self.update_timer_cadence();
    }
}

thread_local! {
    static APP: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

fn with_app<R>(f: impl FnOnce(&mut AppState) -> R) -> Option<R> {
    APP.with(|cell| {
        let Ok(mut borrow) = cell.try_borrow_mut() else {
            return None;
        };
        borrow.as_mut().map(f)
    })
}

/// Shows or hides all pet windows cleanly outside any `APP` RefCell borrow.
fn set_pets_visible_safe(visible: bool) {
    let hwnds: Vec<(HWND, i32, i32, i32, i32)> = with_app(|app| {
        if app.pets_visible == visible {
            return Vec::new();
        }
        app.pets_visible = visible;
        app.last_tick = Instant::now();

        let count = app.prefs.pet_count;
        let size = app.prefs.pet_size;
        let auto = app.autostart_enabled;
        let upd = app.update_state.clone();
        let mut out = Vec::with_capacity(app.pets.len());

        for pet in &mut app.pets {
            if !visible && pet.menu.close() {
                pet.behavior.set_menu_open(false);
                pet.render_and_present(&mut app.assets, count, size, auto, &upd);
            } else if visible {
                pet.render_and_present(&mut app.assets, count, size, auto, &upd);
            }
            out.push((
                pet.hwnd,
                pet.behavior.pos_x.round() as i32,
                pet.behavior.pos_y.round() as i32,
                pet.phys_w(),
                pet.phys_h(),
            ));
        }
        app.update_timer_cadence();
        out
    })
    .unwrap_or_default();

    for (hwnd, x, y, pw, ph) in hwnds {
        unsafe {
            if visible {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                SetWindowPos(hwnd, HWND_TOPMOST, x, y, pw, ph, SWP_NOACTIVATE);
            } else {
                ShowWindow(hwnd, SW_HIDE);
            }
        }
    }
}

/// Re-centers all active pets flush 0 px on top of the primary taskbar.
fn reset_positions_safe() {
    set_pets_visible_safe(true);
    let moves: Vec<(HWND, i32, i32, i32, i32)> = with_app(|app| {
        let wa = query_primary_work_area();
        let count = app.prefs.pet_count;
        let size = app.prefs.pet_size;
        let auto = app.autostart_enabled;
        let upd = app.update_state.clone();
        let mut out = Vec::with_capacity(app.pets.len());

        for pet in &mut app.pets {
            let pw = pet.phys_w();
            let ph = pet.phys_h();
            let centered_x = wa.left + (wa.width() - pw) / 2;
            let max_x = (wa.right - pw).max(wa.left);
            let floor_y = (wa.bottom - ph).max(wa.top);
            let offset_logical: f64 = match pet.slot {
                2 => -175.0,
                3 => 175.0,
                _ => 0.0,
            };
            let target_x =
                (centered_x + (offset_logical * pet.dpi_scale).round() as i32).clamp(wa.left, max_x);
            pet.behavior.set_position(target_x, floor_y);
            pet.behavior
                .handle_drag_end(wa, pw, ph, pet.dpi_scale);
            pet.render_and_present(&mut app.assets, count, size, auto, &upd);
            out.push((pet.hwnd, target_x, floor_y, pw, ph));
        }
        app.update_timer_cadence();
        out
    })
    .unwrap_or_default();

    for (hwnd, x, y, pw, ph) in moves {
        unsafe {
            SetWindowPos(hwnd, HWND_TOPMOST, x, y, pw, ph, SWP_NOACTIVATE);
        }
    }
}

/// Executes Win32 window creation / destruction strictly outside any `APP` RefCell borrow
/// so synchronous OS callbacks (`WM_CREATE`, `WM_DESTROY`, `WM_ACTIVATE`) never re-enter.
fn apply_pet_count_safe(desired: u8) {
    let Some((_, to_spawn, to_destroy)) = with_app(|app| app.take_excess_hwnds(desired)) else {
        return;
    };

    for hwnd in to_destroy {
        unsafe {
            DestroyWindow(hwnd);
        }
    }

    for slot in to_spawn {
        spawn_slot_safe(slot, true);
    }

    with_app(|app| {
        app.prune_unused_assets();
        app.redraw_open_menus();
        app.update_timer_cadence();
    });
}

fn spawn_slot_safe(slot: u8, drop_in: bool) {
    let prep = with_app(|app| {
        if app.pets.iter().any(|p| p.slot == slot) {
            return None;
        }
        Some((
            app.hinstance,
            app.class_wide.clone(),
            app.title_wide.clone(),
            app.pets_visible,
        ))
    })
    .flatten();

    let Some((hinstance, class_wide, title_wide, pets_visible)) = prep else {
        return;
    };

    let ex_style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            class_wide.as_ptr(),
            title_wide.as_ptr(),
            WS_POPUP,
            0,
            0,
            STAGE_WIDTH,
            STAGE_HEIGHT,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        )
    };
    if hwnd.is_null() {
        return;
    }

    let placement = with_app(|app| {
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        let dpi_scale = if dpi > 0 { dpi as f64 / 96.0 } else { 1.0 };
        let pw = (STAGE_WIDTH as f64 * dpi_scale).round() as i32;
        let ph = (STAGE_HEIGHT as f64 * dpi_scale).round() as i32;
        let surface = LayeredSurface::new(pw, ph);

        let wa = query_work_area_for_hwnd(hwnd);
        let centered_x = wa.left + (wa.width() - pw) / 2;
        let max_x = (wa.right - pw).max(wa.left);
        let floor_y = (wa.bottom - ph).max(wa.top);

        let offset_logical: f64 = match slot {
            2 => -175.0,
            3 => 175.0,
            _ => 0.0,
        };
        let target_x =
            (centered_x + (offset_logical * dpi_scale).round() as i32).clamp(wa.left, max_x);
        let target_y = if drop_in && slot > 1 {
            (floor_y - (115.0 * dpi_scale).round() as i32).clamp(wa.top, floor_y)
        } else {
            floor_y
        };

        let character = app.prefs.character_for_slot(slot);
        let direction = if slot == 2 {
            Direction::Left
        } else {
            Direction::Right
        };
        let mut behavior = PetBehavior::new(character, direction, target_x, target_y);
        if drop_in && slot > 1 {
            behavior.start_drop_if_airborne(wa, ph, dpi_scale);
        }

        let mut pet = PetInstance {
            slot,
            hwnd,
            dpi_scale,
            surface,
            behavior,
            menu: PetMenuState::default(),
            pending_press: None,
            is_dragging: false,
            last_click_at: None,
            pending_single_click: None,
            tracking_mouse: false,
        };

        let count = app.prefs.pet_count;
        let size = app.prefs.pet_size;
        let auto = app.autostart_enabled;
        let upd = app.update_state.clone();
        pet.render_and_present(&mut app.assets, count, size, auto, &upd);
        app.pets.push(pet);
        app.prune_unused_assets();
        app.update_timer_cadence();
        (target_x, target_y, pw, ph)
    });

    if let Some((target_x, target_y, pw, ph)) = placement {
        unsafe {
            if pets_visible {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                target_x,
                target_y,
                pw,
                ph,
                SWP_NOACTIVATE,
            );
        }
    }
}

fn query_primary_work_area() -> WorkArea {
    unsafe {
        let mut rc: RECT = std::mem::zeroed();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut rc as *mut _ as *mut c_void, 0) != 0 {
            return WorkArea {
                left: rc.left,
                top: rc.top,
                right: rc.right,
                bottom: rc.bottom,
            };
        }
    }
    WorkArea {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    }
}

fn query_work_area_for_hwnd(hwnd: HWND) -> WorkArea {
    unsafe {
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if !hmon.is_null() && GetMonitorInfoW(hmon, &mut mi) != 0 {
            return WorkArea {
                left: mi.rcWork.left,
                top: mi.rcWork.top,
                right: mi.rcWork.right,
                bottom: mi.rcWork.bottom,
            };
        }
    }
    query_primary_work_area()
}

fn get_cursor_screen() -> (i32, i32) {
    let mut pt = POINT { x: 0, y: 0 };
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    (pt.x, pt.y)
}

fn get_window_origin(hwnd: HWND) -> (i32, i32) {
    let mut rc: RECT = unsafe { std::mem::zeroed() };
    unsafe {
        let _ = GetWindowRect(hwnd, &mut rc);
    }
    (rc.left, rc.top)
}

fn handle_menu_action(app: &mut AppState, idx: usize, action: MenuAction) -> Option<u8> {
    match action {
        MenuAction::SelectCharacter(ch_id) => {
            let slot = app.pets[idx].slot;
            app.prefs.set_character_for_slot(slot, ch_id);
            app.prefs.save();

            app.pets[idx].menu.close();
            app.pets[idx].behavior.switch_character(ch_id);
            app.render_pet(idx);
            app.prune_unused_assets();
            app.update_timer_cadence();
            None
        }
        MenuAction::OpenSettings => {
            app.autostart_enabled = autostart::is_enabled();
            app.pets[idx].menu.view = MenuView::Settings;
            app.pets[idx].menu.hovered = None;
            app.render_pet(idx);
            None
        }
        MenuAction::BackToPets => {
            app.pets[idx].menu.view = MenuView::Pets;
            app.pets[idx].menu.hovered = None;
            app.render_pet(idx);
            None
        }
        MenuAction::SetPetCount(next_count) => Some(next_count),
        MenuAction::SetPetSize(next_size) => {
            app.apply_pet_size(next_size);
            None
        }
        MenuAction::ToggleAutostart => {
            app.toggle_autostart();
            None
        }
        MenuAction::CheckOrApplyUpdate => {
            app.handle_check_or_apply_update();
            None
        }
    }
}

fn process_update_events(owner_hwnd: HWND) {
    let mut staged_ready: Option<std::path::PathBuf> = None;

    with_app(|app| {
        while let Ok(evt) = app.update_rx.try_recv() {
            match evt {
                UpdateEvent::CheckFinished(Ok(Some(manifest))) => {
                    let tip = format!("Perepet - Update v{} ready!", manifest.version);
                    if let Some(ref mut tray) = app.tray {
                        tray.set_tooltip(&tip);
                    }
                    app.update_state = UpdateState::Available {
                        version: manifest.version,
                        download_url: manifest.download_url,
                        sha256: manifest.sha256,
                        notes: manifest.notes,
                    };
                    app.update_status_clear_at = None;
                    app.redraw_open_menus();
                }
                UpdateEvent::CheckFinished(Ok(None)) => {
                    if matches!(app.update_state, UpdateState::Checking) {
                        app.update_state = UpdateState::UpToDate;
                        app.update_status_clear_at = Some(Instant::now() + Duration::from_secs(4));
                        app.redraw_open_menus();
                    }
                }
                UpdateEvent::CheckFinished(Err(err)) => {
                    if matches!(app.update_state, UpdateState::Checking) {
                        app.update_state = UpdateState::Failed(err);
                        app.update_status_clear_at = Some(Instant::now() + Duration::from_secs(5));
                        app.redraw_open_menus();
                    }
                }
                UpdateEvent::DownloadReady(Ok(staged)) => {
                    staged_ready = Some(staged);
                }
                UpdateEvent::DownloadReady(Err(err)) => {
                    if let Some(ref mut tray) = app.tray {
                        tray.set_tooltip("Perepet");
                    }
                    app.update_state = UpdateState::Failed(err);
                    app.update_status_clear_at = Some(Instant::now() + Duration::from_secs(6));
                    app.redraw_open_menus();
                }
            }
        }
    });

    if let Some(staged_path) = staged_ready {
        // Release single-instance mutex & remove tray icon BEFORE relaunching new binary!
        with_app(|app| {
            if let Some(mut tray) = app.tray.take() {
                tray.remove();
            }
            app.release_mutex();
        });

        match updater::apply_staged_and_relaunch(&staged_path) {
            Ok(()) => unsafe {
                PostMessageW(owner_hwnd, WM_CLOSE, 0, 0);
            },
            Err(err) => {
                with_app(|app| {
                    if let Some(primary) = app.primary_hwnd() {
                        app.tray = Some(TrayIcon::new(primary, app.hinstance));
                    }
                    app.update_state = UpdateState::Failed(err);
                    app.update_status_clear_at = Some(Instant::now() + Duration::from_secs(6));
                    app.redraw_open_menus();
                });
            }
        }
    }
}

fn handle_tray_command(owner_hwnd: HWND, cmd: TrayCommand) {
    match cmd {
        TrayCommand::ToggleVisible => {
            let currently_visible = with_app(|app| app.pets_visible).unwrap_or(true);
            set_pets_visible_safe(!currently_visible);
        }
        TrayCommand::ResetPositions => {
            reset_positions_safe();
        }
        TrayCommand::SetPetCount(count) => {
            set_pets_visible_safe(true);
            apply_pet_count_safe(count);
        }
        TrayCommand::SetPetSize(size) => {
            with_app(|app| app.apply_pet_size(size));
        }
        TrayCommand::ToggleAutostart => {
            with_app(|app| app.toggle_autostart());
        }
        TrayCommand::CheckOrApplyUpdate => {
            with_app(|app| app.handle_check_or_apply_update());
        }
        TrayCommand::Quit => unsafe {
            PostMessageW(owner_hwnd, WM_CLOSE, 0, 0);
        },
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // Re-add System Tray icon cleanly if Windows Explorer restarts
    let taskbar_msg = with_app(|app| app.taskbar_created_msg).unwrap_or(0);
    if taskbar_msg != 0 && msg == taskbar_msg {
        with_app(|app| {
            if let Some(ref mut tray) = app.tray {
                tray.add();
            }
        });
        return 0;
    }

    match msg {
        WM_SHOW_PETS => {
            set_pets_visible_safe(true);
            0
        }
        WM_UPDATE_EVENT => {
            process_update_events(hwnd);
            0
        }
        WM_TRAY_ICON => {
            let mouse_msg = (lparam as u32) & 0xFFFF;
            match mouse_msg {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                    let currently_visible = with_app(|app| app.pets_visible).unwrap_or(true);
                    set_pets_visible_safe(!currently_visible);
                }
                WM_RBUTTONUP => {
                    let snap = with_app(|app| {
                        app.autostart_enabled = autostart::is_enabled();
                        (
                            app.pets_visible,
                            app.prefs.pet_count,
                            app.prefs.pet_size,
                            app.autostart_enabled,
                            app.update_state.clone(),
                        )
                    });
                    if let Some((vis, count, size, auto, upd)) = snap {
                        if let Some(cmd) =
                            tray::show_context_menu(hwnd, vis, count, size, auto, &upd)
                        {
                            handle_tray_command(hwnd, cmd);
                        }
                    }
                }
                _ => {}
            }
            0
        }
        WM_TIMER => {
            if wparam == TICK_TIMER_ID {
                with_app(|app| app.tick_all());
            }
            0
        }
        WM_SETCURSOR => {
            let handled = with_app(|app| {
                let Some(idx) = app.pet_index_by_hwnd(hwnd) else {
                    return false;
                };
                let pet = &app.pets[idx];
                let cursor = if pet.menu.open && pet.menu.hovered.is_some() {
                    app.cursor_hand
                } else {
                    app.cursor_arrow
                };
                SetCursor(cursor);
                true
            });
            if handled == Some(true) {
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONDOWN => {
            let lx_phys = get_x_lparam(lparam);
            let ly_phys = get_y_lparam(lparam);
            let deferred_count = with_app(|app| {
                let Some(idx) = app.pet_index_by_hwnd(hwnd) else {
                    return None;
                };
                let size = app.prefs.pet_size;
                let dpi = app.pets[idx].dpi_scale;
                let lx = lx_phys as f64 / dpi;
                let ly = ly_phys as f64 / dpi;

                if app.pets[idx].menu.open {
                    let (in_panel, action) = app.pets[idx].menu.hit_test(size, lx, ly);
                    if let Some(act) = action {
                        return handle_menu_action(app, idx, act);
                    }
                    if in_panel {
                        return None;
                    }
                    // Clicked pet while menu was open -> close menu cleanly
                    app.pets[idx].menu.close();
                    app.pets[idx].behavior.set_menu_open(false);
                    app.render_pet(idx);
                    app.update_timer_cadence();
                    return None;
                }

                let cursor = get_cursor_screen();
                let origin = get_window_origin(hwnd);
                app.pets[idx].pending_press = Some(PendingPress {
                    start_screen: cursor,
                    grab_offset: (cursor.0 - origin.0, cursor.1 - origin.1),
                });
                SetCapture(hwnd);
                None
            })
            .flatten();

            if let Some(next_count) = deferred_count {
                apply_pet_count_safe(next_count);
            }
            0
        }
        WM_MOUSEMOVE => {
            let lx_phys = get_x_lparam(lparam);
            let ly_phys = get_y_lparam(lparam);
            with_app(|app| {
                let Some(idx) = app.pet_index_by_hwnd(hwnd) else {
                    return;
                };
                let size = app.prefs.pet_size;

                if app.pets[idx].is_dragging {
                    let cursor = get_cursor_screen();
                    if let Some(ref press) = app.pets[idx].pending_press {
                        let tx = cursor.0 - press.grab_offset.0;
                        let ty = cursor.1 - press.grab_offset.1;
                        app.pets[idx].behavior.set_position(tx, ty);
                        app.pets[idx].move_window_only(true);
                    }
                    return;
                }

                if let Some(ref press) = app.pets[idx].pending_press {
                    let cursor = get_cursor_screen();
                    let dx = (cursor.0 - press.start_screen.0) as f64;
                    let dy = (cursor.1 - press.start_screen.1) as f64;
                    let threshold = DRAG_THRESHOLD_LOGICAL_PX * app.pets[idx].dpi_scale;
                    if dx.hypot(dy) >= threshold {
                        let tx = cursor.0 - press.grab_offset.0;
                        let ty = cursor.1 - press.grab_offset.1;
                        app.pets[idx].is_dragging = true;
                        app.pets[idx].pending_single_click = None;
                        app.pets[idx].menu.close();
                        app.pets[idx].behavior.set_menu_open(false);
                        app.pets[idx].behavior.set_position(tx, ty);
                        app.pets[idx].behavior.handle_drag_start();
                        app.render_pet(idx);
                        app.pets[idx].move_window_only(true);
                        app.update_timer_cadence();
                    }
                    return;
                }

                // Hover tracking for open popup menu buttons
                if app.pets[idx].menu.open {
                    if !app.pets[idx].tracking_mouse {
                        app.pets[idx].tracking_mouse = true;
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        TrackMouseEvent(&mut tme);
                    }
                    let dpi = app.pets[idx].dpi_scale;
                    let (_, hovered) = app.pets[idx].menu.hit_test(
                        size,
                        lx_phys as f64 / dpi,
                        ly_phys as f64 / dpi,
                    );
                    if app.pets[idx].menu.hovered != hovered {
                        app.pets[idx].menu.hovered = hovered;
                        app.render_pet(idx);
                    }
                }
            });
            0
        }
        WM_MOUSELEAVE => {
            with_app(|app| {
                let Some(idx) = app.pet_index_by_hwnd(hwnd) else {
                    return;
                };
                app.pets[idx].tracking_mouse = false;
                if app.pets[idx].menu.open && app.pets[idx].menu.hovered.is_some() {
                    app.pets[idx].menu.hovered = None;
                    app.render_pet(idx);
                }
            });
            0
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            with_app(|app| {
                let Some(idx) = app.pet_index_by_hwnd(hwnd) else {
                    return;
                };

                let was_dragging = app.pets[idx].is_dragging;
                let was_pending = app.pets[idx].pending_press.take().is_some();
                app.pets[idx].is_dragging = false;

                if was_dragging {
                    let wa = query_work_area_for_hwnd(hwnd);
                    let pw = app.pets[idx].phys_w();
                    let ph = app.pets[idx].phys_h();
                    let dpi = app.pets[idx].dpi_scale;
                    app.pets[idx].behavior.handle_drag_end(wa, pw, ph, dpi);
                    app.render_pet(idx);
                    app.update_timer_cadence();
                    return;
                }

                if was_pending {
                    let now = Instant::now();
                    let is_double = app.pets[idx]
                        .last_click_at
                        .map_or(false, |prev| {
                            now.duration_since(prev) <= Duration::from_millis(DOUBLE_CLICK_WINDOW_MS)
                        });
                    if is_double {
                        app.pets[idx].last_click_at = None;
                        app.pets[idx].pending_single_click = None;
                        if app.pets[idx].behavior.handle_pet_double_click() {
                            app.render_pet(idx);
                        }
                    } else {
                        app.pets[idx].last_click_at = Some(now);
                        app.pets[idx].pending_single_click =
                            Some(now + Duration::from_millis(DOUBLE_CLICK_WINDOW_MS));
                    }
                    app.update_timer_cadence();
                }
            });
            0
        }
        WM_CAPTURECHANGED => {
            // Gracefully finish drag if Windows steals mouse capture mid-air
            with_app(|app| {
                let Some(idx) = app.pet_index_by_hwnd(hwnd) else {
                    return;
                };
                if app.pets[idx].is_dragging {
                    app.pets[idx].is_dragging = false;
                    app.pets[idx].pending_press = None;
                    let wa = query_work_area_for_hwnd(hwnd);
                    let pw = app.pets[idx].phys_w();
                    let ph = app.pets[idx].phys_h();
                    let dpi = app.pets[idx].dpi_scale;
                    app.pets[idx].behavior.handle_drag_end(wa, pw, ph, dpi);
                    app.render_pet(idx);
                    app.update_timer_cadence();
                }
            });
            0
        }
        WM_RBUTTONUP => {
            let should_focus = with_app(|app| {
                let Some(idx) = app.pet_index_by_hwnd(hwnd) else {
                    return false;
                };
                if matches!(
                    app.pets[idx].behavior.state,
                    BehaviorState::Dragging | BehaviorState::Falling
                ) {
                    return false;
                }

                if app.pets[idx].menu.open {
                    app.pets[idx].menu.close();
                    app.pets[idx].behavior.set_menu_open(false);
                    app.render_pet(idx);
                    app.update_timer_cadence();
                    return false;
                }

                // Close any menu open on a sibling pet first
                let sibling_indices: Vec<usize> = app
                    .pets
                    .iter()
                    .enumerate()
                    .filter(|&(i, p)| i != idx && p.menu.open)
                    .map(|(i, _)| i)
                    .collect();
                for si in sibling_indices {
                    app.pets[si].menu.close();
                    app.pets[si].behavior.set_menu_open(false);
                    app.render_pet(si);
                }

                let wa = query_work_area_for_hwnd(hwnd);
                let center_x =
                    app.pets[idx].behavior.pos_x + app.pets[idx].phys_w() as f64 * 0.5;
                let right_threshold = wa.left as f64 + wa.width() as f64 * 0.72;
                let side = if center_x > right_threshold {
                    MenuSide::Left
                } else {
                    MenuSide::Right
                };

                app.pets[idx].menu.open_on(side);
                app.pets[idx].behavior.set_menu_open(true);
                app.render_pet(idx);
                app.update_timer_cadence();
                true
            });

            if should_focus == Some(true) {
                SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
                SetForegroundWindow(hwnd);
            }
            0
        }
        WM_ACTIVATE => {
            if loword(wparam) as u32 == WA_INACTIVE {
                with_app(|app| {
                    let Some(idx) = app.pet_index_by_hwnd(hwnd) else {
                        return;
                    };
                    if app.pets[idx].menu.close() {
                        app.pets[idx].behavior.set_menu_open(false);
                        app.render_pet(idx);
                        app.update_timer_cadence();
                    }
                });
            }
            0
        }
        WM_KEYDOWN => {
            if wparam == VK_ESCAPE as usize {
                with_app(|app| {
                    let Some(idx) = app.pet_index_by_hwnd(hwnd) else {
                        return;
                    };
                    if app.pets[idx].menu.close() {
                        app.pets[idx].behavior.set_menu_open(false);
                        app.render_pet(idx);
                        app.update_timer_cadence();
                    }
                });
            }
            0
        }
        WM_DPICHANGED => {
            let new_dpi = loword(wparam) as f64;
            let suggested = lparam as *const RECT;
            with_app(|app| {
                let Some(idx) = app.pet_index_by_hwnd(hwnd) else {
                    return;
                };
                if new_dpi > 0.0 {
                    app.pets[idx].rebuild_surface_for_dpi(new_dpi / 96.0);
                    if !suggested.is_null() {
                        let rc = *suggested;
                        app.pets[idx].behavior.set_position(rc.left, rc.top);
                    }
                    app.render_pet(idx);
                }
            });
            0
        }
        WM_CLOSE => {
            let is_primary = with_app(|app| {
                app.pet_index_by_hwnd(hwnd)
                    .map(|idx| app.pets[idx].slot == 1)
                    .unwrap_or(false)
            })
            .unwrap_or(false);

            if is_primary {
                // Close companion windows first, then primary window
                let others: Vec<HWND> = with_app(|app| {
                    let list: Vec<HWND> = app
                        .pets
                        .iter()
                        .filter(|p| p.hwnd != hwnd)
                        .map(|p| p.hwnd)
                        .collect();
                    app.pets.retain(|p| p.hwnd == hwnd);
                    list
                })
                .unwrap_or_default();
                for other in others {
                    DestroyWindow(other);
                }
            }
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            let should_quit = with_app(|app| {
                if let Some(idx) = app.pet_index_by_hwnd(hwnd) {
                    let was_primary = app.pets[idx].slot == 1;
                    app.pets.remove(idx);
                    if was_primary {
                        KillTimer(hwnd, TICK_TIMER_ID);
                        if let Some(mut tray) = app.tray.take() {
                            tray.remove();
                        }
                        app.release_mutex();
                        return true;
                    }
                }
                false
            })
            .unwrap_or(false);

            if should_quit {
                PostQuitMessage(0);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn run() {
    updater::cleanup_old_binary_on_startup();
    let is_updated_relaunch = std::env::args().any(|a| a == "--updated");

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        // Native single-instance guard (retries briefly during seamless --updated relaunch)
        let mutex_wide = to_wide(MUTEX_NAME);
        let mut mutex: HANDLE = null_mut();
        let max_attempts = if is_updated_relaunch { 40 } else { 1 };
        let mut already_running = false;
        for attempt in 0..max_attempts {
            mutex = CreateMutexW(null(), 0, mutex_wide.as_ptr());
            if !mutex.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
                if attempt + 1 < max_attempts {
                    CloseHandle(mutex);
                    mutex = null_mut();
                    thread::sleep(Duration::from_millis(50));
                    continue;
                }
                already_running = true;
            }
            break;
        }

        if already_running {
            if !mutex.is_null() {
                CloseHandle(mutex);
            }
            let class_wide = to_wide(WINDOW_CLASS);
            let existing = FindWindowW(class_wide.as_ptr(), null());
            if !existing.is_null() {
                PostMessageW(existing, WM_SHOW_PETS, 0, 0);
                SetWindowPos(
                    existing,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
            return;
        }

        let hinstance = GetModuleHandleW(null());
        let class_wide = to_wide(WINDOW_CLASS);

        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_wide.as_ptr(),
            hIconSm: null_mut(),
        };

        if RegisterClassExW(&wc) == 0 {
            if !mutex.is_null() {
                CloseHandle(mutex);
            }
            return;
        }

        let taskbar_msg_wide = to_wide("TaskbarCreated");
        let taskbar_created_msg = RegisterWindowMessageW(taskbar_msg_wide.as_ptr());

        let app = AppState::new(hinstance, taskbar_created_msg, mutex);
        let initial_count = app.prefs.pet_count;
        APP.with(|cell| {
            *cell.borrow_mut() = Some(app);
        });

        spawn_slot_safe(1, false);
        for slot in 2..=initial_count {
            spawn_slot_safe(slot, true);
        }

        if let Some((primary, interval)) = with_app(|app| {
            let primary = app.primary_hwnd()?;
            app.tray = Some(TrayIcon::new(primary, hinstance));
            Some((primary, app.timer_interval_ms))
        })
        .flatten()
        {
            SetTimer(primary, TICK_TIMER_ID, interval, None);

            // Silent non-blocking update check a few seconds after launch
            let delay_ms = if std::env::var("PEREPET_UPDATE_URL").is_ok() {
                400
            } else {
                4500
            };
            let primary_raw = primary as usize;
            let tx_opt = with_app(|app| app.update_tx.clone());
            if let Some(tx) = tx_opt {
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(delay_ms));
                    let res = updater::check_for_update();
                    let _ = tx.send(UpdateEvent::CheckFinished(res));
                    PostMessageW(primary_raw as HWND, WM_UPDATE_EVENT, 0, 0);
                });
            }
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        APP.with(|cell| {
            if let Some(mut app) = cell.borrow_mut().take() {
                app.release_mutex();
            }
        });
    }
}

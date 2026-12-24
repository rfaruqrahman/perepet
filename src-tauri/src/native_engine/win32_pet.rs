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
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EnumDisplayMonitors,
    GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
    HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetLastInputInfo, ReleaseCapture, SetCapture, TrackMouseEvent, LASTINPUTINFO, TME_LEAVE,
    TRACKMOUSEEVENT, VK_ESCAPE,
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
use super::behavior::{screen_walk_bounds, BehaviorState, PetBehavior, WorkArea};
use super::canvas::{PremulBgraCanvas, SpriteOrientation};
use super::focus::{draw_focus_pill, FocusPhase, FocusTimer, FocusTransition};
use super::font::{draw_heart_emote, draw_typing_sparkle};
use super::menu::{MenuAction, MenuSide, MenuView, PetMenuState};
use super::prefs::{slot_spawn_offset_logical, AppPreferences, MAX_PET_COUNT};
use super::sfx::{self, SfxKind};
use super::surfaces;
use super::toy::{self, AimSession, TossedToy, ToyKind};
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
    drag_last_sample: Option<(i32, i32, Instant)>,
    drag_vel: (f64, f64),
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

    #[allow(clippy::too_many_arguments)]
    fn render_and_present(
        &mut self,
        assets: &mut AssetBank,
        pet_count: u8,
        pet_size: PetSize,
        sfx_enabled: bool,
        typing_enabled: bool,
        focus_badge: Option<&(String, bool)>,
        focus_work_mins: u32,
        focus_streak: u32,
        autostart_enabled: bool,
        update_state: &UpdateState,
    ) {
        let now = Instant::now();
        let total_scale = pet_size.scale() * self.dpi_scale;
        let pw = self.surface.width;
        let ph = self.surface.height;

        // Exact 0 px taskbar baseline contact: row 61 of 64x64 lands on row ph - 1!
        let anchor_x = pw / 2;
        let typing_bob_phys = (self.behavior.typing_bob_y_logical(now) * self.dpi_scale).round() as i32;
        let anchor_y = ph + (SPRITE_BOTTOM_MARGIN_PX * total_scale).round() as i32 - typing_bob_phys;
        let dst_w = (SPRITE_FRAME_SIZE as f64 * total_scale).round() as i32;
        let dst_h = (SPRITE_FRAME_SIZE as f64 * total_scale).round() as i32;
        let dst_x = anchor_x - dst_w / 2;
        let dst_y = anchor_y - dst_h;
        let flip_x = self.behavior.direction == Direction::Left;
        let orientation = match self.behavior.climb_side() {
            Some(Direction::Left) => SpriteOrientation::ClimbLeftWall,
            Some(Direction::Right) => SpriteOrientation::ClimbRightWall,
            None => SpriteOrientation::Upright { flip_x },
        };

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

        // 1. Draw pet sprite frame (upright or rotated 90° wall-crawling!) + optional Sleep Zzz overlay
        {
            let sprites = assets.sprites(character);
            let clip = sprites.clip(anim);
            let frame = &clip.frames[frame_idx.min(clip.frames.len() - 1)];
            canvas.blit_nearest_oriented_phys(frame, dst_x, dst_y, dst_w, dst_h, orientation);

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

        // 1b. Draw floating chunky pixel-art heart emote / typing sparkle above head
        if let Some(progress) = self.behavior.heart_emote_progress(now) {
            let sway = ((progress * std::f64::consts::TAU).sin() * 3.0 * dpi_scale).round() as i32;
            let base_y = (dst_y as f64 + 12.0 * total_scale) - (18.0 * dpi_scale * progress);
            let cy = (base_y.round() as i32).max((10.0 * dpi_scale).round() as i32);
            let unit_phys = (1.5 * dpi_scale).round().max(2.0) as i32;
            draw_heart_emote(&mut canvas, anchor_x + sway, cy, unit_phys);
        } else if let Some(progress) = self.behavior.typing_sparkle_progress(now) {
            let sway = ((progress * std::f64::consts::PI).sin() * 5.0 * dpi_scale).round() as i32;
            let base_y = (dst_y as f64 + 16.0 * total_scale) - (14.0 * dpi_scale * progress);
            let cy = (base_y.round() as i32).max((8.0 * dpi_scale).round() as i32);
            let unit_phys = (1.2 * dpi_scale).round().max(2.0) as i32;
            draw_typing_sparkle(&mut canvas, anchor_x + sway, cy, unit_phys);
        }

        // 1c. Draw compact Pomodoro countdown badge cleanly above primary pet
        if self.slot == 1 && !self.menu.open {
            if let Some((ref label, is_break)) = focus_badge {
                let top_y_logical =
                    ((dst_y as f64 + 10.0 * total_scale) / dpi_scale - 16.0).max(4.0);
                draw_focus_pill(
                    &mut canvas,
                    STAGE_WIDTH as f64 * 0.5,
                    top_y_logical,
                    label,
                    *is_break,
                );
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
                sfx_enabled,
                typing_enabled,
                focus_badge.map(|(s, _)| s.as_str()),
                focus_work_mins,
                focus_streak,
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
    own_pid: u32,
    active_toy: Option<TossedToy>,
    aim_session: Option<AimSession>,
    aim_requester_idx: Option<usize>,
    focus: FocusTimer,
    last_perch_check: Instant,
    last_curiosity_check: Instant,
    last_input_dw_time: u32,
    last_cursor_for_typing: (i32, i32),
    last_tick: Instant,
    timer_interval_ms: u32,
}

impl AppState {
    fn new(hinstance: HINSTANCE, taskbar_created_msg: u32, mutex_handle: HANDLE) -> Self {
        let cursor_arrow = unsafe { LoadCursorW(null_mut(), IDC_ARROW) };
        let cursor_hand = unsafe { LoadCursorW(null_mut(), IDC_HAND) };
        let (update_tx, update_rx) = mpsc::channel();
        let now = Instant::now();
        Self {
            hinstance,
            class_wide: to_wide(WINDOW_CLASS),
            title_wide: to_wide(WINDOW_TITLE),
            cursor_arrow,
            cursor_hand,
            assets: AssetBank::new(),
            prefs: AppPreferences::load(),
            pets: Vec::with_capacity(MAX_PET_COUNT as usize),
            tray: None,
            mutex_handle,
            pets_visible: true,
            autostart_enabled: autostart::is_enabled(),
            update_state: UpdateState::Idle,
            update_status_clear_at: None,
            update_tx,
            update_rx,
            taskbar_created_msg,
            own_pid: std::process::id(),
            active_toy: None,
            aim_session: None,
            aim_requester_idx: None,
            focus: FocusTimer::default(),
            last_perch_check: now,
            last_curiosity_check: now,
            last_input_dw_time: get_last_input_tick(),
            last_cursor_for_typing: get_cursor_screen(),
            last_tick: now,
            timer_interval_ms: 50,
        }
    }

    fn focus_badge_now(&self) -> Option<(String, bool)> {
        self.focus.badge_text(Instant::now())
    }

    fn tray_focus_label(&self) -> String {
        let now = Instant::now();
        match self.focus.phase {
            FocusPhase::Working => format!("Focus Active ({})", self.focus.format_mm_ss(now)),
            FocusPhase::Break => format!("Break Time ({})", self.focus.format_mm_ss(now)),
            FocusPhase::Off => "Start 25m Focus".to_string(),
        }
    }

    fn sync_focus_mode(&mut self) {
        let working = self.focus.is_working();
        for i in 0..self.pets.len() {
            let _ = self.pets[i].behavior.set_focus_working(working);
        }
        for i in 0..self.pets.len() {
            self.render_pet(i);
        }
    }

    fn toggle_sfx(&mut self) {
        self.prefs.sfx_enabled = !self.prefs.sfx_enabled;
        self.prefs.save();
        if self.prefs.sfx_enabled {
            sfx::play(SfxKind::Pet, true);
        }
        self.redraw_open_menus();
    }

    fn toggle_typing_buddy(&mut self) {
        self.prefs.typing_buddy_enabled = !self.prefs.typing_buddy_enabled;
        self.prefs.save();
        if self.prefs.typing_buddy_enabled {
            sfx::play(SfxKind::Pet, self.prefs.sfx_enabled);
        }
        self.redraw_open_menus();
    }

    fn call_all_pets(&mut self, anchor_center_x_phys: f64) {
        sfx::play(SfxKind::Whistle, self.prefs.sfx_enabled);
        for i in 0..self.pets.len() {
            if self.pets[i].menu.open {
                self.pets[i].menu.close();
                self.pets[i].behavior.set_menu_open(false);
            }
            let hwnd = self.pets[i].hwnd;
            let wa = query_roam_work_area_for_hwnd(hwnd);
            let pw = self.pets[i].phys_w();
            let dpi = self.pets[i].dpi_scale;
            let tier = ((i + 1) / 2) as f64;
            let sign = if i % 2 == 0 { -1.0 } else { 1.0 };
            let crowd_offset = if i == 0 { 0.0 } else { sign * tier * 42.0 * dpi };
            let target_win_x = anchor_center_x_phys - (pw as f64 * 0.5) + crowd_offset;
            let size = self.prefs.pet_size;
            if self.pets[i]
                .behavior
                .start_rally_to(target_win_x, wa, pw, size, dpi)
            {
                self.render_pet(i);
            }
        }
        self.update_timer_cadence();
    }

    fn today_focus_streak(&self) -> u32 {
        let today = sfx::local_date_string();
        self.prefs.today_focus_streak(&today)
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
        let sfx_on = self.prefs.sfx_enabled;
        let typing_on = self.prefs.typing_buddy_enabled;
        let badge = self.focus_badge_now();
        let focus_mins = self.focus.work_mins;
        let streak = self.today_focus_streak();
        let auto = self.autostart_enabled;
        let upd = self.update_state.clone();
        self.pets[idx].render_and_present(
            &mut self.assets,
            count,
            size,
            sfx_on,
            typing_on,
            badge.as_ref(),
            focus_mins,
            streak,
            auto,
            &upd,
        );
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
        let count = desired.clamp(1, MAX_PET_COUNT);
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
        for i in 0..self.pets.len() {
            self.render_pet(i);
        }
    }

    fn toggle_autostart(&mut self) {
        self.autostart_enabled = autostart::toggle();
        self.redraw_open_menus();
    }

    fn redraw_open_menus(&mut self) {
        for i in 0..self.pets.len() {
            if self.pets[i].menu.open {
                self.render_pet(i);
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

        let target_ms = if self.active_toy.is_some()
            || self.pets.iter().any(|p| {
                matches!(
                    p.behavior.state,
                    BehaviorState::Falling | BehaviorState::Dragging
                ) || p.pending_single_click.is_some()
            })
        {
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

        // 0. Tick Pomodoro / Focus Timer
        let (focus_sec_changed, focus_transition) = self.focus.tick(now);
        match focus_transition {
            FocusTransition::WorkCompletedStartBreak => {
                let today = sfx::local_date_string();
                let _ = self.prefs.record_focus_completed(&today);
                sfx::play(SfxKind::FocusDone, self.prefs.sfx_enabled);
                for i in 0..self.pets.len() {
                    self.pets[i].behavior.celebrate_focus_break();
                    self.render_pet(i);
                }
            }
            FocusTransition::BreakCompleted => {
                sfx::play(SfxKind::Greet, self.prefs.sfx_enabled);
                self.sync_focus_mode();
            }
            FocusTransition::None if focus_sec_changed => {
                for i in 0..self.pets.len() {
                    if self.pets[i].slot == 1 || self.pets[i].menu.open {
                        self.render_pet(i);
                    }
                }
            }
            FocusTransition::None => {}
        }

        let sfx_on = self.prefs.sfx_enabled;
        let own_pid = self.own_pid;

        // 1. Validate perched host windows for pets AND active toy (ride along when moved, fall when closed/minimized/covered)
        let toy_is_perched = self
            .active_toy
            .as_ref()
            .map_or(false, |t| t.perch_hwnd.is_some());
        let should_check_perch = (toy_is_perched
            || self.pets.iter().any(|p| p.behavior.perch_hwnd.is_some()))
            && now.duration_since(self.last_perch_check) >= Duration::from_millis(55);
        if should_check_perch {
            self.last_perch_check = now;
            for i in 0..self.pets.len() {
                let Some(raw_hwnd) = self.pets[i].behavior.perch_hwnd else {
                    continue;
                };
                let target_hwnd = raw_hwnd as HWND;
                let host_wa = query_work_area_for_hwnd(target_hwnd);
                let pw = self.pets[i].phys_w();
                let ph = self.pets[i].phys_h();
                let dpi = self.pets[i].dpi_scale;
                let pet_cx = self.pets[i].behavior.pos_x.round() as i32 + pw / 2;

                if let Some(surf) =
                    surfaces::validate_perch(target_hwnd, pet_cx, own_pid, host_wa, dpi)
                {
                    if self.pets[i]
                        .behavior
                        .follow_perch_move(surf.left, surf.top, surf.right, pw, ph, dpi)
                    {
                        self.pets[i].move_window_only(true);
                    }
                } else {
                    self.pets[i].behavior.detach_perch_and_fall(dpi);
                    self.render_pet(i);
                }
            }

            if let Some(ref mut toy) = self.active_toy {
                if let Some(raw_hwnd) = toy.perch_hwnd {
                    let target_hwnd = raw_hwnd as HWND;
                    let host_wa = query_work_area_for_hwnd(target_hwnd);
                    let toy_cx = toy.center_x_phys().round() as i32;
                    if let Some(surf) = surfaces::validate_perch(
                        target_hwnd,
                        toy_cx,
                        own_pid,
                        host_wa,
                        toy.dpi_scale,
                    ) {
                        toy.follow_perch_move(surf.left, surf.top, surf.right);
                    } else {
                        toy.detach_perch_and_fall();
                    }
                }
            }
        }

        // 1b. Gentle mouse curiosity + private zero-keylogger Typing Buddy detector (~180ms)
        let mut cursor_opt: Option<(f64, f64)> = None;
        let mut user_is_typing = false;
        if now.duration_since(self.last_curiosity_check) >= Duration::from_millis(180) {
            self.last_curiosity_check = now;
            let (cx, cy) = get_cursor_screen();
            cursor_opt = Some((cx as f64, cy as f64));

            let input_tick = get_last_input_tick();
            let cursor_moved = (cx, cy) != self.last_cursor_for_typing;
            let any_dragging = self.pets.iter().any(|p| p.is_dragging);
            if self.prefs.typing_buddy_enabled
                && input_tick != self.last_input_dw_time
                && !cursor_moved
                && !any_dragging
            {
                user_is_typing = true;
            }
            self.last_input_dw_time = input_tick;
            self.last_cursor_for_typing = (cx, cy);
        }

        // 2. Tick individual pet animations, movement, curiosity, typing buddy, parade & landing
        let mut parade_leaders: Vec<(usize, f64, Direction, f64, f64)> = Vec::new();
        for i in 0..self.pets.len() {
            let mut redraw = false;

            if let Some(fire_at) = self.pets[i].pending_single_click {
                if now >= fire_at {
                    self.pets[i].pending_single_click = None;
                    if self.pets[i].behavior.handle_pet_click() {
                        sfx::play(SfxKind::Pet, sfx_on);
                        redraw = true;
                    }
                }
            }

            let hwnd = self.pets[i].hwnd;
            let single_wa = query_work_area_for_hwnd(hwnd);
            let roam_wa = query_roam_work_area_for_hwnd(hwnd);
            let pw = self.pets[i].phys_w();
            let ph = self.pets[i].phys_h();
            let dpi = self.pets[i].dpi_scale;

            if let Some((mx, my)) = cursor_opt {
                if self.pets[i].behavior.observe_cursor(mx, my, pw, ph, dpi, now) {
                    redraw = true;
                }
            }
            if user_is_typing && self.pets[i].behavior.on_user_typing(now) {
                redraw = true;
            }

            let size = self.prefs.pet_size;
            let outcome = self.pets[i]
                .behavior
                .tick(now, dt, &mut self.assets, roam_wa, pw, ph, size, dpi);

            if outcome.bounced {
                sfx::play(SfxKind::Bounce, sfx_on);
            }
            if outcome.started_walk && self.pets.len() >= 2 && self.active_toy.is_none() {
                parade_leaders.push((
                    i,
                    self.pets[i].behavior.pos_x,
                    self.pets[i].behavior.direction,
                    self.pets[i].behavior.walk_target_x,
                    dpi,
                ));
            }

            let mut landed_on_window = false;
            if let Some(prev_foot_y) = outcome.falling_prev_foot_y {
                if self.pets[i].behavior.state == BehaviorState::Falling {
                    let new_foot_y = self.pets[i].behavior.pos_y.round() as i32 + ph;
                    let pet_cx = self.pets[i].behavior.pos_x.round() as i32 + pw / 2;
                    let windows = surfaces::enumerate_app_windows(own_pid, single_wa, dpi);
                    if let Some(surf) = surfaces::find_landing_surface(
                        &windows,
                        single_wa,
                        pet_cx,
                        prev_foot_y - 2,
                        new_foot_y + 2,
                        dpi,
                    ) {
                        self.pets[i].behavior.attach_perch(
                            surf.hwnd as isize,
                            surf.left,
                            surf.top,
                            surf.right,
                            pw,
                            ph,
                            dpi,
                        );
                        landed_on_window = true;
                        redraw = true;
                    }
                }
            }

            if redraw || outcome.redraw {
                self.render_pet(i);
                if landed_on_window {
                    self.pets[i].move_window_only(true);
                }
            } else if outcome.moved {
                self.pets[i].move_window_only(false);
            }
        }

        // 2b. Cozy Follow-the-Leader Parade: nearby idle/sitting pets occasionally trail a walking buddy!
        for (leader_idx, leader_x, leader_dir, leader_target_x, leader_dpi) in parade_leaders {
            let mut joined = 0usize;
            for j in 0..self.pets.len() {
                if j == leader_idx || joined >= 3 {
                    continue;
                }
                if (self.pets[j].behavior.pos_x - leader_x).abs() > 260.0 * leader_dpi {
                    continue;
                }
                if fastrand::f64() < 0.34 {
                    let hwnd_j = self.pets[j].hwnd;
                    let roam_wa = query_roam_work_area_for_hwnd(hwnd_j);
                    let pw = self.pets[j].phys_w();
                    let dpi = self.pets[j].dpi_scale;
                    let trail = (joined as f64 + 1.0) * 54.0 * dpi;
                    let size = self.prefs.pet_size;
                    if self.pets[j].behavior.join_parade_walk(
                        leader_target_x,
                        leader_dir,
                        trail,
                        roam_wa,
                        pw,
                        size,
                        dpi,
                    ) {
                        self.render_pet(j);
                        joined += 1;
                    }
                }
            }
        }

        // 3. Tick throwable snack / mini toy physics (supports open windows & taskbar!) & sprint chase + catch!
        let mut toy_expired = false;
        let mut toy_snapshot: Option<(f64, bool, bool, Option<isize>)> = None;
        if let Some(ref mut toy) = self.active_toy {
            let toy_wa = query_work_area_for_hwnd(toy.hwnd);
            toy.tick(dt, toy_wa, own_pid);
            if toy.is_expired(now) {
                toy_expired = true;
            } else {
                let dist_to_floor =
                    toy_wa.bottom as f64 - (toy.pos_y + toy.phys_size as f64);
                let near_floor = toy.grounded || dist_to_floor <= 90.0 * toy.dpi_scale;
                toy_snapshot = Some((toy.center_x_phys(), toy.grounded, near_floor, toy.perch_hwnd));
            }
        }

        if toy_expired {
            self.active_toy = None;
            for i in 0..self.pets.len() {
                if self.pets[i].behavior.state == BehaviorState::Chasing {
                    self.pets[i].behavior.stop_chasing_to_idle();
                    self.render_pet(i);
                }
            }
        } else if let Some((toy_cx, toy_grounded, near_floor, toy_perch_hwnd)) = toy_snapshot {
            if toy_grounded
                && toy_perch_hwnd.is_none()
                && !self.pets.is_empty()
                && self.pets.iter().all(|p| p.behavior.perch_hwnd.is_some())
            {
                for i in 0..self.pets.len() {
                    let pet_dpi = self.pets[i].dpi_scale;
                    self.pets[i].behavior.detach_perch_and_fall(pet_dpi);
                    self.render_pet(i);
                }
            }

            if toy_grounded || (toy_perch_hwnd.is_none() && near_floor) {
                let mut winner: Option<(usize, f64)> = None;
                for i in 0..self.pets.len() {
                    if !self.pets[i].behavior.can_chase_surface(toy_perch_hwnd) {
                        if self.pets[i].behavior.state == BehaviorState::Chasing {
                            self.pets[i].behavior.stop_chasing_to_idle();
                            self.render_pet(i);
                        }
                        continue;
                    }
                    let pw = self.pets[i].phys_w() as f64;
                    let mut target_win_x = toy_cx - pw * 0.5;
                    if let Some((pl, pr)) = self.pets[i].behavior.perch_bounds {
                        let inset = (10.0 * self.pets[i].dpi_scale).round();
                        let lo = (pl as f64 + inset) - pw * 0.5;
                        let hi = ((pr as f64 - inset) - pw * 0.5).max(lo);
                        target_win_x = target_win_x.clamp(lo, hi);
                    }
                    if self.pets[i].behavior.set_chase_target(target_win_x) {
                        self.render_pet(i);
                    }
                    if toy_grounded {
                        let pet_cx = self.pets[i].behavior.pos_x + pw * 0.5;
                        let dist = (pet_cx - toy_cx).abs();
                        if dist <= 28.0 * self.pets[i].dpi_scale {
                            if winner.map_or(true, |(_, best)| dist < best) {
                                winner = Some((i, dist));
                            }
                        }
                    }
                }

                if let Some((winner_idx, _)) = winner {
                    self.active_toy = None;
                    sfx::play(SfxKind::Catch, sfx_on);
                    for i in 0..self.pets.len() {
                        if i == winner_idx {
                            self.pets[i].behavior.finish_chase_catch(true);
                            self.render_pet(i);
                        } else if self.pets[i].behavior.state == BehaviorState::Chasing {
                            self.pets[i].behavior.finish_chase_catch(false);
                            self.render_pet(i);
                        }
                    }
                }
            }
        }

        // 4. Inter-pet social interactions (face each other + floating pixel heart emote!)
        if self.pets.len() >= 2 && self.active_toy.is_none() {
            let mut greet_pair: Option<(usize, usize)> = None;
            'pair_scan: for i in 0..self.pets.len() {
                if !self.pets[i].behavior.can_socialize(now) {
                    continue;
                }
                for j in (i + 1)..self.pets.len() {
                    if !self.pets[j].behavior.can_socialize(now) {
                        continue;
                    }
                    if self.pets[i].behavior.perch_hwnd != self.pets[j].behavior.perch_hwnd {
                        continue;
                    }
                    let dpi = self.pets[i].dpi_scale;
                    if (self.pets[i].behavior.pos_y - self.pets[j].behavior.pos_y).abs()
                        > 16.0 * dpi
                    {
                        continue;
                    }
                    let cx_i = self.pets[i].behavior.pos_x + self.pets[i].phys_w() as f64 * 0.5;
                    let cx_j = self.pets[j].behavior.pos_x + self.pets[j].phys_w() as f64 * 0.5;
                    let dist = (cx_i - cx_j).abs();
                    if dist <= 96.0 * dpi {
                        let pair = if cx_i <= cx_j { (i, j) } else { (j, i) };
                        greet_pair = Some(pair);
                        break 'pair_scan;
                    }
                }
            }

            if let Some((left_idx, right_idx)) = greet_pair {
                let do_jump = fastrand::f64() < 0.35;
                sfx::play(SfxKind::Greet, sfx_on);
                self.pets[left_idx]
                    .behavior
                    .trigger_social_greet(Direction::Right, do_jump);
                self.pets[right_idx]
                    .behavior
                    .trigger_social_greet(Direction::Left, do_jump);
                self.render_pet(left_idx);
                self.render_pet(right_idx);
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
    if !visible {
        cancel_aim_mode_safe();
    }
    let hwnds: Vec<(HWND, i32, i32, i32, i32)> = with_app(|app| {
        if app.pets_visible == visible {
            return Vec::new();
        }
        app.pets_visible = visible;
        app.last_tick = Instant::now();
        if !visible {
            app.active_toy = None;
        }

        let mut out = Vec::with_capacity(app.pets.len());

        for i in 0..app.pets.len() {
            if !visible {
                app.pets[i].behavior.stop_chasing_to_idle();
            }
            if !visible && app.pets[i].menu.close() {
                app.pets[i].behavior.set_menu_open(false);
                app.render_pet(i);
            } else if visible {
                app.render_pet(i);
            }
            out.push((
                app.pets[i].hwnd,
                app.pets[i].behavior.pos_x.round() as i32,
                app.pets[i].behavior.pos_y.round() as i32,
                app.pets[i].phys_w(),
                app.pets[i].phys_h(),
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
        let mut out = Vec::with_capacity(app.pets.len());

        for i in 0..app.pets.len() {
            let pw = app.pets[i].phys_w();
            let ph = app.pets[i].phys_h();
            let dpi = app.pets[i].dpi_scale;
            let size = app.prefs.pet_size;
            let centered_x = wa.left + (wa.width() - pw) / 2;
            let (min_x, max_x) = screen_walk_bounds(wa, pw, size, dpi);
            let floor_y = (wa.bottom - ph).max(wa.top);
            let offset_logical = slot_spawn_offset_logical(app.pets[i].slot);
            let target_x = (centered_x + (offset_logical * dpi).round() as i32)
                .clamp(min_x.round() as i32, max_x.round() as i32);
            app.pets[i].behavior.set_position(target_x, floor_y);
            app.pets[i]
                .behavior
                .handle_drag_end(wa, pw, ph, size, dpi, 0.0, 0.0);
            app.render_pet(i);
            out.push((app.pets[i].hwnd, target_x, floor_y, pw, ph));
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

    let open_menu_hwnd: Option<HWND> = with_app(|app| {
        app.prune_unused_assets();
        app.redraw_open_menus();
        app.update_timer_cadence();
        app.pets.iter().find(|p| p.menu.open).map(|p| p.hwnd)
    })
    .flatten();

    // Keep the pet window with an open Settings menu above newly spawned buddies
    // so rapid clicks on [+] / [-] are never intercepted by a falling companion.
    if let Some(menu_hwnd) = open_menu_hwnd {
        unsafe {
            SetWindowPos(
                menu_hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE,
            );
            SetForegroundWindow(menu_hwnd);
        }
    }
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
        let (min_x, max_x) = screen_walk_bounds(wa, pw, app.prefs.pet_size, dpi_scale);
        let floor_y = (wa.bottom - ph).max(wa.top);

        let offset_logical = slot_spawn_offset_logical(slot);
        let target_x = (centered_x + (offset_logical * dpi_scale).round() as i32)
            .clamp(min_x.round() as i32, max_x.round() as i32);
        let drop_height = 110.0 + ((slot.saturating_sub(1) % 4) as f64) * 26.0;
        let target_y = if drop_in && slot > 1 {
            (floor_y - (drop_height * dpi_scale).round() as i32).clamp(wa.top, floor_y)
        } else {
            floor_y
        };

        let character = app.prefs.character_for_slot(slot);
        let direction = if slot % 2 == 0 {
            Direction::Left
        } else {
            Direction::Right
        };
        let mut behavior = PetBehavior::new(character, direction, target_x, target_y);
        behavior.focus_working = app.focus.is_working();
        if drop_in && slot > 1 {
            behavior.start_drop_if_airborne(wa, ph, dpi_scale);
        }

        let pet = PetInstance {
            slot,
            hwnd,
            dpi_scale,
            surface,
            behavior,
            menu: PetMenuState::default(),
            pending_press: None,
            is_dragging: false,
            drag_last_sample: None,
            drag_vel: (0.0, 0.0),
            last_click_at: None,
            pending_single_click: None,
            tracking_mouse: false,
        };

        app.pets.push(pet);
        let new_idx = app.pets.len() - 1;
        app.render_pet(new_idx);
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

/// Merges horizontally contiguous monitors whose taskbar floor aligns (Multi-Monitor Roaming!).
fn query_roam_work_area_for_hwnd(hwnd: HWND) -> WorkArea {
    let base = query_work_area_for_hwnd(hwnd);
    let mut rects: Vec<WorkArea> = Vec::with_capacity(4);
    unsafe extern "system" fn enum_mon_cb(
        hmon: HMONITOR,
        _hdc: HDC,
        _rc: *mut RECT,
        lparam: LPARAM,
    ) -> i32 {
        let out = &mut *(lparam as *mut Vec<WorkArea>);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(hmon, &mut mi) != 0 {
            out.push(WorkArea {
                left: mi.rcWork.left,
                top: mi.rcWork.top,
                right: mi.rcWork.right,
                bottom: mi.rcWork.bottom,
            });
        }
        1
    }
    unsafe {
        let _ = EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(enum_mon_cb),
            (&mut rects as *mut Vec<WorkArea>) as LPARAM,
        );
    }
    let mut merged = base;
    let mut changed = true;
    while changed {
        changed = false;
        for &r in &rects {
            if (r.bottom - base.bottom).abs() <= 64 {
                let adjacent = r.left <= merged.right + 16 && r.right >= merged.left - 16;
                if adjacent {
                    let nl = merged.left.min(r.left);
                    let nr = merged.right.max(r.right);
                    let nt = merged.top.max(r.top);
                    if nl != merged.left || nr != merged.right || nt != merged.top {
                        merged.left = nl;
                        merged.right = nr;
                        merged.top = nt;
                        changed = true;
                    }
                }
            }
        }
    }
    merged
}

fn get_last_input_tick() -> u32 {
    unsafe {
        let mut lii = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut lii) != 0 {
            lii.dwTime
        } else {
            0
        }
    }
}

fn query_work_area_for_point(x: i32, y: i32) -> WorkArea {
    unsafe {
        let hmon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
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

enum DeferredMenuAction {
    SetPetCount(u8),
    StartAimToy(ToyKind, Option<usize>),
}

/// Cancels any active Aim & Throw session safely outside `APP` RefCell borrow.
fn cancel_aim_mode_safe() {
    let old = with_app(|app| {
        app.aim_requester_idx = None;
        app.aim_session.take()
    })
    .flatten();
    drop(old);
}

/// Enters interactive Aim & Throw mode so the user chooses exactly where & how to throw the snack/toy!
fn start_aim_mode_safe(kind: ToyKind, requester_idx: Option<usize>) {
    set_pets_visible_safe(true);
    cancel_aim_mode_safe();

    let prep = with_app(|app| {
        let dpi = requester_idx
            .and_then(|i| app.pets.get(i))
            .or_else(|| app.pets.first())
            .map(|p| p.dpi_scale)
            .unwrap_or(1.0);
        (app.hinstance, dpi)
    });
    let Some((hinstance, dpi)) = prep else {
        return;
    };

    let cursor = get_cursor_screen();
    let session = AimSession::spawn(hinstance, kind, cursor, dpi);
    with_app(|app| {
        app.aim_session = session;
        app.aim_requester_idx = requester_idx;
    });
}

/// Launches the chosen snack/toy at the exact screen position & fling velocity chosen by the user!
fn launch_aimed_toy_safe(
    kind: ToyKind,
    start_cx: i32,
    start_cy: i32,
    vel_x: f64,
    vel_y: f64,
    requester_idx: Option<usize>,
) {
    let prep = with_app(|app| {
        let old = app.active_toy.take();
        let hinstance = app.hinstance;
        let dpi = requester_idx
            .and_then(|i| app.pets.get(i))
            .or_else(|| app.pets.first())
            .map(|p| p.dpi_scale)
            .unwrap_or(1.0);
        (old, hinstance, dpi)
    });

    let Some((old_toy, hinstance, dpi)) = prep else {
        return;
    };
    drop(old_toy);

    let wa = query_work_area_for_point(start_cx, start_cy);
    let new_toy = TossedToy::spawn_thrown(hinstance, kind, wa, start_cx, start_cy, vel_x, vel_y, dpi);
    with_app(|app| {
        sfx::play(SfxKind::Bounce, app.prefs.sfx_enabled);
        app.active_toy = new_toy;
        app.last_tick = Instant::now();
        app.update_timer_cadence();
    });
}

/// Window procedure for the 0 KB invisible click/drag catcher during interactive Aim & Throw mode.
unsafe extern "system" fn aim_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            let cursor = get_cursor_screen();
            with_app(|app| {
                if let Some(ref mut aim) = app.aim_session {
                    if aim.capture_hwnd == hwnd {
                        aim.update_cursor(cursor);
                    }
                }
            });
            0
        }
        WM_LBUTTONDOWN => {
            let cursor = get_cursor_screen();
            SetCapture(hwnd);
            with_app(|app| {
                if let Some(ref mut aim) = app.aim_session {
                    if aim.capture_hwnd == hwnd {
                        aim.press_screen = Some(cursor);
                        aim.update_cursor(cursor);
                    }
                }
            });
            0
        }
        WM_LBUTTONUP => {
            // IMPORTANT: extract press_screen & take aim_session BEFORE ReleaseCapture(),
            // because ReleaseCapture() synchronously sends WM_CAPTURECHANGED!
            let release = get_cursor_screen();
            let launch = with_app(|app| {
                let is_ready = app
                    .aim_session
                    .as_ref()
                    .map_or(false, |a| a.capture_hwnd == hwnd && a.press_screen.is_some());
                if !is_ready {
                    return None;
                }
                let aim = app.aim_session.take()?;
                let kind = aim.kind;
                let req = app.aim_requester_idx.take();
                let (px, py) = aim.press_screen?;
                let dpi = aim.dpi_scale;
                let dx = (release.0 - px) as f64;
                let dy = (release.1 - py) as f64;
                let (vx, vy) = if dx.hypot(dy) < 12.0 * dpi {
                    // Quick click: playful pop right at cursor (hops cleanly above a title bar if clicked near edge!)
                    (0.0, -210.0 * dpi)
                } else {
                    // Click & drag: fling smoothly in the exact dragged direction & speed!
                    let fx = (dx * 3.4).clamp(-980.0 * dpi, 980.0 * dpi);
                    let fy = (dy * 3.4 - 110.0 * dpi).clamp(-880.0 * dpi, 420.0 * dpi);
                    (fx, fy)
                };
                Some((aim, kind, vx, vy, req))
            })
            .flatten();

            ReleaseCapture();

            if let Some((old_aim, kind, vx, vy, req)) = launch {
                drop(old_aim);
                launch_aimed_toy_safe(kind, release.0, release.1, vx, vy, req);
            }
            0
        }
        WM_RBUTTONUP => {
            ReleaseCapture();
            cancel_aim_mode_safe();
            0
        }
        WM_KEYDOWN => {
            if wparam == VK_ESCAPE as usize {
                ReleaseCapture();
                cancel_aim_mode_safe();
            }
            0
        }
        WM_ACTIVATE => {
            if loword(wparam) as u32 == WA_INACTIVE {
                cancel_aim_mode_safe();
            }
            0
        }
        WM_CAPTURECHANGED => {
            with_app(|app| {
                if let Some(ref mut aim) = app.aim_session {
                    if aim.capture_hwnd == hwnd {
                        aim.press_screen = None;
                    }
                }
            });
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn finish_pet_drag(app: &mut AppState, idx: usize) {
    let hwnd = app.pets[idx].hwnd;
    let wa = query_work_area_for_hwnd(hwnd);
    let pw = app.pets[idx].phys_w();
    let ph = app.pets[idx].phys_h();
    let dpi = app.pets[idx].dpi_scale;
    let (vx, vy) = app.pets[idx].drag_vel;
    app.pets[idx].drag_last_sample = None;
    app.pets[idx].drag_vel = (0.0, 0.0);

    let roam_wa = query_roam_work_area_for_hwnd(hwnd);
    let pet_cx = app.pets[idx].behavior.pos_x.round() as i32 + pw / 2;
    let foot_y = app.pets[idx].behavior.pos_y.round() as i32 + ph;
    let is_strong_fling = vx.abs() > 140.0 * dpi || vy < -120.0 * dpi;

    let windows = surfaces::enumerate_app_windows(app.own_pid, wa, dpi);
    let snap_up = (26.0 * dpi).round() as i32;
    let snap_down = (22.0 * dpi).round() as i32;

    if !is_strong_fling {
        if let Some(surf) = surfaces::find_landing_surface(
            &windows,
            wa,
            pet_cx,
            foot_y - snap_up,
            foot_y + snap_down,
            dpi,
        ) {
            app.pets[idx].behavior.attach_perch(
                surf.hwnd as isize,
                surf.left,
                surf.top,
                surf.right,
                pw,
                ph,
                dpi,
            );
            app.render_pet(idx);
            app.pets[idx].move_window_only(true);
            app.update_timer_cadence();
            return;
        }
    }

    let size = app.prefs.pet_size;
    app.pets[idx]
        .behavior
        .handle_drag_end(roam_wa, pw, ph, size, dpi, vx, vy);

    app.render_pet(idx);
    app.pets[idx].move_window_only(true);
    app.update_timer_cadence();
}

fn handle_menu_action(
    app: &mut AppState,
    idx: usize,
    action: MenuAction,
) -> Option<DeferredMenuAction> {
    match action {
        MenuAction::PrevPack => {
            app.pets[idx].menu.active_pack = app.pets[idx].menu.active_pack.prev();
            app.pets[idx].menu.hovered = None;
            app.render_pet(idx);
            None
        }
        MenuAction::NextPack => {
            app.pets[idx].menu.active_pack = app.pets[idx].menu.active_pack.next();
            app.pets[idx].menu.hovered = None;
            app.render_pet(idx);
            None
        }
        MenuAction::SelectCharacter(ch_id) => {
            let slot = app.pets[idx].slot;
            app.prefs.set_character_for_slot(slot, ch_id);
            app.prefs.save();

            app.pets[idx].menu.close();
            app.pets[idx].behavior.switch_character(ch_id);
            sfx::play(SfxKind::Pet, app.prefs.sfx_enabled);
            app.render_pet(idx);
            app.prune_unused_assets();
            app.update_timer_cadence();
            None
        }
        MenuAction::CallAllPets => {
            let anchor_cx =
                app.pets[idx].behavior.pos_x + app.pets[idx].phys_w() as f64 * 0.5;
            app.call_all_pets(anchor_cx);
            None
        }
        MenuAction::OpenToys => {
            app.pets[idx].menu.view = MenuView::Toys;
            app.pets[idx].menu.hovered = None;
            app.render_pet(idx);
            None
        }
        MenuAction::SelectToy(kind) => {
            app.pets[idx].menu.close();
            app.pets[idx].behavior.set_menu_open(false);
            app.render_pet(idx);
            app.update_timer_cadence();
            Some(DeferredMenuAction::StartAimToy(kind, Some(idx)))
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
        MenuAction::DecPetCount => {
            if app.prefs.pet_count > 1 {
                Some(DeferredMenuAction::SetPetCount(app.prefs.pet_count - 1))
            } else {
                None
            }
        }
        MenuAction::IncPetCount => {
            if app.prefs.pet_count < MAX_PET_COUNT {
                Some(DeferredMenuAction::SetPetCount(app.prefs.pet_count + 1))
            } else {
                None
            }
        }
        MenuAction::SetPetSize(next_size) => {
            app.apply_pet_size(next_size);
            None
        }
        MenuAction::OpenFocus => {
            app.pets[idx].menu.view = MenuView::Focus;
            app.pets[idx].menu.hovered = None;
            app.render_pet(idx);
            None
        }
        MenuAction::ToggleSfx => {
            app.toggle_sfx();
            None
        }
        MenuAction::ToggleTypingBuddy => {
            app.toggle_typing_buddy();
            None
        }
        MenuAction::StartFocus(mins) => {
            app.focus.start_work(mins);
            app.pets[idx].menu.close();
            app.pets[idx].behavior.set_menu_open(false);
            app.sync_focus_mode();
            app.update_timer_cadence();
            None
        }
        MenuAction::StopFocus => {
            if app.focus.phase != FocusPhase::Off {
                app.focus.stop();
                app.sync_focus_mode();
                app.update_timer_cadence();
            }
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
        TrayCommand::CallAllPets => {
            set_pets_visible_safe(true);
            with_app(|app| {
                let (cx, _) = get_cursor_screen();
                app.call_all_pets(cx as f64);
            });
        }
        TrayCommand::ResetPositions => {
            reset_positions_safe();
        }
        TrayCommand::StartAimToy(kind) => {
            start_aim_mode_safe(kind, None);
        }
        TrayCommand::SetPetCount(count) => {
            set_pets_visible_safe(true);
            apply_pet_count_safe(count);
        }
        TrayCommand::SetPetSize(size) => {
            with_app(|app| app.apply_pet_size(size));
        }
        TrayCommand::StartFocus(mins) => {
            set_pets_visible_safe(true);
            with_app(|app| {
                app.focus.start_work(mins);
                app.sync_focus_mode();
            });
        }
        TrayCommand::StopFocus => {
            with_app(|app| {
                app.focus.stop();
                app.sync_focus_mode();
            });
        }
        TrayCommand::ToggleSfx => {
            with_app(|app| app.toggle_sfx());
        }
        TrayCommand::ToggleTypingBuddy => {
            with_app(|app| app.toggle_typing_buddy());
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
                            app.prefs.sfx_enabled,
                            app.prefs.typing_buddy_enabled,
                            app.tray_focus_label(),
                            app.today_focus_streak(),
                            app.autostart_enabled,
                            app.update_state.clone(),
                        )
                    });
                    if let Some((vis, count, size, sfx_on, typ_on, focus_lbl, streak, auto, upd)) =
                        snap
                    {
                        if let Some(cmd) = tray::show_context_menu(
                            hwnd,
                            vis,
                            count,
                            size,
                            sfx_on,
                            typ_on,
                            &focus_lbl,
                            streak,
                            auto,
                            &upd,
                        ) {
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
            let deferred = with_app(|app| {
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

            if let Some(action) = deferred {
                match action {
                    DeferredMenuAction::SetPetCount(next_count) => apply_pet_count_safe(next_count),
                    DeferredMenuAction::StartAimToy(kind, req_idx) => {
                        start_aim_mode_safe(kind, req_idx)
                    }
                }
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
                    let now = Instant::now();
                    if let Some((px, py, pt)) = app.pets[idx].drag_last_sample {
                        let dt = now.duration_since(pt).as_secs_f64();
                        if dt >= 0.004 && dt <= 0.15 {
                            let ivx = (cursor.0 - px) as f64 / dt;
                            let ivy = (cursor.1 - py) as f64 / dt;
                            let (ovx, ovy) = app.pets[idx].drag_vel;
                            app.pets[idx].drag_vel = (ovx * 0.45 + ivx * 0.55, ovy * 0.45 + ivy * 0.55);
                        } else if dt > 0.15 {
                            app.pets[idx].drag_vel = (0.0, 0.0);
                        }
                    }
                    app.pets[idx].drag_last_sample = Some((cursor.0, cursor.1, now));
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
                        app.pets[idx].drag_last_sample = Some((cursor.0, cursor.1, Instant::now()));
                        app.pets[idx].drag_vel = (0.0, 0.0);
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
                    finish_pet_drag(app, idx);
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
                            sfx::play(SfxKind::Jump, app.prefs.sfx_enabled);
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
                    finish_pet_drag(app, idx);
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

                // Ignore right-click menu while mid-climb so the pet never pauses floating on a wall
                if app.pets[idx].behavior.state == BehaviorState::Climbing {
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

                let initial_pack = app.pets[idx].behavior.character.pack();
                app.pets[idx].menu.open_on(side, initial_pack);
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
                cancel_aim_mode_safe();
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
                        app.active_toy = None;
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
        toy::register_toy_window_classes(hinstance, Some(aim_wnd_proc));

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

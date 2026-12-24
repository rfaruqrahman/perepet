use std::cell::RefCell;
use std::ffi::{c_char, CString};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use super::assets::{
    AssetBank, CharacterId, Direction, PetSize, SPRITE_BOTTOM_MARGIN_PX, SPRITE_FRAME_SIZE,
    STAGE_HEIGHT, STAGE_WIDTH,
};
use super::autostart;
use super::behavior::{screen_walk_bounds, BehaviorState, PetBehavior, WorkArea};
use super::canvas::{PremulBgraCanvas, SpriteOrientation};
use super::focus::{draw_focus_pill, FocusPhase, FocusTimer, FocusTransition};
use super::font::{draw_heart_emote, draw_text_logical, draw_typing_sparkle, measure_text_logical};
use super::menu::{MenuAction, MenuSide, MenuView, PetMenuState};
use super::prefs::{slot_spawn_offset_logical, AppPreferences, MAX_PET_COUNT};
use super::sfx::{self, SfxKind};
use super::toy_art::{draw_toy_art, ToyKind};
use super::updater::{self, UpdateEvent, UpdateState, CURRENT_VERSION};

const DRAG_THRESHOLD_PT: f64 = 4.0;
const DOUBLE_CLICK_WINDOW_MS: u64 = 280;
const TOY_STAGE_PT: i32 = 44;
const AIM_PREVIEW_W_PT: i32 = 136;
const AIM_PREVIEW_H_PT: i32 = 76;
const TOY_GRAVITY_PT: f64 = 1650.0;
const TOY_LIFETIME_SECS: u64 = 18;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
struct MacWindowRect {
    window_id: i64,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl MacWindowRect {
    fn width(self) -> i32 {
        self.right - self.left
    }
}

extern "C" {
    fn perepet_mac_acquire_single_instance(retry_for_update: bool) -> bool;
    fn perepet_mac_release_single_instance();
    fn perepet_mac_init_and_run();
    fn perepet_mac_quit();
    fn perepet_mac_dispatch_update_event();
    fn perepet_mac_set_timer_ms(interval_ms: u32);
    fn perepet_mac_create_window(
        kind: i32,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        click_through: bool,
    ) -> i32;
    fn perepet_mac_destroy_window(win_id: i32);
    fn perepet_mac_update_pixels(
        win_id: i32,
        bgra_pixels: *const u8,
        pix_w: i32,
        pix_h: i32,
        x: f64,
        y: f64,
        logical_w: f64,
        logical_h: f64,
        bring_front: bool,
    );
    fn perepet_mac_move_window(
        win_id: i32,
        x: f64,
        y: f64,
        logical_w: f64,
        logical_h: f64,
        bring_front: bool,
    );
    fn perepet_mac_set_visible(win_id: i32, visible: bool);
    fn perepet_mac_set_key_focus(win_id: i32, focused: bool);
    fn perepet_mac_set_cursor_hand(hand: bool);
    fn perepet_mac_get_backing_scale(win_id: i32) -> f64;
    fn perepet_mac_get_work_area_for_point(
        x: f64,
        y: f64,
        out_l: *mut i32,
        out_t: *mut i32,
        out_r: *mut i32,
        out_b: *mut i32,
    );
    fn perepet_mac_get_roam_work_area(
        x: f64,
        y: f64,
        out_l: *mut i32,
        out_t: *mut i32,
        out_r: *mut i32,
        out_b: *mut i32,
    );
    fn perepet_mac_seconds_since_key_event() -> f64;
    fn perepet_mac_get_cursor(out_x: *mut f64, out_y: *mut f64);
    fn perepet_mac_enum_windows(
        exclude_pid: i32,
        out_buf: *mut MacWindowRect,
        max_count: i32,
    ) -> i32;
    fn perepet_mac_aim_start();
    fn perepet_mac_aim_stop();
    fn perepet_mac_setup_status_bar(rgba_icon: *const u8, icon_w: i32, icon_h: i32);
    fn perepet_mac_update_status_menu(
        pets_visible: bool,
        pet_count: u8,
        pet_size_idx: u8,
        autostart_enabled: bool,
        sfx_enabled: bool,
        typing_enabled: bool,
        focus_root_utf8: *const c_char,
        focus_label_utf8: *const c_char,
        update_label_utf8: *const c_char,
        update_disabled: bool,
        tooltip_utf8: *const c_char,
    );
}

fn work_area_at(x: f64, y: f64) -> WorkArea {
    let (mut l, mut t, mut r, mut b) = (0, 25, 1440, 830);
    unsafe {
        perepet_mac_get_work_area_for_point(x, y, &mut l, &mut t, &mut r, &mut b);
    }
    WorkArea {
        left: l,
        top: t,
        right: r,
        bottom: b,
    }
}

fn roam_work_area_at(x: f64, y: f64) -> WorkArea {
    let (mut l, mut t, mut r, mut b) = (0, 25, 1440, 830);
    unsafe {
        perepet_mac_get_roam_work_area(x, y, &mut l, &mut t, &mut r, &mut b);
    }
    WorkArea {
        left: l,
        top: t,
        right: r,
        bottom: b,
    }
}

fn cursor_topdown() -> (f64, f64) {
    let (mut x, mut y) = (0.0, 0.0);
    unsafe {
        perepet_mac_get_cursor(&mut x, &mut y);
    }
    (x, y)
}

fn enumerate_app_windows(own_pid: i32, wa: WorkArea) -> Vec<MacWindowRect> {
    let mut buf = [MacWindowRect::default(); 64];
    let n = unsafe { perepet_mac_enum_windows(own_pid, buf.as_mut_ptr(), buf.len() as i32) };
    let count = n.clamp(0, buf.len() as i32) as usize;
    buf[..count]
        .iter()
        .copied()
        .filter(|w| w.right > wa.left && w.left < wa.right)
        .collect()
}

fn is_occluded(higher: &[MacWindowRect], x: i32, y: i32) -> bool {
    higher
        .iter()
        .any(|w| x >= w.left && x <= w.right && y >= w.top && y <= w.bottom)
}

fn find_landing_surface(
    windows: &[MacWindowRect],
    wa: WorkArea,
    center_x: i32,
    y_min: i32,
    y_max: i32,
) -> Option<MacWindowRect> {
    let valid_top_min = wa.top + 52;
    let valid_top_max = wa.bottom - 34;
    for (idx, &w) in windows.iter().enumerate() {
        if w.top < valid_top_min || w.top > valid_top_max {
            continue;
        }
        if center_x < w.left + 20 || center_x > w.right - 20 {
            continue;
        }
        if w.top >= y_min && w.top <= y_max && !is_occluded(&windows[..idx], center_x, w.top + 4) {
            return Some(w);
        }
    }
    None
}

fn validate_perch(
    target_id: isize,
    center_x: i32,
    own_pid: i32,
    wa: WorkArea,
) -> Option<MacWindowRect> {
    let windows = enumerate_app_windows(own_pid, wa);
    let idx = windows
        .iter()
        .position(|w| w.window_id as isize == target_id)?;
    let w = windows[idx];
    if w.top < wa.top + 44 || w.top > wa.bottom - 28 || w.width() < 140 {
        return None;
    }
    if is_occluded(&windows[..idx], center_x, w.top + 4) {
        return None;
    }
    Some(w)
}

struct PendingPress {
    start_screen: (f64, f64),
    grab_offset: (f64, f64),
}

struct MacPet {
    slot: u8,
    win_id: i32,
    backing_scale: f64,
    pixels: Vec<u8>,
    behavior: PetBehavior,
    menu: PetMenuState,
    pending_press: Option<PendingPress>,
    is_dragging: bool,
    drag_last_sample: Option<(f64, f64, Instant)>,
    drag_vel: (f64, f64),
    last_click_at: Option<Instant>,
    pending_single_click: Option<Instant>,
}

impl MacPet {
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
        bring_front: bool,
    ) {
        let now = Instant::now();
        let s = self.backing_scale.clamp(1.0, 4.0);
        let pw = (STAGE_WIDTH as f64 * s).round() as i32;
        let ph = (STAGE_HEIGHT as f64 * s).round() as i32;
        let needed = (pw as usize) * (ph as usize) * 4;
        if self.pixels.len() != needed {
            self.pixels.resize(needed, 0);
        }

        let total_scale = pet_size.scale() * s;
        let anchor_x = pw / 2;
        let typing_bob_phys = (self.behavior.typing_bob_y_logical(now) * s).round() as i32;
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

        let character = self.behavior.character;
        let anim = self.behavior.anim;
        let frame_idx = self.behavior.frame_index;
        let overlay_idx = self.behavior.overlay_frame;
        let _ = assets.sprites(character);

        let mut canvas = PremulBgraCanvas {
            width: pw,
            height: ph,
            dpi_scale: s,
            pixels: &mut self.pixels,
        };
        canvas.clear();

        // 1. Pet sprite (upright or rotated 90° wall-crawling!) + Sleep Zzz overlay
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

        // 2. Floating pixel-art heart emote / typing sparkle
        if let Some(progress) = self.behavior.heart_emote_progress(now) {
            let sway = ((progress * std::f64::consts::TAU).sin() * 3.0 * s).round() as i32;
            let base_y = (dst_y as f64 + 12.0 * total_scale) - (18.0 * s * progress);
            let cy = (base_y.round() as i32).max((10.0 * s).round() as i32);
            let unit_phys = (1.5 * s).round().max(2.0) as i32;
            draw_heart_emote(&mut canvas, anchor_x + sway, cy, unit_phys);
        } else if let Some(progress) = self.behavior.typing_sparkle_progress(now) {
            let sway = ((progress * std::f64::consts::PI).sin() * 5.0 * s).round() as i32;
            let base_y = (dst_y as f64 + 16.0 * total_scale) - (14.0 * s * progress);
            let cy = (base_y.round() as i32).max((8.0 * s).round() as i32);
            let unit_phys = (1.2 * s).round().max(2.0) as i32;
            draw_typing_sparkle(&mut canvas, anchor_x + sway, cy, unit_phys);
        }

        // 2b. Pomodoro countdown pill cleanly above primary pet
        if self.slot == 1 && !self.menu.open {
            if let Some((ref label, is_break)) = focus_badge {
                let top_y_logical = ((dst_y as f64 + 10.0 * total_scale) / s - 16.0).max(4.0);
                draw_focus_pill(
                    &mut canvas,
                    STAGE_WIDTH as f64 * 0.5,
                    top_y_logical,
                    label,
                    *is_break,
                );
            }
        }

        // 3. Right-click popup menu + hover tooltip
        if self.menu.open {
            self.menu.render(
                &mut canvas,
                assets,
                character,
                pet_count,
                pet_size,
                sfx_enabled,
                typing_enabled,
                focus_badge.map(|(t, _)| t.as_str()),
                focus_work_mins,
                focus_streak,
                autostart_enabled,
                update_state,
            );
        }

        unsafe {
            perepet_mac_update_pixels(
                self.win_id,
                self.pixels.as_ptr(),
                pw,
                ph,
                self.behavior.pos_x,
                self.behavior.pos_y,
                STAGE_WIDTH as f64,
                STAGE_HEIGHT as f64,
                bring_front,
            );
        }
    }

    fn move_only(&self, bring_front: bool) {
        unsafe {
            perepet_mac_move_window(
                self.win_id,
                self.behavior.pos_x,
                self.behavior.pos_y,
                STAGE_WIDTH as f64,
                STAGE_HEIGHT as f64,
                bring_front,
            );
        }
    }
}

struct MacAimSession {
    kind: ToyKind,
    preview_win_id: i32,
    backing_scale: f64,
    pixels: Vec<u8>,
    cursor: (f64, f64),
    press: Option<(f64, f64)>,
}

impl MacAimSession {
    fn spawn(kind: ToyKind, cursor: (f64, f64)) -> Self {
        unsafe {
            perepet_mac_aim_start();
        }
        let preview_win_id = unsafe {
            perepet_mac_create_window(
                2,
                cursor.0 - AIM_PREVIEW_W_PT as f64 * 0.5,
                cursor.1 - 26.0,
                AIM_PREVIEW_W_PT as f64,
                AIM_PREVIEW_H_PT as f64,
                true,
            )
        };
        let backing_scale = unsafe { perepet_mac_get_backing_scale(preview_win_id) }.clamp(1.0, 4.0);
        let mut s = Self {
            kind,
            preview_win_id,
            backing_scale,
            pixels: Vec::new(),
            cursor,
            press: None,
        };
        s.render_and_position();
        unsafe {
            perepet_mac_set_visible(preview_win_id, true);
        }
        s
    }

    fn render_and_position(&mut self) {
        let s = self.backing_scale;
        let pw = (AIM_PREVIEW_W_PT as f64 * s).round() as i32;
        let ph = (AIM_PREVIEW_H_PT as f64 * s).round() as i32;
        let needed = (pw as usize) * (ph as usize) * 4;
        if self.pixels.len() != needed {
            self.pixels.resize(needed, 0);
        }

        let mut canvas = PremulBgraCanvas {
            width: pw,
            height: ph,
            dpi_scale: s,
            pixels: &mut self.pixels,
        };
        canvas.clear();

        let center_x = AIM_PREVIEW_W_PT as f64 * 0.5;
        let item_cy = 26.0;

        if let Some((px, py)) = self.press {
            let dx = self.cursor.0 - px;
            let dy = self.cursor.1 - py;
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

        draw_toy_art(&mut canvas, self.kind, center_x - 12.0, item_cy - 12.0, 2.0);

        let hint = if self.press.is_some() {
            "RELEASE TO THROW"
        } else {
            "CLICK/DRAG (ESC)"
        };
        let (tw, th) = measure_text_logical(hint, 1.0);
        let pill_w = tw + 10.0;
        let pill_h = th + 6.0;
        let pill_x = (AIM_PREVIEW_W_PT as f64 - pill_w) * 0.5;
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
        draw_text_logical(&mut canvas, hint, pill_x + 5.0, pill_y + 3.0, 1.0, (0xFF, 0xF6, 0xE5));

        unsafe {
            perepet_mac_update_pixels(
                self.preview_win_id,
                self.pixels.as_ptr(),
                pw,
                ph,
                self.cursor.0 - center_x,
                self.cursor.1 - item_cy,
                AIM_PREVIEW_W_PT as f64,
                AIM_PREVIEW_H_PT as f64,
                true,
            );
        }
    }
}

impl Drop for MacAimSession {
    fn drop(&mut self) {
        unsafe {
            perepet_mac_destroy_window(self.preview_win_id);
            perepet_mac_aim_stop();
        }
    }
}

struct MacToy {
    win_id: i32,
    pos_x: f64,
    pos_y: f64,
    vel_x: f64,
    vel_y: f64,
    bounces: u8,
    grounded: bool,
    perch_hwnd: Option<isize>,
    perch_bounds: Option<(i32, i32)>,
    perch_last_origin: Option<(i32, i32)>,
    expires_at: Instant,
}

impl MacToy {
    fn spawn(kind: ToyKind, wa: WorkArea, start_cx: f64, start_cy: f64, vel_x: f64, vel_y: f64) -> Self {
        let min_x = wa.left as f64 + 12.0;
        let max_x = ((wa.right - TOY_STAGE_PT) as f64 - 12.0).max(min_x);
        let floor_y = (wa.bottom - TOY_STAGE_PT) as f64;
        let pos_x = (start_cx - TOY_STAGE_PT as f64 * 0.5).clamp(min_x, max_x);
        let pos_y = (start_cy - TOY_STAGE_PT as f64 * 0.5).clamp(wa.top as f64, floor_y);

        let win_id = unsafe {
            perepet_mac_create_window(1, pos_x, pos_y, TOY_STAGE_PT as f64, TOY_STAGE_PT as f64, true)
        };
        let scale = unsafe { perepet_mac_get_backing_scale(win_id) }.clamp(1.0, 4.0);
        let pw = (TOY_STAGE_PT as f64 * scale).round() as i32;
        let ph = pw;
        let mut pixels = vec![0u8; (pw as usize) * (ph as usize) * 4];
        {
            let mut canvas = PremulBgraCanvas {
                width: pw,
                height: ph,
                dpi_scale: scale,
                pixels: &mut pixels,
            };
            let unit = 2.0;
            let ox = (TOY_STAGE_PT as f64 - 12.0 * unit) * 0.5;
            let oy = TOY_STAGE_PT as f64 - 12.0 * unit;
            draw_toy_art(&mut canvas, kind, ox, oy, unit);
        }
        unsafe {
            perepet_mac_update_pixels(
                win_id,
                pixels.as_ptr(),
                pw,
                ph,
                pos_x,
                pos_y,
                TOY_STAGE_PT as f64,
                TOY_STAGE_PT as f64,
                true,
            );
            perepet_mac_set_visible(win_id, true);
        }

        Self {
            win_id,
            pos_x,
            pos_y,
            vel_x,
            vel_y,
            bounces: 0,
            grounded: false,
            perch_hwnd: None,
            perch_bounds: None,
            perch_last_origin: None,
            expires_at: Instant::now() + Duration::from_secs(TOY_LIFETIME_SECS),
        }
    }

    fn center_x(&self) -> f64 {
        self.pos_x + TOY_STAGE_PT as f64 * 0.5
    }

    fn follow_perch_move(&mut self, surf_left: i32, surf_top: i32, surf_right: i32) {
        let Some((prev_left, prev_top)) = self.perch_last_origin else {
            return;
        };
        let dx = surf_left - prev_left;
        let dy = surf_top - prev_top;
        self.perch_bounds = Some((surf_left, surf_right));
        self.perch_last_origin = Some((surf_left, surf_top));
        if dx != 0 || dy != 0 {
            let min_x = (surf_left + 8 - TOY_STAGE_PT / 2) as f64;
            let max_x = ((surf_right - 8 - TOY_STAGE_PT / 2) as f64).max(min_x);
            self.pos_x = (self.pos_x + dx as f64).clamp(min_x, max_x);
            self.pos_y = (surf_top - TOY_STAGE_PT) as f64;
            unsafe {
                perepet_mac_move_window(
                    self.win_id,
                    self.pos_x,
                    self.pos_y,
                    TOY_STAGE_PT as f64,
                    TOY_STAGE_PT as f64,
                    true,
                );
            }
        }
    }

    fn detach_perch_and_fall(&mut self) {
        self.perch_hwnd = None;
        self.perch_bounds = None;
        self.perch_last_origin = None;
        self.grounded = false;
        self.bounces = 1;
        self.vel_y = 90.0;
    }

    fn tick(&mut self, dt_sec: f64, wa: WorkArea, own_pid: i32) {
        if self.grounded {
            return;
        }
        let dt = dt_sec.clamp(0.0, 0.05);
        let floor_y = (wa.bottom - TOY_STAGE_PT) as f64;
        let min_x = wa.left as f64 + 12.0;
        let max_x = ((wa.right - TOY_STAGE_PT) as f64 - 12.0).max(min_x);

        let prev_bottom = self.pos_y.round() as i32 + TOY_STAGE_PT;
        self.vel_y += TOY_GRAVITY_PT * dt;
        self.pos_x += self.vel_x * dt;
        self.pos_y += self.vel_y * dt;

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

        let mut hit_surface = false;
        if self.vel_y > 0.0 {
            let new_bottom = self.pos_y.round() as i32 + TOY_STAGE_PT;
            let toy_cx = self.center_x().round() as i32;
            let windows = enumerate_app_windows(own_pid, wa);
            if let Some(surf) = find_landing_surface(&windows, wa, toy_cx, prev_bottom - 3, new_bottom + 3) {
                self.pos_y = (surf.top - TOY_STAGE_PT) as f64;
                hit_surface = true;
                if self.bounces < 2 && self.vel_y.abs() > 140.0 {
                    self.vel_y = -self.vel_y * 0.48;
                    self.vel_x *= 0.62;
                    self.bounces += 1;
                } else {
                    let w_min_x = (surf.left + 8 - TOY_STAGE_PT / 2) as f64;
                    let w_max_x = ((surf.right - 8 - TOY_STAGE_PT / 2) as f64).max(w_min_x);
                    self.pos_x = self.pos_x.clamp(w_min_x, w_max_x);
                    self.vel_x = 0.0;
                    self.vel_y = 0.0;
                    self.grounded = true;
                    self.perch_hwnd = Some(surf.window_id as isize);
                    self.perch_bounds = Some((surf.left, surf.right));
                    self.perch_last_origin = Some((surf.left, surf.top));
                }
            }
        }

        if !hit_surface && self.pos_y >= floor_y {
            self.pos_y = floor_y;
            if self.bounces < 2 && self.vel_y.abs() > 140.0 {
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
            perepet_mac_move_window(
                self.win_id,
                self.pos_x,
                self.pos_y,
                TOY_STAGE_PT as f64,
                TOY_STAGE_PT as f64,
                true,
            );
        }
    }
}

impl Drop for MacToy {
    fn drop(&mut self) {
        unsafe {
            perepet_mac_destroy_window(self.win_id);
        }
    }
}

struct MacAppState {
    own_pid: i32,
    assets: AssetBank,
    prefs: AppPreferences,
    pets: Vec<MacPet>,
    pets_visible: bool,
    autostart_enabled: bool,
    update_state: UpdateState,
    update_status_clear_at: Option<Instant>,
    update_tx: Sender<UpdateEvent>,
    update_rx: Receiver<UpdateEvent>,
    active_toy: Option<MacToy>,
    aim_session: Option<MacAimSession>,
    focus: FocusTimer,
    last_perch_check: Instant,
    last_curiosity_check: Instant,
    last_tick: Instant,
    timer_ms: u32,
}

impl MacAppState {
    fn new() -> Self {
        let (update_tx, update_rx) = mpsc::channel();
        let now = Instant::now();
        Self {
            own_pid: std::process::id() as i32,
            assets: AssetBank::new(),
            prefs: AppPreferences::load(),
            pets: Vec::with_capacity(3),
            pets_visible: true,
            autostart_enabled: autostart::is_enabled(),
            update_state: UpdateState::Idle,
            update_status_clear_at: None,
            update_tx,
            update_rx,
            active_toy: None,
            aim_session: None,
            focus: FocusTimer::default(),
            last_perch_check: now,
            last_curiosity_check: now,
            last_tick: now,
            timer_ms: 0,
        }
    }

    fn pet_index_by_id(&self, win_id: i32) -> Option<usize> {
        self.pets.iter().position(|p| p.win_id == win_id)
    }

    fn today_focus_streak(&self) -> u32 {
        let today = sfx::local_date_string();
        self.prefs.today_focus_streak(&today)
    }

    fn render_pet(&mut self, idx: usize, bring_front: bool) {
        let count = self.prefs.pet_count;
        let size = self.prefs.pet_size;
        let sfx_on = self.prefs.sfx_enabled;
        let typing_on = self.prefs.typing_buddy_enabled;
        let badge = self.focus.badge_text(Instant::now());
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
            bring_front,
        );
    }

    fn redraw_open_menus(&mut self) {
        for i in 0..self.pets.len() {
            if self.pets[i].menu.open {
                self.render_pet(i, false);
            }
        }
    }

    fn sync_focus_mode(&mut self) {
        let working = self.focus.is_working();
        for i in 0..self.pets.len() {
            let _ = self.pets[i].behavior.set_focus_working(working);
        }
        for i in 0..self.pets.len() {
            self.render_pet(i, false);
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

    fn call_all_pets(&mut self, anchor_center_x: f64) {
        self.set_pets_visible(true);
        sfx::play(SfxKind::Whistle, self.prefs.sfx_enabled);
        for i in 0..self.pets.len() {
            if self.pets[i].menu.open {
                self.pets[i].menu.close();
                self.pets[i].behavior.set_menu_open(false);
                unsafe {
                    perepet_mac_set_key_focus(self.pets[i].win_id, false);
                }
            }
            let cx = self.pets[i].behavior.pos_x + STAGE_WIDTH as f64 * 0.5;
            let cy = self.pets[i].behavior.pos_y + STAGE_HEIGHT as f64 * 0.5;
            let wa = roam_work_area_at(cx, cy);
            let tier = ((i + 1) / 2) as f64;
            let sign = if i % 2 == 0 { -1.0 } else { 1.0 };
            let crowd_offset = if i == 0 { 0.0 } else { sign * tier * 42.0 };
            let target_x = anchor_center_x - STAGE_WIDTH as f64 * 0.5 + crowd_offset;
            let size = self.prefs.pet_size;
            if self.pets[i]
                .behavior
                .start_rally_to(target_x, wa, STAGE_WIDTH, size, 1.0)
            {
                self.render_pet(i, false);
            }
        }
        self.update_timer_cadence();
    }

    fn prune_unused_assets(&mut self) {
        let active: Vec<CharacterId> = self.pets.iter().map(|p| p.behavior.character).collect();
        self.assets.retain_only(&active);
    }

    fn spawn_slot(&mut self, slot: u8, drop_in: bool) {
        if self.pets.iter().any(|p| p.slot == slot) {
            return;
        }
        let wa = work_area_at(100.0, 100.0);
        let centered_x = wa.left + (wa.width() - STAGE_WIDTH) / 2;
        let (min_x, max_x) = screen_walk_bounds(wa, STAGE_WIDTH, self.prefs.pet_size, 1.0);
        let floor_y = (wa.bottom - STAGE_HEIGHT).max(wa.top);
        let offset = slot_spawn_offset_logical(slot).round() as i32;
        let target_x =
            (centered_x + offset).clamp(min_x.round() as i32, max_x.round() as i32);
        let drop_height = 110 + ((slot.saturating_sub(1) % 4) as i32) * 26;
        let target_y = if drop_in && slot > 1 {
            (floor_y - drop_height).clamp(wa.top, floor_y)
        } else {
            floor_y
        };

        let win_id = unsafe {
            perepet_mac_create_window(
                0,
                target_x as f64,
                target_y as f64,
                STAGE_WIDTH as f64,
                STAGE_HEIGHT as f64,
                false,
            )
        };
        let backing_scale = unsafe { perepet_mac_get_backing_scale(win_id) }.clamp(1.0, 4.0);

        let character = self.prefs.character_for_slot(slot);
        let direction = if slot % 2 == 0 {
            Direction::Left
        } else {
            Direction::Right
        };
        let mut behavior = PetBehavior::new(character, direction, target_x, target_y);
        behavior.focus_working = self.focus.is_working();
        if drop_in && slot > 1 {
            behavior.start_drop_if_airborne(wa, STAGE_HEIGHT, 1.0);
        }

        let pet = MacPet {
            slot,
            win_id,
            backing_scale,
            pixels: Vec::new(),
            behavior,
            menu: PetMenuState::default(),
            pending_press: None,
            is_dragging: false,
            drag_last_sample: None,
            drag_vel: (0.0, 0.0),
            last_click_at: None,
            pending_single_click: None,
        };
        self.pets.push(pet);
        let idx = self.pets.len() - 1;
        self.render_pet(idx, self.pets_visible);
        unsafe {
            perepet_mac_set_visible(win_id, self.pets_visible);
        }
        self.prune_unused_assets();
        self.update_timer_cadence();
    }

    fn apply_pet_count(&mut self, desired: u8) {
        let count = desired.clamp(1, MAX_PET_COUNT);
        self.prefs.pet_count = count;
        self.prefs.save();

        let to_destroy: Vec<i32> = self
            .pets
            .iter()
            .filter(|p| p.slot > count)
            .map(|p| p.win_id)
            .collect();
        self.pets.retain(|p| p.slot <= count);
        for id in to_destroy {
            unsafe {
                perepet_mac_destroy_window(id);
            }
        }
        for slot in 2..=count {
            self.spawn_slot(slot, true);
        }
        self.prune_unused_assets();
        self.redraw_open_menus();
        for i in 0..self.pets.len() {
            if self.pets[i].menu.open {
                self.render_pet(i, true);
                unsafe {
                    perepet_mac_set_key_focus(self.pets[i].win_id, true);
                }
            }
        }
        self.update_timer_cadence();
    }

    fn apply_pet_size(&mut self, size: PetSize) {
        if self.prefs.pet_size == size {
            return;
        }
        self.prefs.pet_size = size;
        self.prefs.save();
        for i in 0..self.pets.len() {
            self.render_pet(i, false);
        }
    }

    fn set_pets_visible(&mut self, visible: bool) {
        if self.pets_visible == visible {
            return;
        }
        self.pets_visible = visible;
        self.last_tick = Instant::now();
        if !visible {
            self.aim_session = None;
            self.active_toy = None;
        }
        for i in 0..self.pets.len() {
            if !visible {
                self.pets[i].behavior.stop_chasing_to_idle();
                if self.pets[i].menu.close() {
                    self.pets[i].behavior.set_menu_open(false);
                    unsafe {
                        perepet_mac_set_key_focus(self.pets[i].win_id, false);
                    }
                }
            } else {
                self.render_pet(i, true);
            }
            unsafe {
                perepet_mac_set_visible(self.pets[i].win_id, visible);
            }
        }
        self.update_timer_cadence();
    }

    fn reset_positions(&mut self) {
        self.set_pets_visible(true);
        self.active_toy = None;
        let wa = work_area_at(100.0, 100.0);
        for i in 0..self.pets.len() {
            let slot = self.pets[i].slot;
            let size = self.prefs.pet_size;
            let centered_x = wa.left + (wa.width() - STAGE_WIDTH) / 2;
            let (min_x, max_x) = screen_walk_bounds(wa, STAGE_WIDTH, size, 1.0);
            let floor_y = (wa.bottom - STAGE_HEIGHT).max(wa.top);
            let offset = slot_spawn_offset_logical(slot).round() as i32;
            let tx = (centered_x + offset).clamp(min_x.round() as i32, max_x.round() as i32);
            self.pets[i].behavior.set_position(tx, floor_y);
            self.pets[i]
                .behavior
                .handle_drag_end(wa, STAGE_WIDTH, STAGE_HEIGHT, size, 1.0, 0.0, 0.0);
            self.render_pet(i, true);
        }
        self.update_timer_cadence();
    }

    fn start_aim(&mut self, kind: ToyKind) {
        self.set_pets_visible(true);
        self.aim_session = None;
        let cur = cursor_topdown();
        self.aim_session = Some(MacAimSession::spawn(kind, cur));
    }

    fn trigger_update_check(&mut self, silent: bool) {
        if matches!(
            self.update_state,
            UpdateState::Checking | UpdateState::Downloading
        ) {
            return;
        }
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
                perepet_mac_dispatch_update_event();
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
        self.update_state = UpdateState::Downloading;
        self.update_status_clear_at = None;
        self.redraw_open_menus();
        self.sync_status_menu();

        let tx = self.update_tx.clone();
        thread::spawn(move || {
            let res = updater::download_and_verify_update(&download_url, &sha256);
            let _ = tx.send(UpdateEvent::DownloadReady(res));
            unsafe {
                perepet_mac_dispatch_update_event();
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

    fn sync_status_menu(&mut self) {
        self.autostart_enabled = autostart::is_enabled();
        let size_idx = match self.prefs.pet_size {
            PetSize::ExtraSmall => 0,
            PetSize::Small => 1,
            PetSize::Medium => 2,
            PetSize::Large => 3,
        };
        let (upd_label, upd_disabled, tip) = match &self.update_state {
            UpdateState::Available { version, .. } => (
                format!("Update to v{version} (1-Click)"),
                false,
                format!("Perepet - Update v{version} ready!"),
            ),
            UpdateState::Checking => (
                "Checking for Updates...".to_string(),
                true,
                "Perepet".to_string(),
            ),
            UpdateState::Downloading => (
                "Downloading Update...".to_string(),
                true,
                "Perepet - Downloading update...".to_string(),
            ),
            UpdateState::UpToDate => (
                format!("Up to Date (v{CURRENT_VERSION})"),
                false,
                "Perepet".to_string(),
            ),
            UpdateState::Failed(_) => (
                "Update Check Failed — Retry".to_string(),
                false,
                "Perepet".to_string(),
            ),
            UpdateState::Idle => (
                format!("Check for Updates (v{CURRENT_VERSION})"),
                false,
                "Perepet".to_string(),
            ),
        };
        let now = Instant::now();
        let streak = self.today_focus_streak();
        let focus_root = format!("Focus Timer (Today: {streak})");
        let focus_lbl = match self.focus.phase {
            FocusPhase::Working => format!("Focus Active ({})", self.focus.format_mm_ss(now)),
            FocusPhase::Break => format!("Break Time ({})", self.focus.format_mm_ss(now)),
            FocusPhase::Off => "Start 25m Focus".to_string(),
        };
        let c_focus_root = CString::new(focus_root).unwrap_or_default();
        let c_focus = CString::new(focus_lbl).unwrap_or_default();
        let c_lbl = CString::new(upd_label).unwrap_or_default();
        let c_tip = CString::new(tip).unwrap_or_default();
        unsafe {
            perepet_mac_update_status_menu(
                self.pets_visible,
                self.prefs.pet_count,
                size_idx,
                self.autostart_enabled,
                self.prefs.sfx_enabled,
                self.prefs.typing_buddy_enabled,
                c_focus_root.as_ptr(),
                c_focus.as_ptr(),
                c_lbl.as_ptr(),
                upd_disabled,
                c_tip.as_ptr(),
            );
        }
    }

    fn update_timer_cadence(&mut self) {
        let target_ms = if !self.pets_visible {
            0
        } else if self.active_toy.is_some()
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

        if target_ms != self.timer_ms {
            self.timer_ms = target_ms;
            unsafe {
                perepet_mac_set_timer_ms(target_ms);
            }
        }
    }

    fn finish_pet_drag(&mut self, idx: usize) {
        let (vx, vy) = self.pets[idx].drag_vel;
        self.pets[idx].drag_last_sample = None;
        self.pets[idx].drag_vel = (0.0, 0.0);

        let cx = self.pets[idx].behavior.pos_x + STAGE_WIDTH as f64 * 0.5;
        let cy = self.pets[idx].behavior.pos_y + STAGE_HEIGHT as f64 * 0.5;
        let wa = work_area_at(cx, cy);
        let roam_wa = roam_work_area_at(cx, cy);
        let pet_cx = cx.round() as i32;
        let foot_y = self.pets[idx].behavior.pos_y.round() as i32 + STAGE_HEIGHT;
        let is_strong_fling = vx.abs() > 140.0 || vy < -120.0;

        if !is_strong_fling {
            let windows = enumerate_app_windows(self.own_pid, wa);
            if let Some(surf) = find_landing_surface(&windows, wa, pet_cx, foot_y - 26, foot_y + 22)
            {
                self.pets[idx].behavior.attach_perch(
                    surf.window_id as isize,
                    surf.left,
                    surf.top,
                    surf.right,
                    STAGE_WIDTH,
                    STAGE_HEIGHT,
                    1.0,
                );
                self.render_pet(idx, true);
                self.update_timer_cadence();
                return;
            }
        }
        let size = self.prefs.pet_size;
        self.pets[idx]
            .behavior
            .handle_drag_end(roam_wa, STAGE_WIDTH, STAGE_HEIGHT, size, 1.0, vx, vy);
        self.render_pet(idx, true);
        self.update_timer_cadence();
    }

    fn tick_all(&mut self) {
        if !self.pets_visible {
            return;
        }
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f64();
        self.last_tick = now;

        if let Some(clear_at) = self.update_status_clear_at {
            if now >= clear_at {
                self.update_status_clear_at = None;
                if matches!(
                    self.update_state,
                    UpdateState::UpToDate | UpdateState::Failed(_)
                ) {
                    self.update_state = UpdateState::Idle;
                    self.redraw_open_menus();
                }
            }
        }

        // 0. Pomodoro / Focus Timer tick
        let (focus_sec_changed, focus_transition) = self.focus.tick(now);
        match focus_transition {
            FocusTransition::WorkCompletedStartBreak => {
                let today = sfx::local_date_string();
                let _ = self.prefs.record_focus_completed(&today);
                sfx::play(SfxKind::FocusDone, self.prefs.sfx_enabled);
                for i in 0..self.pets.len() {
                    self.pets[i].behavior.celebrate_focus_break();
                    self.render_pet(i, false);
                }
            }
            FocusTransition::BreakCompleted => {
                sfx::play(SfxKind::Greet, self.prefs.sfx_enabled);
                self.sync_focus_mode();
            }
            FocusTransition::None if focus_sec_changed => {
                for i in 0..self.pets.len() {
                    if self.pets[i].slot == 1 || self.pets[i].menu.open {
                        self.render_pet(i, false);
                    }
                }
            }
            FocusTransition::None => {}
        }

        let sfx_on = self.prefs.sfx_enabled;
        let own_pid = self.own_pid;
        let toy_perched = self
            .active_toy
            .as_ref()
            .map_or(false, |t| t.perch_hwnd.is_some());
        let should_check_perch = (toy_perched
            || self.pets.iter().any(|p| p.behavior.perch_hwnd.is_some()))
            && now.duration_since(self.last_perch_check) >= Duration::from_millis(55);

        if should_check_perch {
            self.last_perch_check = now;
            for i in 0..self.pets.len() {
                let Some(target_id) = self.pets[i].behavior.perch_hwnd else {
                    continue;
                };
                let cx = self.pets[i].behavior.pos_x + STAGE_WIDTH as f64 * 0.5;
                let cy = self.pets[i].behavior.pos_y + STAGE_HEIGHT as f64 * 0.5;
                let wa = work_area_at(cx, cy);
                if let Some(surf) = validate_perch(target_id, cx.round() as i32, own_pid, wa) {
                    if self.pets[i].behavior.follow_perch_move(
                        surf.left,
                        surf.top,
                        surf.right,
                        STAGE_WIDTH,
                        STAGE_HEIGHT,
                        1.0,
                    ) {
                        self.pets[i].move_only(true);
                    }
                } else {
                    self.pets[i].behavior.detach_perch_and_fall(1.0);
                    self.render_pet(i, false);
                }
            }

            if let Some(ref mut toy) = self.active_toy {
                if let Some(target_id) = toy.perch_hwnd {
                    let wa = work_area_at(toy.center_x(), toy.pos_y + TOY_STAGE_PT as f64 * 0.5);
                    if let Some(surf) =
                        validate_perch(target_id, toy.center_x().round() as i32, own_pid, wa)
                    {
                        toy.follow_perch_move(surf.left, surf.top, surf.right);
                    } else {
                        toy.detach_perch_and_fall();
                    }
                }
            }
        }

        let mut cursor_opt: Option<(f64, f64)> = None;
        let mut user_is_typing = false;
        if now.duration_since(self.last_curiosity_check) >= Duration::from_millis(180) {
            self.last_curiosity_check = now;
            cursor_opt = Some(cursor_topdown());
            if self.prefs.typing_buddy_enabled {
                let secs = unsafe { perepet_mac_seconds_since_key_event() };
                if secs >= 0.0 && secs < 0.35 {
                    user_is_typing = true;
                }
            }
        }

        // Individual pet ticks + mouse curiosity + typing buddy + parade + landing
        let mut parade_leaders: Vec<(usize, f64, Direction, f64)> = Vec::new();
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
            if let Some((mx, my)) = cursor_opt {
                if self.pets[i]
                    .behavior
                    .observe_cursor(mx, my, STAGE_WIDTH, STAGE_HEIGHT, 1.0, now)
                {
                    redraw = true;
                }
            }
            if user_is_typing && self.pets[i].behavior.on_user_typing(now) {
                redraw = true;
            }
            let cx = self.pets[i].behavior.pos_x + STAGE_WIDTH as f64 * 0.5;
            let cy = self.pets[i].behavior.pos_y + STAGE_HEIGHT as f64 * 0.5;
            let single_wa = work_area_at(cx, cy);
            let roam_wa = roam_work_area_at(cx, cy);
            let size = self.prefs.pet_size;
            let outcome = self.pets[i].behavior.tick(
                now,
                dt,
                &mut self.assets,
                roam_wa,
                STAGE_WIDTH,
                STAGE_HEIGHT,
                size,
                1.0,
            );

            if outcome.bounced {
                sfx::play(SfxKind::Bounce, sfx_on);
            }
            if outcome.started_walk && self.pets.len() >= 2 && self.active_toy.is_none() {
                parade_leaders.push((
                    i,
                    self.pets[i].behavior.pos_x,
                    self.pets[i].behavior.direction,
                    self.pets[i].behavior.walk_target_x,
                ));
            }

            let mut landed = false;
            if let Some(prev_foot_y) = outcome.falling_prev_foot_y {
                if self.pets[i].behavior.state == BehaviorState::Falling {
                    let new_foot_y = self.pets[i].behavior.pos_y.round() as i32 + STAGE_HEIGHT;
                    let pet_cx =
                        (self.pets[i].behavior.pos_x + STAGE_WIDTH as f64 * 0.5).round() as i32;
                    let windows = enumerate_app_windows(own_pid, single_wa);
                    if let Some(surf) = find_landing_surface(
                        &windows,
                        single_wa,
                        pet_cx,
                        prev_foot_y - 2,
                        new_foot_y + 2,
                    ) {
                        self.pets[i].behavior.attach_perch(
                            surf.window_id as isize,
                            surf.left,
                            surf.top,
                            surf.right,
                            STAGE_WIDTH,
                            STAGE_HEIGHT,
                            1.0,
                        );
                        landed = true;
                        redraw = true;
                    }
                }
            }

            if redraw || outcome.redraw {
                self.render_pet(i, landed);
            } else if outcome.moved {
                self.pets[i].move_only(false);
            }
        }

        // Cozy Follow-the-Leader Parade
        for (leader_idx, leader_x, leader_dir, leader_target_x) in parade_leaders {
            let mut joined = 0usize;
            for j in 0..self.pets.len() {
                if j == leader_idx || joined >= 3 {
                    continue;
                }
                if (self.pets[j].behavior.pos_x - leader_x).abs() > 260.0 {
                    continue;
                }
                if fastrand::f64() < 0.34 {
                    let cx = self.pets[j].behavior.pos_x + STAGE_WIDTH as f64 * 0.5;
                    let cy = self.pets[j].behavior.pos_y + STAGE_HEIGHT as f64 * 0.5;
                    let roam_wa = roam_work_area_at(cx, cy);
                    let trail = (joined as f64 + 1.0) * 54.0;
                    let size = self.prefs.pet_size;
                    if self.pets[j].behavior.join_parade_walk(
                        leader_target_x,
                        leader_dir,
                        trail,
                        roam_wa,
                        STAGE_WIDTH,
                        size,
                        1.0,
                    ) {
                        self.render_pet(j, false);
                        joined += 1;
                    }
                }
            }
        }

        // Toy physics & chase
        let mut toy_expired = false;
        let mut toy_snap: Option<(f64, bool, bool, Option<isize>)> = None;
        if let Some(ref mut toy) = self.active_toy {
            let wa = work_area_at(toy.center_x(), toy.pos_y + TOY_STAGE_PT as f64 * 0.5);
            toy.tick(dt, wa, own_pid);
            if now >= toy.expires_at {
                toy_expired = true;
            } else {
                let dist_floor = wa.bottom as f64 - (toy.pos_y + TOY_STAGE_PT as f64);
                let near_floor = toy.grounded || dist_floor <= 90.0;
                toy_snap = Some((toy.center_x(), toy.grounded, near_floor, toy.perch_hwnd));
            }
        }

        if toy_expired {
            self.active_toy = None;
            for i in 0..self.pets.len() {
                if self.pets[i].behavior.state == BehaviorState::Chasing {
                    self.pets[i].behavior.stop_chasing_to_idle();
                    self.render_pet(i, false);
                }
            }
        } else if let Some((toy_cx, toy_grounded, near_floor, toy_perch_hwnd)) = toy_snap {
            if toy_grounded
                && toy_perch_hwnd.is_none()
                && !self.pets.is_empty()
                && self.pets.iter().all(|p| p.behavior.perch_hwnd.is_some())
            {
                for i in 0..self.pets.len() {
                    self.pets[i].behavior.detach_perch_and_fall(1.0);
                    self.render_pet(i, false);
                }
            }

            if toy_grounded || (toy_perch_hwnd.is_none() && near_floor) {
                let mut winner: Option<(usize, f64)> = None;
                for i in 0..self.pets.len() {
                    if !self.pets[i].behavior.can_chase_surface(toy_perch_hwnd) {
                        if self.pets[i].behavior.state == BehaviorState::Chasing {
                            self.pets[i].behavior.stop_chasing_to_idle();
                            self.render_pet(i, false);
                        }
                        continue;
                    }
                    let pw = STAGE_WIDTH as f64;
                    let mut target_x = toy_cx - pw * 0.5;
                    if let Some((pl, pr)) = self.pets[i].behavior.perch_bounds {
                        let lo = (pl as f64 + 10.0) - pw * 0.5;
                        let hi = ((pr as f64 - 10.0) - pw * 0.5).max(lo);
                        target_x = target_x.clamp(lo, hi);
                    }
                    if self.pets[i].behavior.set_chase_target(target_x) {
                        self.render_pet(i, false);
                    }
                    if toy_grounded {
                        let pet_cx = self.pets[i].behavior.pos_x + pw * 0.5;
                        let dist = (pet_cx - toy_cx).abs();
                        if dist <= 28.0 && winner.map_or(true, |(_, b)| dist < b) {
                            winner = Some((i, dist));
                        }
                    }
                }
                if let Some((winner_idx, _)) = winner {
                    self.active_toy = None;
                    sfx::play(SfxKind::Catch, sfx_on);
                    for i in 0..self.pets.len() {
                        if i == winner_idx {
                            self.pets[i].behavior.finish_chase_catch(true);
                            self.render_pet(i, false);
                        } else if self.pets[i].behavior.state == BehaviorState::Chasing {
                            self.pets[i].behavior.finish_chase_catch(false);
                            self.render_pet(i, false);
                        }
                    }
                }
            }
        }

        // Inter-pet social heart greetings
        if self.pets.len() >= 2 && self.active_toy.is_none() {
            let mut greet_pair: Option<(usize, usize)> = None;
            'scan: for i in 0..self.pets.len() {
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
                    if (self.pets[i].behavior.pos_y - self.pets[j].behavior.pos_y).abs() > 16.0 {
                        continue;
                    }
                    let cx_i = self.pets[i].behavior.pos_x + STAGE_WIDTH as f64 * 0.5;
                    let cx_j = self.pets[j].behavior.pos_x + STAGE_WIDTH as f64 * 0.5;
                    if (cx_i - cx_j).abs() <= 96.0 {
                        greet_pair = Some(if cx_i <= cx_j { (i, j) } else { (j, i) });
                        break 'scan;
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
                self.render_pet(left_idx, false);
                self.render_pet(right_idx, false);
            }
        }

        self.update_timer_cadence();
    }

    fn process_update_events(&mut self) {
        let mut staged: Option<std::path::PathBuf> = None;
        while let Ok(evt) = self.update_rx.try_recv() {
            match evt {
                UpdateEvent::CheckFinished(Ok(Some(manifest))) => {
                    self.update_state = UpdateState::Available {
                        version: manifest.version,
                        download_url: manifest.download_url,
                        sha256: manifest.sha256,
                        notes: manifest.notes,
                    };
                    self.update_status_clear_at = None;
                    self.redraw_open_menus();
                    self.sync_status_menu();
                }
                UpdateEvent::CheckFinished(Ok(None)) => {
                    if matches!(self.update_state, UpdateState::Checking) {
                        self.update_state = UpdateState::UpToDate;
                        self.update_status_clear_at = Some(Instant::now() + Duration::from_secs(4));
                        self.redraw_open_menus();
                        self.sync_status_menu();
                    }
                }
                UpdateEvent::CheckFinished(Err(err)) => {
                    if matches!(self.update_state, UpdateState::Checking) {
                        self.update_state = UpdateState::Failed(err);
                        self.update_status_clear_at = Some(Instant::now() + Duration::from_secs(5));
                        self.redraw_open_menus();
                        self.sync_status_menu();
                    }
                }
                UpdateEvent::DownloadReady(Ok(p)) => staged = Some(p),
                UpdateEvent::DownloadReady(Err(err)) => {
                    self.update_state = UpdateState::Failed(err);
                    self.update_status_clear_at = Some(Instant::now() + Duration::from_secs(6));
                    self.redraw_open_menus();
                    self.sync_status_menu();
                }
            }
        }

        if let Some(staged_path) = staged {
            unsafe {
                perepet_mac_release_single_instance();
            }
            match updater::apply_staged_and_relaunch(&staged_path) {
                Ok(()) => unsafe {
                    perepet_mac_quit();
                },
                Err(err) => {
                    self.update_state = UpdateState::Failed(err);
                    self.update_status_clear_at = Some(Instant::now() + Duration::from_secs(6));
                    self.redraw_open_menus();
                    self.sync_status_menu();
                }
            }
        }
    }
}

thread_local! {
    static MAC_APP: RefCell<Option<MacAppState>> = const { RefCell::new(None) };
}

fn with_mac<R>(f: impl FnOnce(&mut MacAppState) -> R) -> Option<R> {
    MAC_APP.with(|cell| {
        let Ok(mut b) = cell.try_borrow_mut() else {
            return None;
        };
        b.as_mut().map(f)
    })
}

pub fn run() {
    updater::cleanup_old_binary_on_startup();
    let is_updated = std::env::args().any(|a| a == "--updated");
    if !unsafe { perepet_mac_acquire_single_instance(is_updated) } {
        return;
    }

    MAC_APP.with(|cell| {
        *cell.borrow_mut() = Some(MacAppState::new());
    });

    unsafe {
        perepet_mac_init_and_run();
    }
}

#[no_mangle]
pub extern "C" fn perepet_on_mac_ready() {
    with_mac(|app| {
        let icon = app.assets.master_icon(CharacterId::Bear);
        unsafe {
            perepet_mac_setup_status_bar(
                icon.data.as_ptr(),
                icon.width as i32,
                icon.height as i32,
            );
        }
        let initial_count = app.prefs.pet_count;
        app.spawn_slot(1, false);
        for slot in 2..=initial_count {
            app.spawn_slot(slot, true);
        }
        app.sync_status_menu();

        let delay_ms = if std::env::var("PEREPET_UPDATE_URL").is_ok() {
            400
        } else {
            4500
        };
        let tx = app.update_tx.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(delay_ms));
            let res = updater::check_for_update();
            let _ = tx.send(UpdateEvent::CheckFinished(res));
            unsafe {
                perepet_mac_dispatch_update_event();
            }
        });
    });
}

#[no_mangle]
pub extern "C" fn perepet_on_mac_tick() {
    with_mac(|app| app.tick_all());
}

#[no_mangle]
pub extern "C" fn perepet_on_mac_update_event() {
    with_mac(|app| app.process_update_events());
}

#[no_mangle]
pub extern "C" fn perepet_on_mac_show_pets() {
    with_mac(|app| app.set_pets_visible(true));
}

#[no_mangle]
pub extern "C" fn perepet_on_mac_mouse_down(win_id: i32, lx: f64, ly: f64, sx: f64, sy: f64) {
    with_mac(|app| {
        let Some(idx) = app.pet_index_by_id(win_id) else {
            return;
        };
        let size = app.prefs.pet_size;

        if app.pets[idx].menu.open {
            let (in_panel, action) = app.pets[idx].menu.hit_test(size, lx, ly);
            if let Some(act) = action {
                match act {
                    MenuAction::PrevPack => {
                        app.pets[idx].menu.active_pack = app.pets[idx].menu.active_pack.prev();
                        app.pets[idx].menu.hovered = None;
                        app.render_pet(idx, false);
                    }
                    MenuAction::NextPack => {
                        app.pets[idx].menu.active_pack = app.pets[idx].menu.active_pack.next();
                        app.pets[idx].menu.hovered = None;
                        app.render_pet(idx, false);
                    }
                    MenuAction::SelectCharacter(ch) => {
                        let slot = app.pets[idx].slot;
                        app.prefs.set_character_for_slot(slot, ch);
                        app.prefs.save();
                        app.pets[idx].menu.close();
                        app.pets[idx].behavior.switch_character(ch);
                        sfx::play(SfxKind::Pet, app.prefs.sfx_enabled);
                        unsafe {
                            perepet_mac_set_key_focus(win_id, false);
                            perepet_mac_set_cursor_hand(false);
                        }
                        app.render_pet(idx, false);
                        app.prune_unused_assets();
                        app.update_timer_cadence();
                    }
                    MenuAction::CallAllPets => {
                        let anchor_cx =
                            app.pets[idx].behavior.pos_x + STAGE_WIDTH as f64 * 0.5;
                        app.call_all_pets(anchor_cx);
                    }
                    MenuAction::OpenToys => {
                        app.pets[idx].menu.view = MenuView::Toys;
                        app.pets[idx].menu.hovered = None;
                        app.render_pet(idx, false);
                    }
                    MenuAction::SelectToy(kind) => {
                        app.pets[idx].menu.close();
                        app.pets[idx].behavior.set_menu_open(false);
                        unsafe {
                            perepet_mac_set_key_focus(win_id, false);
                            perepet_mac_set_cursor_hand(false);
                        }
                        app.render_pet(idx, false);
                        app.start_aim(kind);
                    }
                    MenuAction::OpenSettings => {
                        app.autostart_enabled = autostart::is_enabled();
                        app.pets[idx].menu.view = MenuView::Settings;
                        app.pets[idx].menu.hovered = None;
                        app.render_pet(idx, false);
                    }
                    MenuAction::BackToPets => {
                        app.pets[idx].menu.view = MenuView::Pets;
                        app.pets[idx].menu.hovered = None;
                        app.render_pet(idx, false);
                    }
                    MenuAction::DecPetCount => {
                        if app.prefs.pet_count > 1 {
                            app.apply_pet_count(app.prefs.pet_count - 1);
                        }
                    }
                    MenuAction::IncPetCount => {
                        if app.prefs.pet_count < MAX_PET_COUNT {
                            app.apply_pet_count(app.prefs.pet_count + 1);
                        }
                    }
                    MenuAction::SetPetSize(sz) => app.apply_pet_size(sz),
                    MenuAction::OpenFocus => {
                        app.pets[idx].menu.view = MenuView::Focus;
                        app.pets[idx].menu.hovered = None;
                        app.render_pet(idx, false);
                    }
                    MenuAction::ToggleSfx => app.toggle_sfx(),
                    MenuAction::ToggleTypingBuddy => app.toggle_typing_buddy(),
                    MenuAction::StartFocus(mins) => {
                        app.focus.start_work(mins);
                        app.pets[idx].menu.close();
                        app.pets[idx].behavior.set_menu_open(false);
                        unsafe {
                            perepet_mac_set_key_focus(win_id, false);
                            perepet_mac_set_cursor_hand(false);
                        }
                        app.sync_focus_mode();
                        app.update_timer_cadence();
                    }
                    MenuAction::StopFocus => {
                        if app.focus.phase != FocusPhase::Off {
                            app.focus.stop();
                            app.sync_focus_mode();
                            app.update_timer_cadence();
                        }
                    }
                    MenuAction::ToggleAutostart => {
                        app.autostart_enabled = autostart::toggle();
                        app.redraw_open_menus();
                    }
                    MenuAction::CheckOrApplyUpdate => app.handle_check_or_apply_update(),
                }
                return;
            }
            if in_panel {
                return;
            }
            app.pets[idx].menu.close();
            app.pets[idx].behavior.set_menu_open(false);
            unsafe {
                perepet_mac_set_key_focus(win_id, false);
                perepet_mac_set_cursor_hand(false);
            }
            app.render_pet(idx, false);
            app.update_timer_cadence();
            return;
        }

        let ox = app.pets[idx].behavior.pos_x;
        let oy = app.pets[idx].behavior.pos_y;
        app.pets[idx].pending_press = Some(PendingPress {
            start_screen: (sx, sy),
            grab_offset: (sx - ox, sy - oy),
        });
    });
}

#[no_mangle]
pub extern "C" fn perepet_on_mac_mouse_drag(win_id: i32, sx: f64, sy: f64) {
    with_mac(|app| {
        let Some(idx) = app.pet_index_by_id(win_id) else {
            return;
        };
        if app.pets[idx].is_dragging {
            let now = Instant::now();
            if let Some((px, py, pt)) = app.pets[idx].drag_last_sample {
                let dt = now.duration_since(pt).as_secs_f64();
                if dt >= 0.004 && dt <= 0.15 {
                    let ivx = (sx - px) / dt;
                    let ivy = (sy - py) / dt;
                    let (ovx, ovy) = app.pets[idx].drag_vel;
                    app.pets[idx].drag_vel = (ovx * 0.45 + ivx * 0.55, ovy * 0.45 + ivy * 0.55);
                } else if dt > 0.15 {
                    app.pets[idx].drag_vel = (0.0, 0.0);
                }
            }
            app.pets[idx].drag_last_sample = Some((sx, sy, now));
            if let Some(ref press) = app.pets[idx].pending_press {
                let tx = (sx - press.grab_offset.0).round() as i32;
                let ty = (sy - press.grab_offset.1).round() as i32;
                app.pets[idx].behavior.set_position(tx, ty);
                app.pets[idx].move_only(true);
            }
            return;
        }
        if let Some(ref press) = app.pets[idx].pending_press {
            let dx = sx - press.start_screen.0;
            let dy = sy - press.start_screen.1;
            if dx.hypot(dy) >= DRAG_THRESHOLD_PT {
                let tx = (sx - press.grab_offset.0).round() as i32;
                let ty = (sy - press.grab_offset.1).round() as i32;
                app.pets[idx].is_dragging = true;
                app.pets[idx].drag_last_sample = Some((sx, sy, Instant::now()));
                app.pets[idx].drag_vel = (0.0, 0.0);
                app.pets[idx].pending_single_click = None;
                app.pets[idx].menu.close();
                app.pets[idx].behavior.set_menu_open(false);
                app.pets[idx].behavior.set_position(tx, ty);
                app.pets[idx].behavior.handle_drag_start();
                app.render_pet(idx, true);
                app.update_timer_cadence();
            }
        }
    });
}

#[no_mangle]
pub extern "C" fn perepet_on_mac_mouse_up(win_id: i32, _lx: f64, _ly: f64, _sx: f64, _sy: f64) {
    with_mac(|app| {
        let Some(idx) = app.pet_index_by_id(win_id) else {
            return;
        };
        let was_dragging = app.pets[idx].is_dragging;
        let was_pending = app.pets[idx].pending_press.take().is_some();
        app.pets[idx].is_dragging = false;

        if was_dragging {
            app.finish_pet_drag(idx);
            return;
        }
        if was_pending {
            let now = Instant::now();
            let is_double = app.pets[idx].last_click_at.map_or(false, |prev| {
                now.duration_since(prev) <= Duration::from_millis(DOUBLE_CLICK_WINDOW_MS)
            });
            if is_double {
                app.pets[idx].last_click_at = None;
                app.pets[idx].pending_single_click = None;
                if app.pets[idx].behavior.handle_pet_double_click() {
                    sfx::play(SfxKind::Jump, app.prefs.sfx_enabled);
                    app.render_pet(idx, false);
                }
            } else {
                app.pets[idx].last_click_at = Some(now);
                app.pets[idx].pending_single_click =
                    Some(now + Duration::from_millis(DOUBLE_CLICK_WINDOW_MS));
            }
            app.update_timer_cadence();
        }
    });
}

#[no_mangle]
pub extern "C" fn perepet_on_mac_mouse_move(win_id: i32, lx: f64, ly: f64) {
    with_mac(|app| {
        let Some(idx) = app.pet_index_by_id(win_id) else {
            return;
        };
        if !app.pets[idx].menu.open {
            return;
        }
        let size = app.prefs.pet_size;
        let (_, hovered) = app.pets[idx].menu.hit_test(size, lx, ly);
        if app.pets[idx].menu.hovered != hovered {
            app.pets[idx].menu.hovered = hovered;
            unsafe {
                perepet_mac_set_cursor_hand(hovered.is_some());
            }
            app.render_pet(idx, false);
        }
    });
}

#[no_mangle]
pub extern "C" fn perepet_on_mac_mouse_exit(win_id: i32) {
    with_mac(|app| {
        let Some(idx) = app.pet_index_by_id(win_id) else {
            return;
        };
        if app.pets[idx].menu.open && app.pets[idx].menu.hovered.is_some() {
            app.pets[idx].menu.hovered = None;
            unsafe {
                perepet_mac_set_cursor_hand(false);
            }
            app.render_pet(idx, false);
        }
    });
}

#[no_mangle]
pub extern "C" fn perepet_on_mac_right_click(win_id: i32, _lx: f64, _ly: f64) {
    with_mac(|app| {
        let Some(idx) = app.pet_index_by_id(win_id) else {
            return;
        };
        if matches!(
            app.pets[idx].behavior.state,
            BehaviorState::Dragging | BehaviorState::Falling
        ) {
            return;
        }
        if app.pets[idx].menu.open {
            app.pets[idx].menu.close();
            app.pets[idx].behavior.set_menu_open(false);
            unsafe {
                perepet_mac_set_key_focus(win_id, false);
                perepet_mac_set_cursor_hand(false);
            }
            app.render_pet(idx, false);
            app.update_timer_cadence();
            return;
        }

        for si in 0..app.pets.len() {
            if si != idx && app.pets[si].menu.open {
                let sid = app.pets[si].win_id;
                app.pets[si].menu.close();
                app.pets[si].behavior.set_menu_open(false);
                unsafe {
                    perepet_mac_set_key_focus(sid, false);
                }
                app.render_pet(si, false);
            }
        }

        if app.pets[idx].behavior.state == BehaviorState::Climbing {
            return;
        }
        let cx = app.pets[idx].behavior.pos_x + STAGE_WIDTH as f64 * 0.5;
        let cy = app.pets[idx].behavior.pos_y + STAGE_HEIGHT as f64 * 0.5;
        let wa = work_area_at(cx, cy);
        let side = if cx > wa.left as f64 + wa.width() as f64 * 0.72 {
            MenuSide::Left
        } else {
            MenuSide::Right
        };
        let pack = app.pets[idx].behavior.character.pack();
        app.pets[idx].menu.open_on(side, pack);
        app.pets[idx].behavior.set_menu_open(true);
        app.render_pet(idx, true);
        unsafe {
            perepet_mac_set_key_focus(win_id, true);
        }
        app.update_timer_cadence();
    });
}

#[no_mangle]
pub extern "C" fn perepet_on_mac_escape(win_id: i32) {
    with_mac(|app| {
        let Some(idx) = app.pet_index_by_id(win_id) else {
            return;
        };
        if app.pets[idx].menu.close() {
            app.pets[idx].behavior.set_menu_open(false);
            unsafe {
                perepet_mac_set_key_focus(win_id, false);
                perepet_mac_set_cursor_hand(false);
            }
            app.render_pet(idx, false);
            app.update_timer_cadence();
        }
    });
}

#[no_mangle]
pub extern "C" fn perepet_on_mac_resign_key(win_id: i32) {
    perepet_on_mac_escape(win_id);
}

#[no_mangle]
pub extern "C" fn perepet_on_mac_backing_changed(win_id: i32, scale: f64) {
    with_mac(|app| {
        let Some(idx) = app.pet_index_by_id(win_id) else {
            return;
        };
        let s = scale.clamp(1.0, 4.0);
        if (app.pets[idx].backing_scale - s).abs() > 0.01 {
            app.pets[idx].backing_scale = s;
            app.render_pet(idx, false);
        }
    });
}

#[no_mangle]
pub extern "C" fn perepet_on_mac_aim_move(sx: f64, sy: f64) {
    with_mac(|app| {
        if let Some(ref mut aim) = app.aim_session {
            aim.cursor = (sx, sy);
            aim.render_and_position();
        }
    });
}

#[no_mangle]
pub extern "C" fn perepet_on_mac_aim_down(sx: f64, sy: f64) {
    with_mac(|app| {
        if let Some(ref mut aim) = app.aim_session {
            aim.cursor = (sx, sy);
            aim.press = Some((sx, sy));
            aim.render_and_position();
        }
    });
}

#[no_mangle]
pub extern "C" fn perepet_on_mac_aim_up(sx: f64, sy: f64) {
    with_mac(|app| {
        let Some(aim) = app.aim_session.take() else {
            return;
        };
        let Some((px, py)) = aim.press else {
            // Re-keep aim if stray mouseUp without mouseDown
            app.aim_session = Some(aim);
            return;
        };
        let kind = aim.kind;
        drop(aim);

        let dx = sx - px;
        let dy = sy - py;
        let (vx, vy) = if dx.hypot(dy) < 12.0 {
            (0.0, -210.0)
        } else {
            ((dx * 3.4).clamp(-980.0, 980.0), (dy * 3.4 - 110.0).clamp(-880.0, 420.0))
        };
        let wa = work_area_at(sx, sy);
        sfx::play(SfxKind::Bounce, app.prefs.sfx_enabled);
        app.active_toy = Some(MacToy::spawn(kind, wa, sx, sy, vx, vy));
        app.last_tick = Instant::now();
        app.update_timer_cadence();
    });
}

#[no_mangle]
pub extern "C" fn perepet_on_mac_aim_cancel() {
    with_mac(|app| {
        app.aim_session = None;
    });
}

#[no_mangle]
pub extern "C" fn perepet_on_mac_menu_needs_update() {
    with_mac(|app| app.sync_status_menu());
}

#[no_mangle]
pub extern "C" fn perepet_on_mac_tray_command(cmd_id: i32) {
    with_mac(|app| match cmd_id {
        1001 => app.set_pets_visible(!app.pets_visible),
        1002 => app.reset_positions(),
        1003 => {
            let (cx, _) = cursor_topdown();
            app.call_all_pets(cx);
        }
        1101..=1110 => {
            app.set_pets_visible(true);
            app.apply_pet_count((cmd_id - 1100) as u8);
        }
        1020 => app.apply_pet_size(PetSize::ExtraSmall),
        1021 => app.apply_pet_size(PetSize::Small),
        1022 => app.apply_pet_size(PetSize::Medium),
        1023 => app.apply_pet_size(PetSize::Large),
        1030 => {
            app.autostart_enabled = autostart::toggle();
            app.redraw_open_menus();
        }
        1035 => app.toggle_sfx(),
        1036 => app.toggle_typing_buddy(),
        1040 => app.handle_check_or_apply_update(),
        1050..=1055 => {
            let idx = (cmd_id - 1050) as usize;
            if let Some(&kind) = ToyKind::ALL.get(idx) {
                app.start_aim(kind);
            }
        }
        1060 => {
            app.focus.stop();
            app.sync_focus_mode();
        }
        1061 => {
            app.set_pets_visible(true);
            app.focus.start_work(25);
            app.sync_focus_mode();
        }
        1062 => {
            app.set_pets_visible(true);
            app.focus.start_work(15);
            app.sync_focus_mode();
        }
        1063 => {
            app.set_pets_visible(true);
            app.focus.start_work(50);
            app.sync_focus_mode();
        }
        1099 => unsafe {
            perepet_mac_quit();
        },
        _ => {}
    });
}

use std::time::{Duration, Instant};

use super::assets::{AnimationName, AssetBank, CharacterId, Direction, PetSize};
use super::sfx;

const WALK_SPEED_LOGICAL_PX: f64 = 48.0;
const CHASE_SPEED_LOGICAL_PX: f64 = 96.0;
const CLIMB_SPEED_LOGICAL_PX: f64 = 50.0;
const GRAVITY_LOGICAL_PX: f64 = 1550.0;
const MAX_FALL_SPEED_LOGICAL_PX: f64 = 1100.0;
const MAX_THROW_VX_LOGICAL_PX: f64 = 1100.0;
const MAX_THROW_VY_UP_LOGICAL_PX: f64 = 900.0;
const LANDING_DURATION_MS: u64 = 180;
const PETTED_HAPPY_MS: u64 = 2400;
const EMOTE_DURATION_MS: u64 = 2100;
const TYPING_SPARKLE_MS: u64 = 950;
const TIRED_THRESHOLD: f64 = 32.0;

/// Horizontal window `pos_x` bounds so the *visible pet sprite* walks all the way to 0 px flush
/// against both the left (`wa.left`) and right (`wa.right`) edges of the screen work area.
pub fn screen_walk_bounds(
    wa: WorkArea,
    win_w: i32,
    pet_size: PetSize,
    dpi_scale: f64,
) -> (f64, f64) {
    // Visible character spans ~44 px inside the 64x64 frame -> 22 sprite-px half-width.
    let pet_half_w = (22.0 * pet_size.scale() * dpi_scale).round();
    let half_win = win_w as f64 * 0.5;
    let lo = wa.left as f64 + pet_half_w - half_win;
    let hi = (wa.right as f64 - pet_half_w - half_win).max(lo);
    (lo, hi)
}

/// Exact window `pos_x` so a 90°-rotated wall-crawling pet presses its baseline feet (row 61)
/// 0 px flush against the left (`wa.left`) or right (`wa.right`) monitor bezel!
pub fn wall_climb_x(
    side: Direction,
    wa: WorkArea,
    win_w: i32,
    pet_size: PetSize,
    dpi_scale: f64,
) -> f64 {
    // 64x64 frame centered at win_w/2 -> row 61 sits (32 - 2) = 30 sprite-px from center.
    let foot_offset = (30.0 * pet_size.scale() * dpi_scale).round();
    let half_win = win_w as f64 * 0.5;
    match side {
        Direction::Left => wa.left as f64 + foot_offset - half_win,
        Direction::Right => wa.right as f64 - foot_offset - half_win,
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TickOutcome {
    pub redraw: bool,
    pub moved: bool,
    pub falling_prev_foot_y: Option<i32>,
    pub bounced: bool,
    pub started_walk: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct WorkArea {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl WorkArea {
    pub fn width(self) -> i32 {
        (self.right - self.left).max(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BehaviorState {
    Idle,
    Walking,
    Chasing,
    Rallying,
    Climbing,
    Sitting,
    Sleeping,
    Jumping,
    Happy,
    Dragging,
    Falling,
    Landing,
}

pub struct PetBehavior {
    pub character: CharacterId,
    pub state: BehaviorState,
    pub anim: AnimationName,
    pub direction: Direction,
    pub energy: f64,
    pub menu_paused: bool,

    // Sprite playback state
    pub frame_index: usize,
    pub overlay_frame: usize,
    frame_accum_sec: f64,
    overlay_accum_sec: f64,
    custom_fps: Option<f64>,
    anim_finished: bool,

    // Autonomous timer & movement physics
    state_until: Option<Instant>,
    pub pos_x: f64,
    pub pos_y: f64,
    pub walk_target_x: f64,
    pub vel_x: f64,
    fall_vel_y: f64,
    bounced_once: bool,
    climb_side: Direction,
    climb_target_y: f64,
    climb_pause_until: Option<Instant>,

    // Window-perching state (sit & walk on top of Chrome / VSCode / Explorer!)
    pub perch_hwnd: Option<isize>,
    pub perch_bounds: Option<(i32, i32)>,
    pub perch_last_origin: Option<(i32, i32)>,

    // Social interaction emote, curiosity, typing buddy & focus mood
    pub heart_emote_start: Option<Instant>,
    pub heart_emote_until: Option<Instant>,
    pub social_cooldown_until: Instant,
    curiosity_cooldown_until: Instant,
    typing_bob_until: Option<Instant>,
    typing_beat: u8,
    typing_sparkle_start: Option<Instant>,
    typing_sparkle_until: Option<Instant>,
    typing_sparkle_cooldown_until: Instant,
    pub focus_working: bool,
}

impl PetBehavior {
    pub fn new(character: CharacterId, direction: Direction, x: i32, y: i32) -> Self {
        let now = Instant::now();
        let initial_idle_ms = rand_range_u64(1400, 2600);
        Self {
            character,
            state: BehaviorState::Idle,
            anim: AnimationName::Idle,
            direction,
            energy: 85.0,
            menu_paused: false,
            frame_index: 0,
            overlay_frame: 0,
            frame_accum_sec: 0.0,
            overlay_accum_sec: 0.0,
            custom_fps: None,
            anim_finished: false,
            state_until: Some(now + Duration::from_millis(initial_idle_ms)),
            pos_x: x as f64,
            pos_y: y as f64,
            walk_target_x: x as f64,
            vel_x: 0.0,
            fall_vel_y: 0.0,
            bounced_once: false,
            climb_side: Direction::Right,
            climb_target_y: y as f64,
            climb_pause_until: None,
            perch_hwnd: None,
            perch_bounds: None,
            perch_last_origin: None,
            heart_emote_start: None,
            heart_emote_until: None,
            social_cooldown_until: now + Duration::from_secs(3),
            curiosity_cooldown_until: now + Duration::from_secs(2),
            typing_bob_until: None,
            typing_beat: 0,
            typing_sparkle_start: None,
            typing_sparkle_until: None,
            typing_sparkle_cooldown_until: now + Duration::from_secs(2),
            focus_working: false,
        }
    }

    pub fn is_high_frequency(&self) -> bool {
        matches!(
            self.state,
            BehaviorState::Walking
                | BehaviorState::Chasing
                | BehaviorState::Rallying
                | BehaviorState::Climbing
                | BehaviorState::Falling
                | BehaviorState::Dragging
        ) || self.heart_emote_until.is_some()
            || self.typing_sparkle_until.is_some()
    }

    /// Returns which screen wall the pet is currently crawling up, if climbing.
    pub fn climb_side(&self) -> Option<Direction> {
        if self.state == BehaviorState::Climbing {
            Some(self.climb_side)
        } else {
            None
        }
    }

    pub fn can_socialize(&self, now: Instant) -> bool {
        !self.menu_paused
            && !self.focus_working
            && now >= self.social_cooldown_until
            && matches!(
                self.state,
                BehaviorState::Idle | BehaviorState::Walking | BehaviorState::Sitting
            )
    }

    pub fn can_chase_surface(&self, toy_perch_hwnd: Option<isize>) -> bool {
        !self.menu_paused
            && self.perch_hwnd == toy_perch_hwnd
            && !matches!(
                self.state,
                BehaviorState::Dragging | BehaviorState::Falling | BehaviorState::Landing
            )
    }

    pub fn show_heart_emote(&mut self) {
        let now = Instant::now();
        self.heart_emote_start = Some(now);
        self.heart_emote_until = Some(now + Duration::from_millis(EMOTE_DURATION_MS));
    }

    /// Returns heart float progress `0.0..=1.0` if an active heart emote should be drawn.
    pub fn heart_emote_progress(&self, now: Instant) -> Option<f64> {
        let start = self.heart_emote_start?;
        let until = self.heart_emote_until?;
        if now >= until {
            return None;
        }
        let total = until.duration_since(start).as_secs_f64().max(0.01);
        let elapsed = now.duration_since(start).as_secs_f64();
        Some((elapsed / total).clamp(0.0, 1.0))
    }

    pub fn trigger_social_greet(&mut self, face_dir: Direction, do_jump: bool) {
        self.direction = face_dir;
        self.show_heart_emote();
        let cooldown = rand_range_u64(14_000, 22_000);
        self.social_cooldown_until = Instant::now() + Duration::from_millis(cooldown);
        if do_jump {
            self.enter_jumping();
        } else {
            self.enter_happy(Some(2100));
        }
    }

    pub fn set_chase_target(&mut self, target_win_x: f64) -> bool {
        self.walk_target_x = target_win_x;
        let next_dir = if target_win_x >= self.pos_x {
            Direction::Right
        } else {
            Direction::Left
        };
        if self.state == BehaviorState::Chasing {
            let changed = self.direction != next_dir;
            self.direction = next_dir;
            return changed;
        }
        self.direction = next_dir;
        self.state = BehaviorState::Chasing;
        self.state_until = None;
        self.play_anim(AnimationName::Walk, 0, Some(11.5));
        true
    }

    pub fn finish_chase_catch(&mut self, winner: bool) {
        if winner {
            self.energy = (self.energy + 20.0).min(100.0);
            self.show_heart_emote();
            self.enter_happy(Some(2500));
        } else {
            self.enter_jumping();
        }
    }

    pub fn celebrate_focus_break(&mut self) {
        self.focus_working = false;
        self.show_heart_emote();
        if !matches!(
            self.state,
            BehaviorState::Dragging | BehaviorState::Falling | BehaviorState::Landing
        ) {
            self.enter_happy(Some(3200));
        }
    }

    pub fn set_focus_working(&mut self, active: bool) -> bool {
        if self.focus_working == active {
            return false;
        }
        self.focus_working = active;
        if active {
            if self.state == BehaviorState::Climbing {
                self.enter_falling(1.0);
                return true;
            }
            if !self.menu_paused
                && !matches!(
                    self.state,
                    BehaviorState::Dragging
                        | BehaviorState::Falling
                        | BehaviorState::Landing
                        | BehaviorState::Sleeping
                )
            {
                self.enter_sitting();
                return true;
            }
        } else if !self.menu_paused
            && matches!(self.state, BehaviorState::Sitting | BehaviorState::Sleeping)
        {
            self.enter_idle(Some(rand_range_u64(800, 1800)));
            return true;
        }
        false
    }

    /// Calls this pet to run cheerfully toward `target_x` (Call All Pets rally!).
    pub fn start_rally_to(
        &mut self,
        target_x: f64,
        wa: WorkArea,
        win_w: i32,
        pet_size: PetSize,
        dpi_scale: f64,
    ) -> bool {
        if self.menu_paused || matches!(self.state, BehaviorState::Dragging) {
            return false;
        }
        let (lo, hi) = screen_walk_bounds(wa, win_w, pet_size, dpi_scale);
        let clamped_target = target_x.clamp(lo, hi);

        if self.perch_bounds.is_some() || self.state == BehaviorState::Climbing {
            // Hop down off windows or walls toward the rally point!
            self.clear_perch();
            let dir = if clamped_target >= self.pos_x {
                Direction::Right
            } else {
                Direction::Left
            };
            self.direction = dir;
            let sign = if dir == Direction::Right { 1.0 } else { -1.0 };
            self.vel_x = sign * 180.0 * dpi_scale;
            self.fall_vel_y = -210.0 * dpi_scale;
            self.bounced_once = false;
            self.state = BehaviorState::Falling;
            self.state_until = None;
            self.play_anim(AnimationName::Fall, 0, None);
            return true;
        }

        if matches!(self.state, BehaviorState::Falling | BehaviorState::Landing) {
            return false;
        }

        if (clamped_target - self.pos_x).abs() < 20.0 * dpi_scale {
            self.show_heart_emote();
            self.enter_happy(Some(1800));
            return true;
        }

        self.walk_target_x = clamped_target;
        self.direction = if clamped_target >= self.pos_x {
            Direction::Right
        } else {
            Direction::Left
        };
        self.state = BehaviorState::Rallying;
        self.state_until = None;
        self.play_anim(AnimationName::Walk, 0, Some(11.0));
        true
    }

    /// Joins a nearby walking buddy as a cozy follow-the-leader parade!
    pub fn join_parade_walk(
        &mut self,
        leader_target_x: f64,
        leader_dir: Direction,
        trail_offset_phys: f64,
        wa: WorkArea,
        win_w: i32,
        pet_size: PetSize,
        dpi_scale: f64,
    ) -> bool {
        if self.menu_paused
            || self.focus_working
            || self.perch_bounds.is_some()
            || !matches!(self.state, BehaviorState::Idle | BehaviorState::Sitting)
        {
            return false;
        }
        let (lo, hi) = screen_walk_bounds(wa, win_w, pet_size, dpi_scale);
        let signed_trail = match leader_dir {
            Direction::Right => -trail_offset_phys,
            Direction::Left => trail_offset_phys,
        };
        let target_x = (leader_target_x + signed_trail).clamp(lo, hi);
        if (target_x - self.pos_x).abs() < 34.0 * dpi_scale {
            return false;
        }
        self.walk_target_x = target_x;
        self.direction = if target_x >= self.pos_x {
            Direction::Right
        } else {
            Direction::Left
        };
        self.state = BehaviorState::Walking;
        self.state_until = None;
        self.play_anim(AnimationName::Walk, 0, None);
        true
    }

    /// Subtle cozy typing buddy nod + occasional golden pixel sparkle while user types!
    pub fn on_user_typing(&mut self, now: Instant) -> bool {
        if self.menu_paused || !matches!(self.state, BehaviorState::Idle | BehaviorState::Sitting) {
            return false;
        }
        self.typing_beat = self.typing_beat.wrapping_add(1);
        self.typing_bob_until = Some(now + Duration::from_millis(240));
        if now >= self.typing_sparkle_cooldown_until {
            self.typing_sparkle_start = Some(now);
            self.typing_sparkle_until = Some(now + Duration::from_millis(TYPING_SPARKLE_MS));
            self.typing_sparkle_cooldown_until =
                now + Duration::from_millis(rand_range_u64(2400, 4400));
        }
        true
    }

    /// Gentle rhythmic vertical nod offset (logical px) while cheering the user on during typing.
    pub fn typing_bob_y_logical(&self, now: Instant) -> f64 {
        if let Some(until) = self.typing_bob_until {
            if now < until && self.typing_beat % 2 == 1 {
                return 1.5;
            }
        }
        0.0
    }

    /// Float progress `0.0..=1.0` for the tiny golden typing sparkle (`✦`) above the pet.
    pub fn typing_sparkle_progress(&self, now: Instant) -> Option<f64> {
        let start = self.typing_sparkle_start?;
        let until = self.typing_sparkle_until?;
        if now >= until {
            return None;
        }
        let total = until.duration_since(start).as_secs_f64().max(0.01);
        let elapsed = now.duration_since(start).as_secs_f64();
        Some((elapsed / total).clamp(0.0, 1.0))
    }

    /// Gentle mouse curiosity: when idle or sitting, turns to glance toward a nearby cursor!
    pub fn observe_cursor(
        &mut self,
        cursor_x: f64,
        cursor_y: f64,
        win_w: i32,
        win_h: i32,
        dpi_scale: f64,
        now: Instant,
    ) -> bool {
        if self.menu_paused || self.focus_working || now < self.curiosity_cooldown_until {
            return false;
        }
        if !matches!(self.state, BehaviorState::Idle | BehaviorState::Sitting) {
            return false;
        }
        let pet_cx = self.pos_x + win_w as f64 * 0.5;
        let pet_cy = self.pos_y + win_h as f64 - 36.0 * dpi_scale;
        let dx = cursor_x - pet_cx;
        let dy = cursor_y - pet_cy;
        if dx.abs() < 22.0 * dpi_scale
            || dx.abs() > 175.0 * dpi_scale
            || dy.abs() > 145.0 * dpi_scale
        {
            return false;
        }
        let want_dir = if dx >= 0.0 {
            Direction::Right
        } else {
            Direction::Left
        };
        if self.direction != want_dir {
            self.direction = want_dir;
            self.curiosity_cooldown_until = now + Duration::from_millis(1200);
            return true;
        }
        false
    }

    pub fn stop_chasing_to_idle(&mut self) {
        if self.state == BehaviorState::Chasing {
            self.enter_idle(None);
        }
    }

    pub fn set_position(&mut self, x: i32, y: i32) {
        self.pos_x = x as f64;
        self.pos_y = y as f64;
    }

    pub fn clear_perch(&mut self) {
        self.perch_hwnd = None;
        self.perch_bounds = None;
        self.perch_last_origin = None;
    }

    pub fn attach_perch(
        &mut self,
        hwnd_raw: isize,
        left: i32,
        top: i32,
        right: i32,
        win_w: i32,
        win_h: i32,
        dpi_scale: f64,
    ) {
        let inset = (10.0 * dpi_scale).round() as i32;
        let min_x = (left + inset - win_w / 2) as f64;
        let max_x = ((right - inset - win_w / 2) as f64).max(min_x);
        self.pos_x = self.pos_x.clamp(min_x, max_x);
        self.pos_y = (top - win_h) as f64;
        self.vel_x = 0.0;
        self.fall_vel_y = 0.0;
        self.bounced_once = false;
        self.perch_hwnd = Some(hwnd_raw);
        self.perch_bounds = Some((left, right));
        self.perch_last_origin = Some((left, top));
        self.enter_landing();
    }

    pub fn detach_perch_and_fall(&mut self, dpi_scale: f64) {
        self.clear_perch();
        self.enter_falling(dpi_scale);
    }

    /// Rides along when the perched host window moves or resizes. Returns `true` if window position changed.
    pub fn follow_perch_move(
        &mut self,
        surf_left: i32,
        surf_top: i32,
        surf_right: i32,
        win_w: i32,
        win_h: i32,
        dpi_scale: f64,
    ) -> bool {
        let Some((prev_left, prev_top)) = self.perch_last_origin else {
            return false;
        };
        let dx = surf_left - prev_left;
        let dy = surf_top - prev_top;
        self.perch_bounds = Some((surf_left, surf_right));
        self.perch_last_origin = Some((surf_left, surf_top));

        let inset = (10.0 * dpi_scale).round() as i32;
        let min_x = (surf_left + inset - win_w / 2) as f64;
        let max_x = ((surf_right - inset - win_w / 2) as f64).max(min_x);
        let prev_x = self.pos_x.round() as i32;
        let prev_y = self.pos_y.round() as i32;

        self.pos_x = (self.pos_x + dx as f64).clamp(min_x, max_x);
        self.pos_y = (surf_top - win_h) as f64;
        self.walk_target_x = (self.walk_target_x + dx as f64).clamp(min_x, max_x);

        dx != 0 || dy != 0 || self.pos_x.round() as i32 != prev_x || self.pos_y.round() as i32 != prev_y
    }

    pub fn start_drop_if_airborne(&mut self, wa: WorkArea, win_h: i32, dpi_scale: f64) -> bool {
        let floor_y = (wa.bottom - win_h).max(wa.top) as f64;
        if self.pos_y < floor_y - 2.0 {
            self.enter_falling(dpi_scale);
            return true;
        }
        false
    }

    pub fn handle_drag_start(&mut self) {
        self.clear_perch();
        self.vel_x = 0.0;
        self.fall_vel_y = 0.0;
        self.bounced_once = false;
        self.climb_pause_until = None;
        self.state = BehaviorState::Dragging;
        self.state_until = None;
        self.play_anim(AnimationName::Drag, 0, None);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn handle_drag_end(
        &mut self,
        wa: WorkArea,
        win_w: i32,
        win_h: i32,
        pet_size: PetSize,
        dpi_scale: f64,
        release_vx: f64,
        release_vy: f64,
    ) -> bool {
        self.clear_perch();
        let (min_x, max_x) = screen_walk_bounds(wa, win_w, pet_size, dpi_scale);
        let floor_y = (wa.bottom - win_h).max(wa.top) as f64;
        self.pos_x = self.pos_x.clamp(min_x, max_x);

        let max_vx = MAX_THROW_VX_LOGICAL_PX * dpi_scale;
        let max_vy_up = MAX_THROW_VY_UP_LOGICAL_PX * dpi_scale;
        let vx = release_vx.clamp(-max_vx, max_vx);
        let vy = release_vy.clamp(-max_vy_up, 720.0 * dpi_scale);
        let is_fling = vx.abs() > 115.0 * dpi_scale || vy < -110.0 * dpi_scale;

        if self.pos_y < floor_y - 2.0 || is_fling {
            self.vel_x = if vx.abs() > 80.0 * dpi_scale { vx } else { 0.0 };
            if self.vel_x > 80.0 * dpi_scale {
                self.direction = Direction::Right;
            } else if self.vel_x < -80.0 * dpi_scale {
                self.direction = Direction::Left;
            }
            self.fall_vel_y = if is_fling {
                vy
            } else {
                120.0 * dpi_scale
            };
            self.bounced_once = false;
            self.state = BehaviorState::Falling;
            self.state_until = None;
            self.play_anim(AnimationName::Fall, 0, None);
            true
        } else {
            self.vel_x = 0.0;
            self.fall_vel_y = 0.0;
            self.pos_y = floor_y;
            if self.focus_working {
                self.enter_sitting();
            } else {
                self.enter_idle(None);
            }
            true
        }
    }

    pub fn handle_pet_click(&mut self) -> bool {
        if matches!(
            self.state,
            BehaviorState::Dragging | BehaviorState::Falling | BehaviorState::Landing
        ) {
            return false;
        }
        if self.state == BehaviorState::Climbing {
            // Booping a wall-crawling pet makes it giggle & hop playfully off the wall!
            self.show_heart_emote();
            self.climb_pause_until = None;
            let hop_dir = match self.climb_side {
                Direction::Left => Direction::Right,
                Direction::Right => Direction::Left,
            };
            self.direction = hop_dir;
            let sign = if hop_dir == Direction::Right { 1.0 } else { -1.0 };
            self.vel_x = sign * 210.0;
            self.fall_vel_y = -220.0;
            self.bounced_once = false;
            self.state = BehaviorState::Falling;
            self.state_until = None;
            self.play_anim(AnimationName::Fall, 0, None);
            return true;
        }
        self.energy = (self.energy + 6.0).min(100.0);
        self.show_heart_emote();
        self.enter_happy(Some(PETTED_HAPPY_MS));
        true
    }

    pub fn handle_pet_double_click(&mut self) -> bool {
        if matches!(
            self.state,
            BehaviorState::Dragging
                | BehaviorState::Falling
                | BehaviorState::Landing
                | BehaviorState::Climbing
        ) {
            return false;
        }
        self.enter_jumping();
        true
    }

    pub fn set_menu_open(&mut self, open: bool) -> bool {
        if self.menu_paused == open {
            return false;
        }
        self.menu_paused = open;
        if matches!(
            self.state,
            BehaviorState::Dragging
                | BehaviorState::Falling
                | BehaviorState::Landing
                | BehaviorState::Climbing
        ) {
            return false;
        }
        if open {
            self.state = BehaviorState::Idle;
            self.state_until = None;
            self.play_anim(AnimationName::Idle, 0, None);
            true
        } else if self.focus_working {
            self.enter_sitting();
            true
        } else {
            self.enter_idle(Some(rand_range_u64(1400, 2600)));
            true
        }
    }

    pub fn switch_character(&mut self, next: CharacterId) {
        self.character = next;
        self.menu_paused = false;
        self.energy = self.energy.clamp(75.0, 100.0);
        self.enter_happy(Some(1800));
    }

    /// Advances animation playback and autonomous behavior.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        now: Instant,
        dt_sec: f64,
        assets: &mut AssetBank,
        wa: WorkArea,
        win_w: i32,
        win_h: i32,
        pet_size: PetSize,
        dpi_scale: f64,
    ) -> TickOutcome {
        let mut out = TickOutcome::default();
        let dt = dt_sec.clamp(0.0, 0.1);

        // Heart emote float animation
        if let Some(until) = self.heart_emote_until {
            if now >= until {
                self.heart_emote_start = None;
                self.heart_emote_until = None;
                out.redraw = true;
            } else {
                out.redraw = true;
            }
        }

        // Typing buddy subtle nod & golden sparkle animation
        if let Some(until) = self.typing_bob_until {
            if now >= until {
                self.typing_bob_until = None;
                out.redraw = true;
            }
        }
        if let Some(until) = self.typing_sparkle_until {
            if now >= until {
                self.typing_sparkle_start = None;
                self.typing_sparkle_until = None;
                out.redraw = true;
            } else {
                out.redraw = true;
            }
        }

        // 1. Advance sprite animation frame strictly at the clip's own FPS (3.5..11.5 Hz)
        {
            let clip = assets.sprites(self.character).clip(self.anim);
            let fps = self.custom_fps.unwrap_or(clip.fps).max(0.5);
            let frame_len = clip.frames.len().max(1);
            if !self.anim_finished && frame_len > 1 {
                self.frame_accum_sec += dt * fps;
                let steps = self.frame_accum_sec.floor() as usize;
                if steps > 0 {
                    self.frame_accum_sec -= steps as f64;
                    let prev = self.frame_index;
                    for _ in 0..steps {
                        if self.frame_index + 1 < frame_len {
                            self.frame_index += 1;
                        } else if clip.loop_clip && self.state != BehaviorState::Landing {
                            self.frame_index = clip.loop_start_frame.min(frame_len - 1);
                        } else {
                            self.anim_finished = true;
                            break;
                        }
                    }
                    if self.frame_index != prev {
                        out.redraw = true;
                    }
                }
            }

            if let Some(ref ov) = clip.overlay_frames {
                if ov.len() > 1 {
                    self.overlay_accum_sec += dt * clip.overlay_fps;
                    let osteps = self.overlay_accum_sec.floor() as usize;
                    if osteps > 0 {
                        self.overlay_accum_sec -= osteps as f64;
                        self.overlay_frame = (self.overlay_frame + osteps) % ov.len();
                        out.redraw = true;
                    }
                }
            }
        }

        // 2. State machine updates & smooth movement / gravity drop / bouncy fling / wall climb
        let floor_y = if let Some((_, top)) = self.perch_last_origin {
            (top - win_h) as f64
        } else {
            (wa.bottom - win_h).max(wa.top) as f64
        };
        let (min_x, max_x) = screen_walk_bounds(wa, win_w, pet_size, dpi_scale);

        match self.state {
            BehaviorState::Walking => {
                let speed = WALK_SPEED_LOGICAL_PX * dpi_scale;
                let delta = speed * dt;
                let remaining = self.walk_target_x - self.pos_x;
                let prev_x = self.pos_x.round() as i32;
                let prev_y = self.pos_y.round() as i32;

                if remaining.abs() <= delta.max(2.0) {
                    self.pos_x = self.walk_target_x;
                    self.pos_y = floor_y;
                    self.energy = (self.energy - 12.0).max(0.0);

                    // Playful screen-edge wall crawling when arriving flush against the left/right bezel!
                    let near_left = self.pos_x <= min_x + 14.0 * dpi_scale;
                    let near_right = self.pos_x >= max_x - 14.0 * dpi_scale;
                    if !self.focus_working
                        && self.perch_bounds.is_none()
                        && self.energy > 36.0
                        && (near_left || near_right)
                        && fastrand::f64() < 0.42
                    {
                        let side = if near_left {
                            Direction::Left
                        } else {
                            Direction::Right
                        };
                        self.pos_x = wall_climb_x(side, wa, win_w, pet_size, dpi_scale);
                        self.enter_climbing(side, wa, floor_y, dpi_scale);
                    } else {
                        self.enter_idle(None);
                    }
                    out.redraw = true;
                } else {
                    self.pos_x += remaining.signum() * delta;
                    self.pos_y = floor_y;
                }
                if self.pos_x.round() as i32 != prev_x || self.pos_y.round() as i32 != prev_y {
                    out.moved = true;
                }
            }
            BehaviorState::Chasing => {
                let speed = CHASE_SPEED_LOGICAL_PX * dpi_scale;
                let delta = speed * dt;
                let remaining = self.walk_target_x - self.pos_x;
                let prev_x = self.pos_x.round() as i32;

                if remaining.abs() <= delta.max(2.0) {
                    self.pos_x = self.walk_target_x;
                } else {
                    self.pos_x += remaining.signum() * delta;
                }
                self.pos_y = floor_y;
                if self.pos_x.round() as i32 != prev_x {
                    out.moved = true;
                }
            }
            BehaviorState::Rallying => {
                let speed = CHASE_SPEED_LOGICAL_PX * dpi_scale;
                let delta = speed * dt;
                let remaining = self.walk_target_x - self.pos_x;
                let prev_x = self.pos_x.round() as i32;

                if remaining.abs() <= delta.max(6.0 * dpi_scale) {
                    self.pos_x = self.walk_target_x;
                    self.pos_y = floor_y;
                    self.show_heart_emote();
                    self.enter_happy(Some(1800));
                    out.redraw = true;
                } else {
                    self.pos_x += remaining.signum() * delta;
                    self.pos_y = floor_y;
                }
                if self.pos_x.round() as i32 != prev_x {
                    out.moved = true;
                }
            }
            BehaviorState::Climbing => {
                let prev_x = self.pos_x.round() as i32;
                let prev_y = self.pos_y.round() as i32;
                // Keep rotated feet locked 0 px flush against the vertical bezel (even on resize/DPI change!)
                self.pos_x = wall_climb_x(self.climb_side, wa, win_w, pet_size, dpi_scale);
                if let Some(pause_until) = self.climb_pause_until {
                    if now >= pause_until {
                        // Hop playfully inward off the screen edge!
                        self.climb_pause_until = None;
                        let hop_dir = match self.climb_side {
                            Direction::Left => Direction::Right,
                            Direction::Right => Direction::Left,
                        };
                        self.direction = hop_dir;
                        let sign = if hop_dir == Direction::Right { 1.0 } else { -1.0 };
                        self.vel_x = sign * (185.0 + fastrand::f64() * 85.0) * dpi_scale;
                        self.fall_vel_y = -245.0 * dpi_scale;
                        self.bounced_once = false;
                        self.state = BehaviorState::Falling;
                        self.state_until = None;
                        self.play_anim(AnimationName::Fall, 0, None);
                        out.redraw = true;
                    }
                } else {
                    let climb_step = CLIMB_SPEED_LOGICAL_PX * dpi_scale * dt;
                    if self.pos_y - climb_step <= self.climb_target_y {
                        self.pos_y = self.climb_target_y;
                        self.climb_pause_until =
                            Some(now + Duration::from_millis(rand_range_u64(850, 1450)));
                        // Pause in side-view cling pose on the wall right before kicking off!
                        self.play_anim(AnimationName::Walk, 0, None);
                        self.anim_finished = true;
                        out.redraw = true;
                    } else {
                        self.pos_y -= climb_step;
                    }
                }
                if self.pos_x.round() as i32 != prev_x || self.pos_y.round() as i32 != prev_y {
                    out.moved = true;
                }
            }
            BehaviorState::Falling => {
                out.falling_prev_foot_y = Some(self.pos_y.round() as i32 + win_h);
                let gravity = GRAVITY_LOGICAL_PX * dpi_scale;
                let max_v = MAX_FALL_SPEED_LOGICAL_PX * dpi_scale;
                let prev_x = self.pos_x.round() as i32;
                let prev_y = self.pos_y.round() as i32;

                // Horizontal fling momentum + light air drag + soft screen-edge bounce!
                if self.vel_x.abs() > 1.0 {
                    self.pos_x += self.vel_x * dt;
                    self.vel_x *= (1.0 - 0.55 * dt).max(0.0);
                    if self.pos_x < min_x {
                        self.pos_x = min_x;
                        if self.vel_x < -90.0 * dpi_scale {
                            self.vel_x = -self.vel_x * 0.56;
                            self.direction = Direction::Right;
                            out.bounced = true;
                            out.redraw = true;
                        } else {
                            self.vel_x = 0.0;
                        }
                    } else if self.pos_x > max_x {
                        self.pos_x = max_x;
                        if self.vel_x > 90.0 * dpi_scale {
                            self.vel_x = -self.vel_x * 0.56;
                            self.direction = Direction::Left;
                            out.bounced = true;
                            out.redraw = true;
                        } else {
                            self.vel_x = 0.0;
                        }
                    }
                }

                self.fall_vel_y = (self.fall_vel_y + gravity * dt).min(max_v);
                self.pos_y += self.fall_vel_y * dt;

                // Soft ceiling bounce if tossed upward very hard
                let top_limit = wa.top as f64;
                if self.pos_y < top_limit {
                    self.pos_y = top_limit;
                    if self.fall_vel_y < 0.0 {
                        self.fall_vel_y = -self.fall_vel_y * 0.35;
                        out.bounced = true;
                    }
                }

                if self.pos_y >= floor_y {
                    self.pos_y = floor_y;
                    if !self.bounced_once
                        && (self.fall_vel_y > 460.0 * dpi_scale || self.vel_x.abs() > 260.0 * dpi_scale)
                    {
                        self.bounced_once = true;
                        self.fall_vel_y = -(self.fall_vel_y * 0.30)
                            .clamp(160.0 * dpi_scale, 340.0 * dpi_scale);
                        self.vel_x *= 0.52;
                        out.bounced = true;
                        out.redraw = true;
                        out.moved = true;
                    } else {
                        self.vel_x = 0.0;
                        self.fall_vel_y = 0.0;
                        self.enter_landing();
                        out.redraw = true;
                        out.moved = true;
                    }
                } else if self.pos_x.round() as i32 != prev_x || self.pos_y.round() as i32 != prev_y {
                    out.moved = true;
                }
            }
            BehaviorState::Jumping => {
                if self.anim_finished {
                    if self.focus_working {
                        self.enter_sitting();
                    } else {
                        self.enter_idle(None);
                    }
                    out.redraw = true;
                }
            }
            BehaviorState::Landing => {
                if self.state_until.map_or(false, |u| now >= u) {
                    if self.focus_working {
                        self.enter_sitting();
                    } else {
                        self.enter_idle(Some(rand_range_u64(1400, 2600)));
                    }
                    out.redraw = true;
                }
            }
            BehaviorState::Idle => {
                if !self.menu_paused && self.state_until.map_or(false, |u| now >= u) {
                    self.decide_next_from_idle(wa, win_w, pet_size, dpi_scale);
                    if self.state == BehaviorState::Walking {
                        out.started_walk = true;
                    }
                    out.redraw = true;
                }
            }
            BehaviorState::Sitting => {
                if self.state_until.map_or(false, |u| now >= u) {
                    self.energy = (self.energy + 12.0).min(100.0);
                    if self.focus_working {
                        // Stay deeply calm during Focus: sit quietly or take an occasional cozy nap
                        if fastrand::f64() < 0.22 {
                            self.enter_sleeping();
                        } else {
                            self.enter_sitting();
                        }
                    } else if self.energy <= TIRED_THRESHOLD + 10.0 && fastrand::f64() < 0.45 {
                        self.enter_sleeping();
                    } else {
                        self.enter_idle(None);
                    }
                    out.redraw = true;
                }
            }
            BehaviorState::Sleeping => {
                if self.state_until.map_or(false, |u| now >= u) {
                    self.energy = 95.0;
                    if self.focus_working {
                        self.enter_sitting();
                    } else {
                        self.enter_idle(None);
                    }
                    out.redraw = true;
                }
            }
            BehaviorState::Happy => {
                if self.state_until.map_or(false, |u| now >= u) {
                    if self.focus_working {
                        self.enter_sitting();
                    } else {
                        self.enter_idle(None);
                    }
                    out.redraw = true;
                }
            }
            BehaviorState::Dragging => {}
        }

        out
    }

    fn play_anim(&mut self, anim: AnimationName, start_frame: usize, custom_fps: Option<f64>) {
        self.anim = anim;
        self.frame_index = start_frame;
        self.overlay_frame = 0;
        self.frame_accum_sec = 0.0;
        self.overlay_accum_sec = 0.0;
        self.custom_fps = custom_fps;
        self.anim_finished = false;
    }

    fn enter_idle(&mut self, duration_ms: Option<u64>) {
        self.state = BehaviorState::Idle;
        self.play_anim(AnimationName::Idle, 0, None);
        if self.menu_paused {
            self.state_until = None;
        } else {
            let ms = duration_ms.unwrap_or_else(|| rand_range_u64(2200, 5200));
            self.state_until = Some(Instant::now() + Duration::from_millis(ms));
        }
    }

    fn decide_next_from_idle(
        &mut self,
        wa: WorkArea,
        win_w: i32,
        pet_size: PetSize,
        dpi_scale: f64,
    ) {
        let hour = sfx::local_hour();
        let is_late_night = hour >= 22 || hour < 6;
        let is_morning_day = (6..=18).contains(&hour);
        let tired = self.energy <= TIRED_THRESHOLD;

        let weights: [(BehaviorState, f64); 5] = if self.focus_working {
            // Strictly calm focused study/work mode: zero walking, zero jumping!
            [
                (BehaviorState::Walking, 0.0),
                (BehaviorState::Sitting, 82.0),
                (BehaviorState::Jumping, 0.0),
                (BehaviorState::Happy, 0.0),
                (BehaviorState::Sleeping, 18.0),
            ]
        } else if tired {
            [
                (BehaviorState::Walking, 14.0),
                (BehaviorState::Sitting, 32.0),
                (BehaviorState::Jumping, 3.0),
                (BehaviorState::Happy, 4.0),
                (BehaviorState::Sleeping, if is_late_night { 60.0 } else { 47.0 }),
            ]
        } else if is_late_night {
            // Cozy late-night circadian mood: extra sleepy & relaxed!
            [
                (BehaviorState::Walking, 22.0),
                (BehaviorState::Sitting, 34.0),
                (BehaviorState::Jumping, 4.0),
                (BehaviorState::Happy, 6.0),
                (BehaviorState::Sleeping, 34.0),
            ]
        } else {
            let sleep_w = if self.energy > 75.0 { 3.0 } else { 9.0 };
            let active_boost = if is_morning_day { 1.15 } else { 1.0 };
            [
                (BehaviorState::Walking, 44.0 * active_boost),
                (BehaviorState::Sitting, 22.0),
                (BehaviorState::Jumping, 10.0 * active_boost),
                (BehaviorState::Happy, 10.0),
                (BehaviorState::Sleeping, sleep_w),
            ]
        };

        let total: f64 = weights.iter().map(|(_, w)| *w).sum();
        let mut roll = fastrand::f64() * total;
        let mut chosen = BehaviorState::Walking;
        for (st, w) in weights {
            roll -= w;
            if roll <= 0.0 {
                chosen = st;
                break;
            }
        }

        match chosen {
            BehaviorState::Walking => self.enter_walking(wa, win_w, pet_size, dpi_scale),
            BehaviorState::Sitting => self.enter_sitting(),
            BehaviorState::Jumping => self.enter_jumping(),
            BehaviorState::Happy => self.enter_happy(None),
            BehaviorState::Sleeping => self.enter_sleeping(),
            _ => self.enter_idle(None),
        }
    }

    fn enter_walking(&mut self, wa: WorkArea, win_w: i32, pet_size: PetSize, dpi_scale: f64) {
        let (min_x, max_x) = if let Some((pl, pr)) = self.perch_bounds {
            // Walk comfortably along the perched application's title bar!
            let inset = (24.0 * dpi_scale).round();
            let lo = (pl as f64 + inset) - (win_w as f64 * 0.5);
            let hi = ((pr as f64 - inset) - (win_w as f64 * 0.5)).max(lo);
            (lo, hi)
        } else {
            screen_walk_bounds(wa, win_w, pet_size, dpi_scale)
        };

        if max_x - min_x < 32.0 {
            self.enter_idle(None);
            return;
        }

        let mut dir = if fastrand::bool() {
            Direction::Right
        } else {
            Direction::Left
        };
        let room_left = self.pos_x - min_x;
        let room_right = max_x - self.pos_x;
        let min_room = 70.0 * dpi_scale;
        if dir == Direction::Left && room_left < min_room && room_right >= min_room {
            dir = Direction::Right;
        } else if dir == Direction::Right && room_right < min_room && room_left >= min_room {
            dir = Direction::Left;
        }

        let max_step = if self.perch_bounds.is_some() { 180.0 } else { 420.0 };
        let dist_logical = 95.0 + fastrand::f64() * (max_step - 95.0);
        let dist_phys = dist_logical * dpi_scale;
        let raw_target = if dir == Direction::Right {
            self.pos_x + dist_phys
        } else {
            self.pos_x - dist_phys
        };
        let target_x = raw_target.clamp(min_x, max_x);
        if (target_x - self.pos_x).abs() < 16.0 * dpi_scale {
            self.enter_idle(None);
            return;
        }

        self.direction = if target_x >= self.pos_x {
            Direction::Right
        } else {
            Direction::Left
        };
        self.walk_target_x = target_x;
        self.state = BehaviorState::Walking;
        self.state_until = None;
        self.play_anim(AnimationName::Walk, 0, None);
    }

    fn enter_sitting(&mut self) {
        self.state = BehaviorState::Sitting;
        self.play_anim(AnimationName::Sit, 0, None);
        let dur_ms = if self.focus_working {
            rand_range_u64(14_000, 24_000)
        } else {
            rand_range_u64(4200, 8800)
        };
        self.state_until = Some(Instant::now() + Duration::from_millis(dur_ms));
    }

    fn enter_sleeping(&mut self) {
        self.state = BehaviorState::Sleeping;
        self.play_anim(AnimationName::Sleep, 0, None);
        self.state_until =
            Some(Instant::now() + Duration::from_millis(rand_range_u64(8500, 15500)));
    }

    fn enter_jumping(&mut self) {
        self.state = BehaviorState::Jumping;
        self.energy = (self.energy - 7.0).max(0.0);
        self.state_until = None;
        self.play_anim(AnimationName::Jump, 0, None);
    }

    fn enter_happy(&mut self, duration_ms: Option<u64>) {
        self.state = BehaviorState::Happy;
        self.play_anim(AnimationName::Happy, 0, None);
        let ms = duration_ms.unwrap_or_else(|| rand_range_u64(1800, 3200));
        self.state_until = Some(Instant::now() + Duration::from_millis(ms));
    }

    fn enter_climbing(&mut self, side: Direction, wa: WorkArea, floor_y: f64, dpi_scale: f64) {
        self.state = BehaviorState::Climbing;
        self.direction = side;
        self.climb_side = side;
        self.climb_pause_until = None;
        let climb_dist = (145.0 + fastrand::f64() * 165.0) * dpi_scale;
        let top_min = wa.top as f64 + 32.0 * dpi_scale;
        self.climb_target_y = (floor_y - climb_dist).max(top_min);
        self.state_until = None;
        self.play_anim(AnimationName::Walk, 0, Some(9.0));
    }

    fn enter_falling(&mut self, dpi_scale: f64) {
        self.state = BehaviorState::Falling;
        self.vel_x = 0.0;
        self.fall_vel_y = 120.0 * dpi_scale;
        self.bounced_once = false;
        self.state_until = None;
        self.play_anim(AnimationName::Fall, 0, None);
    }

    fn enter_landing(&mut self) {
        self.state = BehaviorState::Landing;
        self.state_until = Some(Instant::now() + Duration::from_millis(LANDING_DURATION_MS));
        self.play_anim(AnimationName::Jump, 4, Some(9.0));
    }
}

fn rand_range_u64(min: u64, max: u64) -> u64 {
    if max <= min {
        return min;
    }
    min + fastrand::u64(0..=(max - min))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_engine::assets::{SPRITE_BOTTOM_MARGIN_PX, SPRITE_FRAME_SIZE, STAGE_HEIGHT, STAGE_WIDTH};
    use crate::native_engine::canvas::{PremulBgraCanvas, SpriteOrientation};

    #[test]
    fn wall_climb_feet_align_flush_zero_px_on_both_screen_edges() {
        let mut assets = AssetBank::new();
        let wa = WorkArea {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        let frame = &assets.sprites(CharacterId::Bear).clip(AnimationName::Walk).frames[0];

        for size in PetSize::ALL {
            for dpi in [1.0, 1.25, 1.5, 2.0] {
                let pw = (STAGE_WIDTH as f64 * dpi).round() as i32;
                let ph = (STAGE_HEIGHT as f64 * dpi).round() as i32;
                let total_scale = size.scale() * dpi;
                let dst_w = (SPRITE_FRAME_SIZE as f64 * total_scale).round() as i32;
                let dst_h = dst_w;
                let dst_x = pw / 2 - dst_w / 2;
                let dst_y = ph + (SPRITE_BOTTOM_MARGIN_PX * total_scale).round() as i32 - dst_h;

                // Left wall: leftmost opaque pixel in screen coords must land at 0..=2 px from wa.left
                let mut buf = vec![0u8; (pw * ph * 4) as usize];
                let mut canvas = PremulBgraCanvas {
                    width: pw,
                    height: ph,
                    dpi_scale: dpi,
                    pixels: &mut buf,
                };
                canvas.blit_nearest_oriented_phys(
                    frame,
                    dst_x,
                    dst_y,
                    dst_w,
                    dst_h,
                    SpriteOrientation::ClimbLeftWall,
                );
                let mut min_opaque_x = pw;
                let mut max_opaque_x = -1;
                for y in 0..ph {
                    for x in 0..pw {
                        if buf[((y * pw + x) * 4 + 3) as usize] == 255 {
                            min_opaque_x = min_opaque_x.min(x);
                            max_opaque_x = max_opaque_x.max(x);
                        }
                    }
                }
                let left_pos_x = wall_climb_x(Direction::Left, wa, pw, size, dpi).round() as i32;
                let screen_left_foot = left_pos_x + min_opaque_x;
                assert!(
                    (screen_left_foot - wa.left).abs() <= 2,
                    "Left wall foot drift for {:?} dpi={}: screen_x={}",
                    size,
                    dpi,
                    screen_left_foot
                );

                // Right wall: rightmost opaque pixel in screen coords must land at 0..=2 px from wa.right - 1
                buf.fill(0);
                let mut canvas = PremulBgraCanvas {
                    width: pw,
                    height: ph,
                    dpi_scale: dpi,
                    pixels: &mut buf,
                };
                canvas.blit_nearest_oriented_phys(
                    frame,
                    dst_x,
                    dst_y,
                    dst_w,
                    dst_h,
                    SpriteOrientation::ClimbRightWall,
                );
                max_opaque_x = -1;
                for y in 0..ph {
                    for x in 0..pw {
                        if buf[((y * pw + x) * 4 + 3) as usize] == 255 {
                            max_opaque_x = max_opaque_x.max(x);
                        }
                    }
                }
                let right_pos_x = wall_climb_x(Direction::Right, wa, pw, size, dpi).round() as i32;
                let screen_right_foot = right_pos_x + max_opaque_x;
                assert!(
                    (screen_right_foot - (wa.right - 1)).abs() <= 2,
                    "Right wall foot drift for {:?} dpi={}: screen_x={}",
                    size,
                    dpi,
                    screen_right_foot
                );
            }
        }
    }

    #[test]
    fn screen_walk_bounds_reach_actual_edges() {
        let wa = WorkArea {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        let (lo, hi) = screen_walk_bounds(wa, STAGE_WIDTH, PetSize::Medium, 1.0);
        // Pet center = pos_x + 182; at Medium, pet half width = 44 -> center hits 44 and 1876!
        assert_eq!((lo + 182.0).round() as i32, 44);
        assert_eq!((hi + 182.0).round() as i32, 1876);
    }
}

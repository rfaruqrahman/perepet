use std::time::{Duration, Instant};

use super::assets::{AnimationName, AssetBank, CharacterId, Direction};

const WALK_SPEED_LOGICAL_PX: f64 = 48.0;
const CHASE_SPEED_LOGICAL_PX: f64 = 92.0;
const GRAVITY_LOGICAL_PX: f64 = 1550.0;
const MAX_FALL_SPEED_LOGICAL_PX: f64 = 1100.0;
const EDGE_PADDING_LOGICAL_PX: f64 = 16.0;
const LANDING_DURATION_MS: u64 = 180;
const PETTED_HAPPY_MS: u64 = 2400;
const EMOTE_DURATION_MS: u64 = 2100;
const TIRED_THRESHOLD: f64 = 32.0;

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
    walk_target_x: f64,
    fall_vel_y: f64,

    // Window-perching state (sit & walk on top of Chrome / VSCode / Explorer!)
    pub perch_hwnd: Option<isize>,
    pub perch_bounds: Option<(i32, i32)>,
    pub perch_last_origin: Option<(i32, i32)>,

    // Social interaction emote & cooldown
    pub heart_emote_start: Option<Instant>,
    pub heart_emote_until: Option<Instant>,
    pub social_cooldown_until: Instant,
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
            fall_vel_y: 0.0,
            perch_hwnd: None,
            perch_bounds: None,
            perch_last_origin: None,
            heart_emote_start: None,
            heart_emote_until: None,
            social_cooldown_until: now + Duration::from_secs(3),
        }
    }

    pub fn is_high_frequency(&self) -> bool {
        matches!(
            self.state,
            BehaviorState::Walking
                | BehaviorState::Chasing
                | BehaviorState::Falling
                | BehaviorState::Dragging
        ) || self.heart_emote_until.is_some()
    }

    pub fn can_socialize(&self, now: Instant) -> bool {
        !self.menu_paused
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
        self.state = BehaviorState::Dragging;
        self.state_until = None;
        self.play_anim(AnimationName::Drag, 0, None);
    }

    pub fn handle_drag_end(
        &mut self,
        wa: WorkArea,
        win_w: i32,
        win_h: i32,
        dpi_scale: f64,
    ) -> bool {
        self.clear_perch();
        let max_x = (wa.right - win_w).max(wa.left) as f64;
        let floor_y = (wa.bottom - win_h).max(wa.top) as f64;
        self.pos_x = self.pos_x.clamp(wa.left as f64, max_x);

        if self.pos_y < floor_y - 2.0 {
            self.enter_falling(dpi_scale);
            true
        } else {
            self.pos_y = floor_y;
            self.enter_idle(None);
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
        self.energy = (self.energy + 6.0).min(100.0);
        self.show_heart_emote();
        self.enter_happy(Some(PETTED_HAPPY_MS));
        true
    }

    pub fn handle_pet_double_click(&mut self) -> bool {
        if matches!(
            self.state,
            BehaviorState::Dragging | BehaviorState::Falling | BehaviorState::Landing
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
            BehaviorState::Dragging | BehaviorState::Falling | BehaviorState::Landing
        ) {
            return false;
        }
        if open {
            self.state = BehaviorState::Idle;
            self.state_until = None;
            self.play_anim(AnimationName::Idle, 0, None);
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
    /// Returns `(needs_redraw, needs_window_move, prev_foot_y_if_falling)`.
    pub fn tick(
        &mut self,
        now: Instant,
        dt_sec: f64,
        assets: &mut AssetBank,
        wa: WorkArea,
        win_w: i32,
        win_h: i32,
        dpi_scale: f64,
    ) -> (bool, bool, Option<i32>) {
        let mut redraw = false;
        let mut moved = false;
        let mut falling_prev_foot_y = None;
        let dt = dt_sec.clamp(0.0, 0.1);

        // Heart emote float animation
        if let Some(until) = self.heart_emote_until {
            if now >= until {
                self.heart_emote_start = None;
                self.heart_emote_until = None;
                redraw = true;
            } else {
                redraw = true;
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
                        redraw = true;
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
                        redraw = true;
                    }
                }
            }
        }

        // 2. State machine updates & smooth movement / gravity drop
        let floor_y = if let Some((_, top)) = self.perch_last_origin {
            (top - win_h) as f64
        } else {
            (wa.bottom - win_h).max(wa.top) as f64
        };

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
                    self.enter_idle(None);
                    redraw = true;
                } else {
                    self.pos_x += remaining.signum() * delta;
                    self.pos_y = floor_y;
                }
                if self.pos_x.round() as i32 != prev_x || self.pos_y.round() as i32 != prev_y {
                    moved = true;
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
                    moved = true;
                }
            }
            BehaviorState::Falling => {
                falling_prev_foot_y = Some(self.pos_y.round() as i32 + win_h);
                let gravity = GRAVITY_LOGICAL_PX * dpi_scale;
                let max_v = MAX_FALL_SPEED_LOGICAL_PX * dpi_scale;
                let prev_y = self.pos_y.round() as i32;
                self.fall_vel_y = (self.fall_vel_y + gravity * dt).min(max_v);
                self.pos_y += self.fall_vel_y * dt;

                if self.pos_y >= floor_y {
                    self.pos_y = floor_y;
                    self.enter_landing();
                    redraw = true;
                    moved = true;
                } else if self.pos_y.round() as i32 != prev_y {
                    moved = true;
                }
            }
            BehaviorState::Jumping => {
                if self.anim_finished {
                    self.enter_idle(None);
                    redraw = true;
                }
            }
            BehaviorState::Landing => {
                if self.state_until.map_or(false, |u| now >= u) {
                    self.enter_idle(Some(rand_range_u64(1400, 2600)));
                    redraw = true;
                }
            }
            BehaviorState::Idle => {
                if !self.menu_paused && self.state_until.map_or(false, |u| now >= u) {
                    self.decide_next_from_idle(wa, win_w, dpi_scale);
                    redraw = true;
                }
            }
            BehaviorState::Sitting => {
                if self.state_until.map_or(false, |u| now >= u) {
                    self.energy = (self.energy + 12.0).min(100.0);
                    if self.energy <= TIRED_THRESHOLD + 10.0 && fastrand::f64() < 0.45 {
                        self.enter_sleeping();
                    } else {
                        self.enter_idle(None);
                    }
                    redraw = true;
                }
            }
            BehaviorState::Sleeping => {
                if self.state_until.map_or(false, |u| now >= u) {
                    self.energy = 95.0;
                    self.enter_idle(None);
                    redraw = true;
                }
            }
            BehaviorState::Happy => {
                if self.state_until.map_or(false, |u| now >= u) {
                    self.enter_idle(None);
                    redraw = true;
                }
            }
            BehaviorState::Dragging => {}
        }

        (redraw, moved, falling_prev_foot_y)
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

    fn decide_next_from_idle(&mut self, wa: WorkArea, win_w: i32, dpi_scale: f64) {
        let tired = self.energy <= TIRED_THRESHOLD;
        let weights: [(BehaviorState, f64); 5] = if tired {
            [
                (BehaviorState::Walking, 16.0),
                (BehaviorState::Sitting, 33.0),
                (BehaviorState::Jumping, 3.0),
                (BehaviorState::Happy, 4.0),
                (BehaviorState::Sleeping, 44.0),
            ]
        } else {
            let sleep_w = if self.energy > 75.0 { 3.5 } else { 10.0 };
            [
                (BehaviorState::Walking, 44.0),
                (BehaviorState::Sitting, 22.0),
                (BehaviorState::Jumping, 10.0),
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
            BehaviorState::Walking => self.enter_walking(wa, win_w, dpi_scale),
            BehaviorState::Sitting => self.enter_sitting(),
            BehaviorState::Jumping => self.enter_jumping(),
            BehaviorState::Happy => self.enter_happy(None),
            BehaviorState::Sleeping => self.enter_sleeping(),
            _ => self.enter_idle(None),
        }
    }

    fn enter_walking(&mut self, wa: WorkArea, win_w: i32, dpi_scale: f64) {
        let (min_x, max_x) = if let Some((pl, pr)) = self.perch_bounds {
            // Walk comfortably along the perched application's title bar!
            let inset = (24.0 * dpi_scale).round();
            let lo = (pl as f64 + inset) - (win_w as f64 * 0.5);
            let hi = ((pr as f64 - inset) - (win_w as f64 * 0.5)).max(lo);
            (lo, hi)
        } else {
            let pad = (EDGE_PADDING_LOGICAL_PX * dpi_scale).round();
            let lo = wa.left as f64 + pad;
            let hi = ((wa.right - win_w) as f64 - pad).max(lo);
            (lo, hi)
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

        let max_step = if self.perch_bounds.is_some() { 180.0 } else { 360.0 };
        let dist_logical = 85.0 + fastrand::f64() * (max_step - 85.0);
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
        self.state_until = Some(Instant::now() + Duration::from_millis(rand_range_u64(4200, 8800)));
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

    fn enter_falling(&mut self, dpi_scale: f64) {
        self.state = BehaviorState::Falling;
        self.fall_vel_y = 120.0 * dpi_scale;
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

use std::time::{Duration, Instant};

use super::canvas::PremulBgraCanvas;
use super::font::{draw_text_logical, measure_text_logical};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusPhase {
    Off,
    Working,
    Break,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusTransition {
    None,
    WorkCompletedStartBreak,
    BreakCompleted,
}

pub struct FocusTimer {
    pub phase: FocusPhase,
    pub work_mins: u32,
    pub break_mins: u32,
    phase_end: Option<Instant>,
    last_displayed_sec: u64,
}

impl Default for FocusTimer {
    fn default() -> Self {
        Self {
            phase: FocusPhase::Off,
            work_mins: 25,
            break_mins: 5,
            phase_end: None,
            last_displayed_sec: 0,
        }
    }
}

impl FocusTimer {
    pub fn start_work(&mut self, work_mins: u32) {
        let mins = work_mins.clamp(1, 120);
        self.work_mins = mins;
        self.break_mins = if mins >= 45 { 10 } else { 5 };
        self.phase = FocusPhase::Working;
        let secs = mins as u64 * 60;
        self.phase_end = Some(Instant::now() + Duration::from_secs(secs));
        self.last_displayed_sec = secs;
    }

    pub fn stop(&mut self) {
        self.phase = FocusPhase::Off;
        self.phase_end = None;
        self.last_displayed_sec = 0;
    }

    pub fn is_working(&self) -> bool {
        self.phase == FocusPhase::Working
    }

    pub fn remaining_secs(&self, now: Instant) -> u64 {
        match self.phase_end {
            Some(end) if end > now => end.duration_since(now).as_secs() + 1,
            _ => 0,
        }
    }

    pub fn format_mm_ss(&self, now: Instant) -> String {
        let rem = self.remaining_secs(now);
        let m = rem / 60;
        let s = rem % 60;
        format!("{m:02}:{s:02}")
    }

    pub fn badge_text(&self, now: Instant) -> Option<(String, bool)> {
        match self.phase {
            FocusPhase::Off => None,
            FocusPhase::Working => Some((self.format_mm_ss(now), false)),
            FocusPhase::Break => Some((format!("BRK {}", self.format_mm_ss(now)), true)),
        }
    }

    /// Advances timer state. Returns `(second_changed, transition)`.
    pub fn tick(&mut self, now: Instant) -> (bool, FocusTransition) {
        let Some(end) = self.phase_end else {
            return (false, FocusTransition::None);
        };
        if now >= end {
            match self.phase {
                FocusPhase::Working => {
                    self.phase = FocusPhase::Break;
                    let bsecs = self.break_mins as u64 * 60;
                    self.phase_end = Some(now + Duration::from_secs(bsecs));
                    self.last_displayed_sec = bsecs;
                    return (true, FocusTransition::WorkCompletedStartBreak);
                }
                FocusPhase::Break => {
                    self.stop();
                    return (true, FocusTransition::BreakCompleted);
                }
                FocusPhase::Off => return (false, FocusTransition::None),
            }
        }
        let rem = self.remaining_secs(now);
        if rem != self.last_displayed_sec {
            self.last_displayed_sec = rem;
            (true, FocusTransition::None)
        } else {
            (false, FocusTransition::None)
        }
    }
}

/// Draws a tiny crisp retro pixel countdown badge floating above the primary pet!
pub fn draw_focus_pill(
    canvas: &mut PremulBgraCanvas<'_>,
    cx_logical: f64,
    top_y_logical: f64,
    text: &str,
    is_break: bool,
) {
    let (tw, th) = measure_text_logical(text, 1.0);
    let w = tw + 8.0;
    let h = th + 4.0; // 11.0 logical px
    let x = cx_logical - w * 0.5;
    let y = top_y_logical.max(2.0);

    let rim = if is_break {
        (0x7C, 0xE6, 0x8F) // cozy fresh mint during Break!
    } else {
        (0xF4, 0xCC, 0x7C) // warm amber-gold during Focus!
    };
    canvas.fill_rect_logical(x + 1.0, y + 1.0, w, h, (0x23, 0x13, 0x0C));
    canvas.fill_rect_logical(x, y, w, h, (0x3B, 0x23, 0x14));
    canvas.stroke_rect_logical(x + 1.0, y + 1.0, w - 2.0, h - 2.0, 1.0, rim);
    draw_text_logical(canvas, text, x + 4.0, y + 2.0, 1.0, (0xFF, 0xF6, 0xE5));
}

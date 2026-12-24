use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use super::assets::{CharacterId, PetSize, CHARACTER_ORDER};

pub const MAX_PET_COUNT: u8 = 10;

/// Symmetric horizontal spawn offset (logical px from screen center) for pet slots `1..=MAX_PET_COUNT`.
pub fn slot_spawn_offset_logical(slot: u8) -> f64 {
    if slot <= 1 {
        return 0.0;
    }
    let tier = (slot / 2) as f64;
    let sign = if slot % 2 == 0 { -1.0 } else { 1.0 };
    sign * tier * 135.0
}

fn default_true() -> bool {
    true
}

/// Deserializes `slot_characters` resiliently so any removed/unknown character ID falls back to `None`
/// without discarding the user's other saved preferences.
fn deserialize_slot_characters<'de, D>(deserializer: D) -> Result<Vec<Option<CharacterId>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw: Vec<Option<serde_json::Value>> = Vec::deserialize(deserializer)?;
    Ok(raw
        .into_iter()
        .map(|opt| opt.and_then(|v| serde_json::from_value::<CharacterId>(v).ok()))
        .collect())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPreferences {
    pub pet_count: u8,
    pub pet_size: PetSize,
    #[serde(default, deserialize_with = "deserialize_slot_characters")]
    pub slot_characters: Vec<Option<CharacterId>>,
    #[serde(default = "default_true")]
    pub sfx_enabled: bool,
    #[serde(default = "default_true")]
    pub typing_buddy_enabled: bool,
    #[serde(default)]
    pub focus_streak_date: String,
    #[serde(default)]
    pub focus_streak_count: u32,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            pet_count: 1,
            pet_size: PetSize::Medium,
            slot_characters: vec![None; MAX_PET_COUNT as usize],
            sfx_enabled: true,
            typing_buddy_enabled: true,
            focus_streak_date: String::new(),
            focus_streak_count: 0,
        }
    }
}

impl AppPreferences {
    fn normalize(&mut self) {
        self.pet_count = self.pet_count.clamp(1, MAX_PET_COUNT);
        self.slot_characters.resize(MAX_PET_COUNT as usize, None);
    }

    pub fn load() -> Self {
        let raw = prefs_path()
            .and_then(|p| fs::read_to_string(p).ok())
            .or_else(|| legacy_prefs_path().and_then(|p| fs::read_to_string(p).ok()));
        let Some(raw) = raw else {
            return Self::default();
        };
        let clean = raw.trim_start_matches('\u{feff}');
        let mut parsed: Self = serde_json::from_str(clean).unwrap_or_default();
        parsed.normalize();
        parsed
    }

    pub fn save(&self) {
        let Some(path) = prefs_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }

    /// Resolves character for `slot` (`1..=MAX_PET_COUNT`), automatically picking a distinct
    /// default species for companion slots that haven't been customized yet.
    pub fn character_for_slot(&self, slot: u8) -> CharacterId {
        let target = slot.clamp(1, MAX_PET_COUNT) as usize;
        let mut used: Vec<CharacterId> = Vec::with_capacity(target);

        for s in 1..=target {
            let idx = s - 1;
            let chosen = if let Some(explicit) = self.slot_characters.get(idx).copied().flatten() {
                explicit
            } else if s == 1 {
                CharacterId::Bear
            } else {
                CHARACTER_ORDER
                    .iter()
                    .copied()
                    .find(|id| !used.contains(id))
                    .unwrap_or(CHARACTER_ORDER[idx % CHARACTER_ORDER.len()])
            };
            if s == target {
                return chosen;
            }
            used.push(chosen);
        }
        CharacterId::Bear
    }

    pub fn set_character_for_slot(&mut self, slot: u8, id: CharacterId) {
        self.normalize();
        let idx = slot.clamp(1, MAX_PET_COUNT) as usize - 1;
        self.slot_characters[idx] = Some(id);
    }

    pub fn today_focus_streak(&self, today_ymd: &str) -> u32 {
        if self.focus_streak_date == today_ymd {
            self.focus_streak_count
        } else {
            0
        }
    }

    pub fn record_focus_completed(&mut self, today_ymd: &str) -> u32 {
        if self.focus_streak_date == today_ymd {
            self.focus_streak_count = self.focus_streak_count.saturating_add(1);
        } else {
            self.focus_streak_date = today_ymd.to_string();
            self.focus_streak_count = 1;
        }
        self.save();
        self.focus_streak_count
    }
}

fn prefs_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .map(|p| p.join("Perepet").join("prefs.json"))
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(PathBuf::from).map(|p| {
            p.join("Library")
                .join("Application Support")
                .join("Perepet")
                .join("prefs.json")
        })
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .map(|p| p.join(".config").join("perepet").join("prefs.json"))
    }
}

fn legacy_prefs_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .map(|p| p.join("DesktopPetBear").join("prefs.json"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

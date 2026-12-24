use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use super::assets::{CharacterId, PetSize, CHARACTER_ORDER};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPreferences {
    pub pet_count: u8,
    pub pet_size: PetSize,
    pub slot_characters: [Option<CharacterId>; 3],
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            pet_count: 1,
            pet_size: PetSize::Medium,
            slot_characters: [None, None, None],
        }
    }
}

impl AppPreferences {
    pub fn load() -> Self {
        let raw = prefs_path()
            .and_then(|p| fs::read_to_string(p).ok())
            .or_else(|| legacy_prefs_path().and_then(|p| fs::read_to_string(p).ok()));
        let Some(raw) = raw else {
            return Self::default();
        };
        let clean = raw.trim_start_matches('\u{feff}');
        let mut parsed: Self = serde_json::from_str(clean).unwrap_or_default();
        parsed.pet_count = parsed.pet_count.clamp(1, 3);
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

    /// Resolves character for `slot` (`1..=3`), automatically picking a distinct default species
    /// for companion slots 2 & 3 when they haven't been customized yet.
    pub fn character_for_slot(&self, slot: u8) -> CharacterId {
        let idx = slot.clamp(1, 3) as usize - 1;
        if let Some(explicit) = self.slot_characters[idx] {
            return explicit;
        }
        match slot {
            1 => CharacterId::Bear,
            2 => {
                let s1 = self.character_for_slot(1);
                CHARACTER_ORDER
                    .iter()
                    .copied()
                    .find(|&id| id != s1)
                    .unwrap_or(CharacterId::OrangeCat)
            }
            _ => {
                let s1 = self.character_for_slot(1);
                let s2 = self.character_for_slot(2);
                CHARACTER_ORDER
                    .iter()
                    .copied()
                    .find(|&id| id != s1 && id != s2)
                    .unwrap_or(CharacterId::Caterpillar)
            }
        }
    }

    pub fn set_character_for_slot(&mut self, slot: u8, id: CharacterId) {
        let idx = slot.clamp(1, 3) as usize - 1;
        self.slot_characters[idx] = Some(id);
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

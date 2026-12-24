pub mod assets;
pub mod behavior;
pub mod canvas;
pub mod font;
pub mod menu;
pub mod prefs;

#[cfg(target_os = "windows")]
pub mod win32_pet;

pub fn run() {
    #[cfg(target_os = "windows")]
    win32_pet::run();
}

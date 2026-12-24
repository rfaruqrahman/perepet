pub mod assets;
pub mod autostart;
pub mod behavior;
pub mod canvas;
pub mod focus;
pub mod font;
pub mod menu;
pub mod prefs;
pub mod sfx;
pub mod toy_art;
pub mod updater;

#[cfg(target_os = "windows")]
pub mod surfaces;
#[cfg(target_os = "windows")]
pub mod toy;
#[cfg(target_os = "windows")]
pub mod tray;
#[cfg(target_os = "windows")]
pub mod win32_pet;

#[cfg(target_os = "macos")]
pub mod macos_pet;

pub fn run() {
    #[cfg(target_os = "windows")]
    win32_pet::run();

    #[cfg(target_os = "macos")]
    macos_pet::run();
}

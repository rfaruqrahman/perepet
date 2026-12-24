use std::mem::size_of;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, POINT};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos, LoadImageW, PostMessageW,
    SetForegroundWindow, TrackPopupMenuEx, HICON, IMAGE_ICON, LR_DEFAULTSIZE, MF_CHECKED,
    MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
    TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_NULL,
};

use super::assets::PetSize;
use super::prefs::MAX_PET_COUNT;
use super::toy::ToyKind;
use super::updater::{UpdateState, CURRENT_VERSION};

pub const WM_TRAY_ICON: u32 = WM_APP + 1;
const TRAY_UID: u32 = 1;

const IDM_TOGGLE_VISIBLE: u32 = 1001;
const IDM_RESET_POS: u32 = 1002;
const IDM_CALL_ALL: u32 = 1003;
const IDM_TOY_BASE: u32 = 1050;
const IDM_COUNT_BASE: u32 = 1100;
const IDM_SIZE_XS: u32 = 1020;
const IDM_SIZE_SMALL: u32 = 1021;
const IDM_SIZE_MEDIUM: u32 = 1022;
const IDM_SIZE_LARGE: u32 = 1023;
const IDM_TOGGLE_AUTOSTART: u32 = 1030;
const IDM_TOGGLE_SFX: u32 = 1035;
const IDM_TOGGLE_TYPING: u32 = 1036;
const IDM_FOCUS_STOP: u32 = 1060;
const IDM_FOCUS_25: u32 = 1061;
const IDM_FOCUS_15: u32 = 1062;
const IDM_FOCUS_50: u32 = 1063;
const IDM_UPDATE: u32 = 1040;
const IDM_QUIT: u32 = 1099;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    ToggleVisible,
    ResetPositions,
    CallAllPets,
    StartAimToy(ToyKind),
    SetPetCount(u8),
    SetPetSize(PetSize),
    StartFocus(u32),
    StopFocus,
    ToggleSfx,
    ToggleTypingBuddy,
    ToggleAutostart,
    CheckOrApplyUpdate,
    Quit,
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Native Win32 notification-area (System Tray) icon owned by the primary Perepet window.
pub struct TrayIcon {
    hwnd: HWND,
    hicon: HICON,
    added: bool,
}

impl TrayIcon {
    pub fn new(hwnd: HWND, hinstance: HINSTANCE) -> Self {
        // Resource ID #1 matches `1 ICON "icons/icon.ico"` in `app.rc`.
        let hicon = unsafe {
            LoadImageW(
                hinstance,
                1usize as *const u16,
                IMAGE_ICON,
                0,
                0,
                LR_DEFAULTSIZE,
            ) as HICON
        };

        let mut tray = Self {
            hwnd,
            hicon,
            added: false,
        };
        tray.add();
        tray
    }

    pub fn add(&mut self) {
        if self.hwnd.is_null() {
            return;
        }
        unsafe {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.hwnd;
            nid.uID = TRAY_UID;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAY_ICON;
            nid.hIcon = self.hicon;

            let tip = "Perepet";
            for (dst, src) in nid.szTip.iter_mut().zip(tip.encode_utf16()) {
                *dst = src;
            }

            if Shell_NotifyIconW(NIM_ADD, &nid) != 0 {
                self.added = true;
            }
        }
    }

    pub fn set_tooltip(&mut self, text: &str) {
        if !self.added || self.hwnd.is_null() {
            return;
        }
        unsafe {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.hwnd;
            nid.uID = TRAY_UID;
            nid.uFlags = NIF_TIP;
            for (dst, src) in nid.szTip.iter_mut().take(127).zip(text.encode_utf16()) {
                *dst = src;
            }
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    pub fn remove(&mut self) {
        if !self.added || self.hwnd.is_null() {
            return;
        }
        unsafe {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.hwnd;
            nid.uID = TRAY_UID;
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        }
        self.added = false;
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        self.remove();
        unsafe {
            if !self.hicon.is_null() {
                DestroyIcon(self.hicon);
                self.hicon = null_mut();
            }
        }
    }
}

/// Displays a clean native Windows context menu at the cursor and returns the selected action.
/// Must be called outside any `APP` RefCell borrow because `TrackPopupMenuEx` runs a nested loop.
#[allow(clippy::too_many_arguments)]
pub fn show_context_menu(
    owner_hwnd: HWND,
    pets_visible: bool,
    pet_count: u8,
    pet_size: PetSize,
    sfx_enabled: bool,
    typing_enabled: bool,
    focus_label: &str,
    focus_streak: u32,
    autostart_enabled: bool,
    update_state: &UpdateState,
) -> Option<TrayCommand> {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }

        let vis_label = to_wide(if pets_visible {
            "Hide Pets"
        } else {
            "Show Pets"
        });
        AppendMenuW(menu, MF_STRING, IDM_TOGGLE_VISIBLE as usize, vis_label.as_ptr());

        let call_label = to_wide("Call All Pets Here");
        AppendMenuW(menu, MF_STRING, IDM_CALL_ALL as usize, call_label.as_ptr());

        let reset_label = to_wide("Reset Position");
        AppendMenuW(menu, MF_STRING, IDM_RESET_POS as usize, reset_label.as_ptr());

        // Throw Snack / Toy submenu (pick item -> enters interactive desktop aim mode!)
        let toy_menu = CreatePopupMenu();
        if !toy_menu.is_null() {
            for (idx, kind) in ToyKind::ALL.into_iter().enumerate() {
                if idx == 3 {
                    AppendMenuW(toy_menu, MF_SEPARATOR, 0, null_mut());
                }
                let w = to_wide(kind.tray_label());
                AppendMenuW(toy_menu, MF_STRING, (IDM_TOY_BASE + idx as u32) as usize, w.as_ptr());
            }
            let sub_lbl = to_wide("Throw Snack / Toy");
            AppendMenuW(menu, MF_POPUP, toy_menu as usize, sub_lbl.as_ptr());
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null_mut());

        // Pet Count submenu (1..=MAX_PET_COUNT)
        let count_menu = CreatePopupMenu();
        if !count_menu.is_null() {
            for c in 1..=MAX_PET_COUNT {
                let label = if c == 1 {
                    "1 Pet".to_string()
                } else {
                    format!("{c} Pets")
                };
                let flags = MF_STRING | if pet_count == c { MF_CHECKED } else { MF_UNCHECKED };
                let w = to_wide(&label);
                AppendMenuW(
                    count_menu,
                    flags,
                    (IDM_COUNT_BASE + c as u32) as usize,
                    w.as_ptr(),
                );
            }
            let sub_lbl = to_wide("Pet Count");
            AppendMenuW(menu, MF_POPUP, count_menu as usize, sub_lbl.as_ptr());
        }

        // Pet Size submenu
        let size_menu = CreatePopupMenu();
        if !size_menu.is_null() {
            for (sz, id, label) in [
                (PetSize::ExtraSmall, IDM_SIZE_XS, "Extra Small (XS)"),
                (PetSize::Small, IDM_SIZE_SMALL, "Small (S)"),
                (PetSize::Medium, IDM_SIZE_MEDIUM, "Medium (M)"),
                (PetSize::Large, IDM_SIZE_LARGE, "Large (L)"),
            ] {
                let flags = MF_STRING | if pet_size == sz { MF_CHECKED } else { MF_UNCHECKED };
                let w = to_wide(label);
                AppendMenuW(size_menu, flags, id as usize, w.as_ptr());
            }
            let sub_lbl = to_wide("Pet Size");
            AppendMenuW(menu, MF_POPUP, size_menu as usize, sub_lbl.as_ptr());
        }

        AppendMenuW(menu, MF_SEPARATOR, 0, null_mut());

        // Focus Timer (Pomodoro) submenu
        let focus_menu = CreatePopupMenu();
        if !focus_menu.is_null() {
            let w25 = to_wide(focus_label);
            AppendMenuW(focus_menu, MF_STRING, IDM_FOCUS_25 as usize, w25.as_ptr());
            let w15 = to_wide("Start 15m Quick Focus");
            AppendMenuW(focus_menu, MF_STRING, IDM_FOCUS_15 as usize, w15.as_ptr());
            let w50 = to_wide("Start 50m Deep Focus");
            AppendMenuW(focus_menu, MF_STRING, IDM_FOCUS_50 as usize, w50.as_ptr());
            AppendMenuW(focus_menu, MF_SEPARATOR, 0, null_mut());
            let wstop = to_wide("Stop Focus Timer");
            AppendMenuW(focus_menu, MF_STRING, IDM_FOCUS_STOP as usize, wstop.as_ptr());
            let sub_lbl = to_wide(&format!("Focus Timer (Today: {focus_streak})"));
            AppendMenuW(menu, MF_POPUP, focus_menu as usize, sub_lbl.as_ptr());
        }

        let sfx_flags = MF_STRING | if sfx_enabled { MF_CHECKED } else { MF_UNCHECKED };
        let sfx_lbl = to_wide("Cozy 8-Bit Sound");
        AppendMenuW(menu, sfx_flags, IDM_TOGGLE_SFX as usize, sfx_lbl.as_ptr());

        let typ_flags = MF_STRING | if typing_enabled { MF_CHECKED } else { MF_UNCHECKED };
        let typ_lbl = to_wide("Typing Buddy Reaction");
        AppendMenuW(menu, typ_flags, IDM_TOGGLE_TYPING as usize, typ_lbl.as_ptr());

        let startup_flags = MF_STRING
            | if autostart_enabled {
                MF_CHECKED
            } else {
                MF_UNCHECKED
            };
        let startup_lbl = to_wide("Run on Windows Startup");
        AppendMenuW(
            menu,
            startup_flags,
            IDM_TOGGLE_AUTOSTART as usize,
            startup_lbl.as_ptr(),
        );

        let (update_text, update_disabled) = match update_state {
            UpdateState::Available { version, .. } => {
                (format!("Update to v{version} (1-Click)"), false)
            }
            UpdateState::Checking => ("Checking for Updates...".to_string(), true),
            UpdateState::Downloading => ("Downloading Update...".to_string(), true),
            UpdateState::UpToDate => (format!("Up to Date (v{CURRENT_VERSION})"), false),
            UpdateState::Failed(_) => ("Update Check Failed — Retry".to_string(), false),
            UpdateState::Idle => (format!("Check for Updates (v{CURRENT_VERSION})"), false),
        };
        let update_flags = MF_STRING | if update_disabled { MF_GRAYED } else { 0 };
        let update_lbl = to_wide(&update_text);
        AppendMenuW(menu, update_flags, IDM_UPDATE as usize, update_lbl.as_ptr());

        AppendMenuW(menu, MF_SEPARATOR, 0, null_mut());

        let quit_lbl = to_wide("Quit Perepet");
        AppendMenuW(menu, MF_STRING, IDM_QUIT as usize, quit_lbl.as_ptr());

        let mut pt = POINT { x: 0, y: 0 };
        let _ = GetCursorPos(&mut pt);

        // Required Win32 pattern so clicking outside the tray menu always dismisses it cleanly.
        SetForegroundWindow(owner_hwnd);
        let selected = TrackPopupMenuEx(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_RETURNCMD,
            pt.x,
            pt.y,
            owner_hwnd,
            null_mut(),
        ) as u32;
        PostMessageW(owner_hwnd, WM_NULL, 0, 0);

        // Destroying the root popup menu automatically destroys its attached submenus.
        DestroyMenu(menu);

        match selected {
            IDM_TOGGLE_VISIBLE => Some(TrayCommand::ToggleVisible),
            IDM_CALL_ALL => Some(TrayCommand::CallAllPets),
            IDM_RESET_POS => Some(TrayCommand::ResetPositions),
            id if id >= IDM_TOY_BASE && id < IDM_TOY_BASE + ToyKind::ALL.len() as u32 => {
                Some(TrayCommand::StartAimToy(ToyKind::ALL[(id - IDM_TOY_BASE) as usize]))
            }
            id if id > IDM_COUNT_BASE && id <= IDM_COUNT_BASE + MAX_PET_COUNT as u32 => {
                Some(TrayCommand::SetPetCount((id - IDM_COUNT_BASE) as u8))
            }
            IDM_SIZE_XS => Some(TrayCommand::SetPetSize(PetSize::ExtraSmall)),
            IDM_SIZE_SMALL => Some(TrayCommand::SetPetSize(PetSize::Small)),
            IDM_SIZE_MEDIUM => Some(TrayCommand::SetPetSize(PetSize::Medium)),
            IDM_SIZE_LARGE => Some(TrayCommand::SetPetSize(PetSize::Large)),
            IDM_FOCUS_STOP => Some(TrayCommand::StopFocus),
            IDM_FOCUS_25 => Some(TrayCommand::StartFocus(25)),
            IDM_FOCUS_15 => Some(TrayCommand::StartFocus(15)),
            IDM_FOCUS_50 => Some(TrayCommand::StartFocus(50)),
            IDM_TOGGLE_SFX => Some(TrayCommand::ToggleSfx),
            IDM_TOGGLE_TYPING => Some(TrayCommand::ToggleTypingBuddy),
            IDM_TOGGLE_AUTOSTART => Some(TrayCommand::ToggleAutostart),
            IDM_UPDATE => Some(TrayCommand::CheckOrApplyUpdate),
            IDM_QUIT => Some(TrayCommand::Quit),
            _ => None,
        }
    }
}

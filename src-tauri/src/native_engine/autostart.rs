use std::ptr::null_mut;

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
};

const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "Perepet";

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Checks whether Perepet is registered in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
pub fn is_enabled() -> bool {
    unsafe {
        let subkey = to_wide(RUN_SUBKEY);
        let name = to_wide(VALUE_NAME);
        let mut hkey: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey)
            != ERROR_SUCCESS
        {
            return false;
        }
        let mut reg_type: u32 = 0;
        let mut data_len: u32 = 0;
        let status = RegQueryValueExW(
            hkey,
            name.as_ptr(),
            null_mut(),
            &mut reg_type,
            null_mut(),
            &mut data_len,
        );
        RegCloseKey(hkey);
        status == ERROR_SUCCESS && reg_type == REG_SZ && data_len > 2
    }
}

/// Enables or disables per-user Windows sign-in autostart (zero UAC admin prompt required).
/// Returns the verified new state.
pub fn set_enabled(enable: bool) -> bool {
    unsafe {
        let subkey = to_wide(RUN_SUBKEY);
        let name = to_wide(VALUE_NAME);
        let mut hkey: HKEY = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        ) != ERROR_SUCCESS
        {
            return is_enabled();
        }

        if enable {
            if let Ok(exe_path) = std::env::current_exe() {
                let cmd = format!("\"{}\"", exe_path.to_string_lossy());
                let wide = to_wide(&cmd);
                let byte_len = (wide.len() * std::mem::size_of::<u16>()) as u32;
                let _ = RegSetValueExW(
                    hkey,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    wide.as_ptr() as *const u8,
                    byte_len,
                );
            }
        } else {
            let _ = RegDeleteValueW(hkey, name.as_ptr());
        }

        RegCloseKey(hkey);
    }
    is_enabled()
}

pub fn toggle() -> bool {
    let next = !is_enabled();
    set_enabled(next)
}

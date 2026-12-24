#[cfg(target_os = "windows")]
mod platform {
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
}

#[cfg(target_os = "macos")]
mod platform {
    use std::fs;
    use std::path::PathBuf;

    const PLIST_LABEL: &str = "com.koorstudio.perepet";

    fn plist_path() -> Option<PathBuf> {
        std::env::var_os("HOME").map(PathBuf::from).map(|home| {
            home.join("Library")
                .join("LaunchAgents")
                .join(format!("{PLIST_LABEL}.plist"))
        })
    }

    fn xml_escape(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }

    pub fn is_enabled() -> bool {
        plist_path().map_or(false, |p| p.exists())
    }

    pub fn set_enabled(enable: bool) -> bool {
        let Some(path) = plist_path() else {
            return false;
        };
        if enable {
            if let Ok(exe) = std::env::current_exe() {
                if let Some(parent) = path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let exe_xml = xml_escape(&exe.to_string_lossy());
                let plist = format!(
                    r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{PLIST_LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{exe_xml}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <false/>
</dict>
</plist>
"#
                );
                let _ = fs::write(&path, plist);
            }
        } else {
            let _ = fs::remove_file(&path);
        }
        is_enabled()
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
mod platform {
    pub fn is_enabled() -> bool {
        false
    }
    pub fn set_enabled(_enable: bool) -> bool {
        false
    }
}

pub fn is_enabled() -> bool {
    platform::is_enabled()
}

pub fn set_enabled(enable: bool) -> bool {
    platform::set_enabled(enable)
}

pub fn toggle() -> bool {
    set_enabled(!is_enabled())
}

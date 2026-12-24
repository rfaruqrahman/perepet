use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_MANIFEST_URL: &str =
    "https://github.com/rfaruqrahman/perepet/releases/latest/download/latest.json";

const MAX_MANIFEST_BYTES: usize = 64 * 1024; // 64 KB
const MAX_BINARY_BYTES: usize = 16 * 1024 * 1024; // 16 MB safety cap

#[derive(Debug, Clone, Deserialize)]
struct RawUpdateManifest {
    version: String,
    download_url: String,
    sha256: String,
    #[serde(default)]
    macos_download_url: Option<String>,
    #[serde(default)]
    macos_sha256: Option<String>,
    #[serde(default)]
    notes: String,
}

#[derive(Debug, Clone)]
pub struct UpdateManifest {
    pub version: String,
    pub download_url: String,
    pub sha256: String,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available {
        version: String,
        download_url: String,
        sha256: String,
        notes: String,
    },
    Downloading,
    Failed(String),
}

impl UpdateState {
    pub fn available_version(&self) -> Option<&str> {
        match self {
            UpdateState::Available { version, .. } => Some(version.as_str()),
            _ => None,
        }
    }
}

pub enum UpdateEvent {
    CheckFinished(Result<Option<UpdateManifest>, String>),
    DownloadReady(Result<PathBuf, String>),
}

/// Removes leftover `<exe>.old` / `<exe>.new` created during a previous atomic self-update.
pub fn cleanup_old_binary_on_startup() {
    if let Ok(exe) = std::env::current_exe() {
        let old = append_ext(&exe, "old");
        let staged = append_ext(&exe, "new");
        if staged.exists() {
            let _ = fs::remove_file(&staged);
        }
        if old.exists() && fs::remove_file(&old).is_err() {
            std::thread::spawn(move || {
                for _ in 0..20 {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    if !old.exists() || fs::remove_file(&old).is_ok() {
                        break;
                    }
                }
            });
        }
    }
}

pub fn manifest_url() -> String {
    std::env::var("PEREPET_UPDATE_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_MANIFEST_URL.to_string())
}

/// Checks GitHub Releases (or `PEREPET_UPDATE_URL`) for a newer SemVer release for the active OS.
pub fn check_for_update() -> Result<Option<UpdateManifest>, String> {
    let url = manifest_url();
    let allow_local_http = std::env::var("PEREPET_UPDATE_URL").is_ok();
    validate_url(&url, allow_local_http)?;

    let body = http_get_bytes(&url, MAX_MANIFEST_BYTES)?;
    let raw: RawUpdateManifest =
        serde_json::from_slice(&body).map_err(|e| format!("Invalid manifest JSON: {e}"))?;

    let (download_url, sha256) = {
        #[cfg(target_os = "macos")]
        {
            match (raw.macos_download_url, raw.macos_sha256) {
                (Some(u), Some(h)) if !u.trim().is_empty() && !h.trim().is_empty() => (u, h),
                _ => return Ok(None),
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (&raw.macos_download_url, &raw.macos_sha256);
            (raw.download_url, raw.sha256)
        }
    };

    validate_url(&download_url, allow_local_http)?;
    let clean_hash = sha256.trim().to_ascii_lowercase();
    if clean_hash.len() != 64 || !clean_hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Manifest missing valid SHA-256 checksum".to_string());
    }

    if is_newer_version(&raw.version, CURRENT_VERSION) {
        Ok(Some(UpdateManifest {
            version: raw.version.trim().trim_start_matches('v').to_string(),
            download_url,
            sha256: clean_hash,
            notes: raw.notes,
        }))
    } else {
        Ok(None)
    }
}

/// Downloads the updated binary, verifies executable magic + SHA-256, and writes `<exe>.new`.
pub fn download_and_verify_update(
    download_url: &str,
    expected_sha256: &str,
) -> Result<PathBuf, String> {
    let allow_local_http = std::env::var("PEREPET_UPDATE_URL").is_ok();
    validate_url(download_url, allow_local_http)?;

    let bytes = http_get_bytes(download_url, MAX_BINARY_BYTES)?;
    verify_binary_header(&bytes)?;

    let actual = sha256_hex(&bytes);
    if !actual.eq_ignore_ascii_case(expected_sha256.trim()) {
        return Err(format!(
            "SHA-256 mismatch (expected {}, got {})",
            expected_sha256, actual
        ));
    }

    let exe = std::env::current_exe().map_err(|e| format!("Cannot resolve exe path: {e}"))?;
    let staged = append_ext(&exe, "new");
    fs::write(&staged, &bytes).map_err(|e| format!("Cannot write staged update: {e}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&staged, fs::Permissions::from_mode(0o755));
    }

    Ok(staged)
}

fn verify_binary_header(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() < 1024 {
        return Err("Downloaded binary is unexpectedly small".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        if bytes[0] != b'M' || bytes[1] != b'Z' {
            return Err("Downloaded file is not a valid Windows executable".to_string());
        }
    }
    #[cfg(target_os = "macos")]
    {
        let magic = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let valid = matches!(
            magic,
            0xCAFE_BABE | 0xBEBA_FECA | 0xFEED_FACF | 0xCFFA_EDFE | 0xFEED_FACE | 0xCEFA_EDFE
        );
        if !valid {
            return Err("Downloaded file is not a valid macOS Mach-O binary".to_string());
        }
    }
    Ok(())
}

/// Atomically swaps `<exe>` with the verified `<exe>.new` and relaunches the updated binary.
pub fn apply_staged_and_relaunch(staged_path: &Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("Cannot resolve exe path: {e}"))?;
    let old = append_ext(&exe, "old");

    let _ = fs::remove_file(&old);
    fs::rename(&exe, &old).map_err(|e| format!("Failed to park current binary: {e}"))?;

    if let Err(err) = fs::rename(staged_path, &exe) {
        let _ = fs::rename(&old, &exe);
        return Err(format!("Failed to activate updated binary: {err}"));
    }

    #[cfg(target_os = "macos")]
    {
        // Re-sign ad-hoc on Apple Silicon and relaunch `.app` bundle cleanly if inside one
        let _ = Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-"])
            .arg(&exe)
            .status();
        if let Some(app_bundle) = find_enclosing_app_bundle(&exe) {
            Command::new("/usr/bin/open")
                .arg("-n")
                .arg(app_bundle)
                .args(["--args", "--updated"])
                .spawn()
                .map_err(|e| format!("Updated binary swapped, failed to relaunch app: {e}"))?;
            return Ok(());
        }
    }

    Command::new(&exe)
        .arg("--updated")
        .spawn()
        .map_err(|e| format!("Updated binary swapped, failed to relaunch: {e}"))?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn find_enclosing_app_bundle(exe: &Path) -> Option<PathBuf> {
    let macos_dir = exe.parent()?;
    if macos_dir.file_name()? != "MacOS" {
        return None;
    }
    let contents_dir = macos_dir.parent()?;
    if contents_dir.file_name()? != "Contents" {
        return None;
    }
    let bundle = contents_dir.parent()?;
    if bundle.extension()? == "app" {
        Some(bundle.to_path_buf())
    } else {
        None
    }
}

fn append_ext(path: &Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(".");
    os.push(suffix);
    PathBuf::from(os)
}

fn validate_url(url: &str, allow_local_http: bool) -> Result<(), String> {
    if url.starts_with("https://") {
        return Ok(());
    }
    if allow_local_http
        && (url.starts_with("http://127.0.0.1:") || url.starts_with("http://localhost:"))
    {
        return Ok(());
    }
    Err("Update URL must use HTTPS".to_string())
}

fn parse_semver(s: &str) -> Option<(u64, u64, u64)> {
    let clean = s.trim().trim_start_matches('v').split('-').next()?;
    let mut parts = clean.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(remote: &str, current: &str) -> bool {
    match (parse_semver(remote), parse_semver(current)) {
        (Some(r), Some(c)) => r > c,
        _ => false,
    }
}

#[cfg(target_os = "windows")]
fn http_get_bytes(url: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpCrackUrl, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetTimeouts, URL_COMPONENTS,
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER,
        WINHTTP_QUERY_STATUS_CODE,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe {
        let url_wide = to_wide(url);
        let mut host_buf = vec![0u16; 256];
        let mut path_buf = vec![0u16; 2048];
        let mut comps: URL_COMPONENTS = std::mem::zeroed();
        comps.dwStructSize = size_of::<URL_COMPONENTS>() as u32;
        comps.lpszHostName = host_buf.as_mut_ptr();
        comps.dwHostNameLength = host_buf.len() as u32;
        comps.lpszUrlPath = path_buf.as_mut_ptr();
        comps.dwUrlPathLength = path_buf.len() as u32;

        if WinHttpCrackUrl(url_wide.as_ptr(), 0, 0, &mut comps) == 0 {
            return Err("Invalid URL format".to_string());
        }

        let host_len = comps.dwHostNameLength as usize;
        host_buf.truncate(host_len);
        host_buf.push(0);

        let path_len = comps.dwUrlPathLength as usize;
        path_buf.truncate(path_len);
        if path_buf.is_empty() {
            path_buf.push('/' as u16);
        }
        path_buf.push(0);

        let is_https = comps.nScheme == 2;
        let port = comps.nPort;

        let ua = to_wide(&format!("Perepet/{CURRENT_VERSION}"));
        let session = WinHttpOpen(
            ua.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }
        let _ = WinHttpSetTimeouts(session, 8000, 8000, 10000, 20000);

        let conn = WinHttpConnect(session, host_buf.as_ptr(), port, 0);
        if conn.is_null() {
            WinHttpCloseHandle(session);
            return Err("WinHttpConnect failed".to_string());
        }

        let verb = to_wide("GET");
        let flags = if is_https { WINHTTP_FLAG_SECURE } else { 0 };
        let req = WinHttpOpenRequest(
            conn,
            verb.as_ptr(),
            path_buf.as_ptr(),
            null(),
            null(),
            null(),
            flags,
        );
        if req.is_null() {
            WinHttpCloseHandle(conn);
            WinHttpCloseHandle(session);
            return Err("WinHttpOpenRequest failed".to_string());
        }

        let result = (|| -> Result<Vec<u8>, String> {
            let hdrs = to_wide("Cache-Control: no-cache\r\n");
            if WinHttpSendRequest(req, hdrs.as_ptr(), u32::MAX, null(), 0, 0, 0) == 0 {
                return Err("Network request failed".to_string());
            }

            if WinHttpReceiveResponse(req, null_mut()) == 0 {
                return Err("No HTTP response received".to_string());
            }

            let mut status_code: u32 = 0;
            let mut status_len: u32 = size_of::<u32>() as u32;
            if WinHttpQueryHeaders(
                req,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                &mut status_code as *mut u32 as *mut c_void,
                &mut status_len,
                null_mut(),
            ) == 0
            {
                return Err("Failed to read HTTP status".to_string());
            }
            if status_code != 200 {
                return Err(format!("HTTP {status_code}"));
            }

            let mut out = Vec::with_capacity(8192);
            loop {
                let mut avail: u32 = 0;
                if WinHttpQueryDataAvailable(req, &mut avail) == 0 {
                    return Err("WinHttpQueryDataAvailable failed".to_string());
                }
                if avail == 0 {
                    break;
                }
                let to_read = (avail as usize).min(65536);
                if out.len() + to_read > max_bytes {
                    return Err("Download exceeds safety size limit".to_string());
                }
                let start = out.len();
                out.resize(start + to_read, 0);
                let mut read: u32 = 0;
                if WinHttpReadData(
                    req,
                    out[start..].as_mut_ptr() as *mut c_void,
                    to_read as u32,
                    &mut read,
                ) == 0
                {
                    return Err("WinHttpReadData failed".to_string());
                }
                out.truncate(start + read as usize);
                if read == 0 {
                    break;
                }
            }
            Ok(out)
        })();

        WinHttpCloseHandle(req);
        WinHttpCloseHandle(conn);
        WinHttpCloseHandle(session);
        result
    }
}

#[cfg(not(target_os = "windows"))]
fn http_get_bytes(url: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    let output = Command::new("/usr/bin/curl")
        .args([
            "-fsSL",
            "--max-time",
            "25",
            "--max-filesize",
            &max_bytes.to_string(),
            "-A",
            &format!("Perepet/{CURRENT_VERSION}"),
            "-H",
            "Cache-Control: no-cache",
            url,
        ])
        .output()
        .map_err(|e| format!("Failed to launch curl: {e}"))?;

    if !output.status.success() {
        return Err(format!("HTTP fetch failed (curl exit {:?})", output.status.code()));
    }
    if output.stdout.len() > max_bytes {
        return Err("Download exceeds safety size limit".to_string());
    }
    Ok(output.stdout)
}

/// Compact FIPS 180-4 SHA-256 implementation (zero external crypto crates).
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];

    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for block in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut hex = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{word:08x}");
    }
    hex
}

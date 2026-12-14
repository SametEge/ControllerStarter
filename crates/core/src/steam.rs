//! Steam installation discovery, `libraryfolders.vdf` parsing, launch & shutdown.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::logging::Logger;

/// Resolves `steam.exe` from an explicit config path, Windows registry keys,
/// or standard Program Files fallback locations.
#[must_use]
pub fn resolve_steam_exe(configured: &str) -> Option<PathBuf> {
    let trimmed = configured.trim();
    if !trimmed.is_empty() {
        let candidate = PathBuf::from(trimmed.replace('/', r"\"));
        if candidate.is_file() {
            return Some(canonical_or_self(candidate));
        }
    }

    for candidate in registry_steam_candidates()
        .into_iter()
        .chain(default_steam_candidates())
    {
        if candidate.is_file() {
            return Some(canonical_or_self(candidate));
        }
    }

    None
}

fn canonical_or_self(path: PathBuf) -> PathBuf {
    fs::canonicalize(&path)
        .map(strip_extended_prefix)
        .unwrap_or(path)
}

/// Strips Windows `\\?\` verbatim path prefix produced by `fs::canonicalize`.
#[must_use]
pub fn strip_extended_prefix(path: PathBuf) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        path
    }
}

fn default_steam_candidates() -> [PathBuf; 2] {
    [
        PathBuf::from(r"C:\Program Files (x86)\Steam\steam.exe"),
        PathBuf::from(r"C:\Program Files\Steam\steam.exe"),
    ]
}

fn registry_steam_candidates() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

        let mut out = Vec::new();
        if let Some(exe) = read_reg_string(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamExe") {
            out.push(PathBuf::from(exe.replace('/', r"\")));
        }
        if let Some(dir) = read_reg_string(
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Valve\Steam",
            "InstallPath",
        ) {
            out.push(PathBuf::from(dir.replace('/', r"\")).join("steam.exe"));
        }
        if let Some(dir) =
            read_reg_string(HKEY_LOCAL_MACHINE, r"SOFTWARE\Valve\Steam", "InstallPath")
        {
            out.push(PathBuf::from(dir.replace('/', r"\")).join("steam.exe"));
        }
        out
    }

    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[cfg(windows)]
pub(crate) fn read_reg_string(
    root: windows_sys::Win32::System::Registry::HKEY,
    subkey: &str,
    value_name: &str,
) -> Option<String> {
    use windows_sys::Win32::System::Registry::{
        HKEY, KEY_READ, REG_EXPAND_SZ, REG_SZ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
    };

    use crate::paths::to_wide_null;

    let subkey_w = to_wide_null(subkey);
    let value_w = to_wide_null(value_name);
    let mut hkey: HKEY = std::ptr::null_mut();

    // SAFETY: Wide strings are null-terminated and valid for the duration of the call.
    let status = unsafe { RegOpenKeyExW(root, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) };
    if status != 0 || hkey.is_null() {
        return None;
    }

    let mut reg_type: u32 = 0;
    let mut byte_len: u32 = 0;
    // SAFETY: Querying required buffer size first.
    let size_status = unsafe {
        RegQueryValueExW(
            hkey,
            value_w.as_ptr(),
            std::ptr::null_mut(),
            &mut reg_type,
            std::ptr::null_mut(),
            &mut byte_len,
        )
    };
    if size_status != 0 || byte_len == 0 || (reg_type != REG_SZ && reg_type != REG_EXPAND_SZ) {
        // SAFETY: `hkey` was opened by `RegOpenKeyExW`.
        unsafe {
            RegCloseKey(hkey);
        }
        return None;
    }

    let u16_len = (byte_len as usize).div_ceil(2);
    let mut buf = vec![0u16; u16_len];
    let mut actual_len = (buf.len() * 2) as u32;
    // SAFETY: `buf` has space for `actual_len` bytes.
    let read_status = unsafe {
        RegQueryValueExW(
            hkey,
            value_w.as_ptr(),
            std::ptr::null_mut(),
            &mut reg_type,
            buf.as_mut_ptr().cast::<u8>(),
            &mut actual_len,
        )
    };
    // SAFETY: `hkey` was opened by `RegOpenKeyExW`.
    unsafe {
        RegCloseKey(hkey);
    }

    if read_status != 0 {
        return None;
    }

    let trimmed_len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let text = String::from_utf16_lossy(&buf[..trimmed_len])
        .trim()
        .to_owned();
    if text.is_empty() { None } else { Some(text) }
}

/// Parses `"path" "..."` entries from Valve's `libraryfolders.vdf` text.
///
/// Handles escaped double-backslashes (`D:\\SteamLibrary`), mixed whitespace,
/// and quotes without requiring a regex crate.
#[must_use]
pub fn parse_library_folders_vdf(vdf_content: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();

    for line in vdf_content.lines() {
        let trimmed = line.trim();
        let Some((key, value)) = parse_vdf_kv_pair(trimmed) else {
            continue;
        };
        if key.eq_ignore_ascii_case("path") && !value.is_empty() {
            let unescaped = value.replace(r"\\", r"\").replace('/', r"\");
            let candidate = PathBuf::from(unescaped);
            if !paths.iter().any(|existing: &PathBuf| {
                existing
                    .to_string_lossy()
                    .eq_ignore_ascii_case(&candidate.to_string_lossy())
            }) {
                paths.push(candidate);
            }
        }
    }

    paths
}

fn parse_vdf_kv_pair(line: &str) -> Option<(String, String)> {
    let mut chars = line.chars();
    if chars.next()? != '"' {
        return None;
    }

    let key = read_quoted(&mut chars)?;
    // Skip whitespace between key and value.
    let mut next_ch = None;
    for ch in chars.by_ref() {
        if !ch.is_whitespace() {
            next_ch = Some(ch);
            break;
        }
    }
    if next_ch != Some('"') {
        return None;
    }

    let value = read_quoted(&mut chars)?;
    Some((key, value))
}

fn read_quoted(chars: &mut std::str::Chars<'_>) -> Option<String> {
    let mut out = String::new();
    let mut escaped = false;

    for ch in chars.by_ref() {
        if escaped {
            out.push('\\');
            out.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '"' {
            return Some(out);
        }
        out.push(ch);
    }

    None
}

/// Returns every existing `<library>\steamapps\common\` directory (lowercase,
/// normalized, deduplicated, guaranteed trailing backslash) for safe prefix
/// matching against running executable paths.
#[must_use]
pub fn steam_library_game_dirs(steam_exe: Option<&Path>) -> Vec<String> {
    let Some(steam_root) = steam_exe.and_then(Path::parent) else {
        return Vec::new();
    };

    let mut roots = vec![steam_root.to_path_buf()];
    let vdf_path = steam_root.join("steamapps").join("libraryfolders.vdf");
    if let Ok(content) = fs::read_to_string(&vdf_path) {
        for lib in parse_library_folders_vdf(&content) {
            roots.push(lib);
        }
    }

    let mut dirs = Vec::new();
    for root in roots {
        let common = root.join("steamapps").join("common");
        if common.is_dir() {
            let resolved = canonical_or_self(common);
            let mut norm = resolved
                .to_string_lossy()
                .trim_end_matches(['\\', '/'])
                .to_ascii_lowercase();
            norm.push('\\');
            if !dirs.contains(&norm) {
                dirs.push(norm);
            }
        }
    }

    dirs
}

/// Launches Steam (or opens Big Picture via `steam://open/bigpicture` if Steam
/// is already running and `-bigpicture` is configured).
pub fn launch_steam(
    steam_exe: Option<&Path>,
    launch_args: &[String],
    steam_already_running: bool,
    logger: &Logger,
) -> bool {
    let Some(exe) = steam_exe else {
        logger.error("Steam executable not found, cannot launch.");
        return false;
    };

    let wants_big_picture = launch_args
        .iter()
        .any(|arg| arg.eq_ignore_ascii_case("-bigpicture"));

    if steam_already_running {
        logger.info("Steam is already running.");
        if wants_big_picture {
            if open_shell_uri("steam://open/bigpicture") {
                logger.info("Big Picture requested via steam://open/bigpicture.");
            } else {
                logger.warn("Could not open steam://open/bigpicture URI.");
            }
        }
        return true;
    }

    let filtered: Vec<&str> = launch_args
        .iter()
        .map(String::as_str)
        .filter(|arg| !arg.trim().is_empty())
        .collect();

    if filtered.is_empty() {
        logger.info(&format!("Launching Steam: {}", exe.display()));
    } else {
        logger.info(&format!(
            "Launching Steam: {} {}",
            exe.display(),
            filtered.join(" ")
        ));
    }

    match Command::new(exe).args(&filtered).spawn() {
        Ok(_) => true,
        Err(err) => {
            logger.error(&format!("Steam could not be launched: {err}"));
            false
        }
    }
}

/// Sends Valve's clean shutdown signal (`steam.exe -shutdown`).
pub fn request_steam_shutdown(steam_exe: Option<&Path>, logger: &Logger) {
    let Some(exe) = steam_exe else {
        logger.warn("Steam executable unknown, cannot request a clean shutdown.");
        return;
    };

    logger.info("Requesting Steam shutdown (steam.exe -shutdown).");
    if let Err(err) = Command::new(exe).arg("-shutdown").spawn() {
        logger.warn(&format!("Steam shutdown request failed: {err}"));
    }
}

/// Opens a file path or URI (e.g., `steam://open/bigpicture` or log file) with the Windows shell.
pub fn open_shell_uri(target: &str) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        use crate::paths::to_wide_null;

        let op = to_wide_null("open");
        let file = to_wide_null(target);
        // SAFETY: Both pointers are null-terminated UTF-16 strings.
        let rc = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        (rc as isize) > 32
    }

    #[cfg(not(windows))]
    {
        let _ = target;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multi_drive_libraryfolders_vdf_with_escaped_backslashes() {
        let sample = r#"
"libraryfolders"
{
    "0"
    {
        "path"      "C:\\Program Files (x86)\\Steam"
        "label"     ""
    }
    "1"
    {
        "path"      "D:\\SteamLibrary"
        "label"     "Games"
    }
    "2"
    {
        "path"      "d:\\steamlibrary"
    }
}
"#;

        let libs = parse_library_folders_vdf(sample);
        assert_eq!(libs.len(), 2);
        assert_eq!(libs[0], PathBuf::from(r"C:\Program Files (x86)\Steam"));
        assert_eq!(libs[1], PathBuf::from(r"D:\SteamLibrary"));
    }

    #[test]
    fn malformed_vdf_returns_empty_without_panicking() {
        let libs = parse_library_folders_vdf("\"path\" \"unterminated\n{}junk");
        assert!(libs.is_empty());
    }
}

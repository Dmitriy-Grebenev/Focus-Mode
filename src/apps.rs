//! Cross-platform discovery of installed applications.

use serde::{Deserialize, Serialize};

/// A discovered application.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppEntry {
    pub name: String,
    /// Canonical path to the executable (the value we monitor for).
    pub exec: String,
}

/// Canonicalize a path so both the app list and the process monitor agree.
///
/// On Windows the comparison is case-insensitive, registry values may be
/// quoted and contain `%ENV%` variables, and canonical paths come back with a
/// `\\?\` verbatim prefix — all of that is normalized here.
pub fn normalize_exec(path: &str) -> String {
    #[cfg(target_os = "windows")]
    {
        let cleaned = clean_windows_path(path);
        let resolved = if let Ok(c) = std::fs::canonicalize(&cleaned) {
            c.to_string_lossy().to_string()
        } else {
            cleaned
        };
        strip_verbatim(&resolved).to_lowercase()
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(c) = std::fs::canonicalize(path) {
            return c.to_string_lossy().to_string();
        }
        path.to_string()
    }
}

#[cfg(target_os = "windows")]
fn clean_windows_path(path: &str) -> String {
    let mut path = path.trim().trim_matches('"').trim().to_string();
    // Registry `DisplayIcon` values often end with an icon index: "app.exe,0".
    // Only strip a comma suffix if it really looks like an index, so folder
    // names containing commas are preserved.
    if let Some((head, index)) = path.rsplit_once(',') {
        let index = index.trim();
        if !head.is_empty()
            && !index.is_empty()
            && index.chars().all(|c| c.is_ascii_digit() || c == '-')
        {
            path = head.trim().trim_matches('"').trim().to_string();
        }
    }
    expand_windows_env(&path)
}

#[cfg(target_os = "windows")]
fn expand_windows_env(input: &str) -> String {
    let mut out = String::new();
    let mut rest = input;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        match rest[start + 1..].find('%') {
            Some(end) => {
                let name = &rest[start + 1..start + 1 + end];
                match std::env::var(name) {
                    Ok(value) => out.push_str(&value),
                    Err(_) => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &rest[start + 1 + end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(target_os = "windows")]
fn strip_verbatim(path: &str) -> String {
    if let Some(rest) = path.strip_prefix("\\\\?\\UNC\\") {
        format!("\\\\{}", rest)
    } else if let Some(rest) = path.strip_prefix("\\\\?\\") {
        rest.to_string()
    } else {
        path.to_string()
    }
}

/// A human-readable name derived from an executable path.
pub fn name_from_exec(path: &str) -> String {
    let file = path.rsplit(|c| c == '\\' || c == '/').next().unwrap_or(path);
    let stem = match file.rsplit_once('.') {
        Some((stem, _ext)) if !stem.is_empty() => stem,
        _ => file,
    };
    let mut chars = stem.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => stem.to_string(),
    }
}

/// Discover installed apps, keeping previously selected ones that are not
/// discoverable right now (portable apps, or apps that were picked while
/// running). Without this, blocking them would silently stop working.
pub fn discover_with_checked(checked: &std::collections::HashSet<String>) -> Vec<AppEntry> {
    let mut apps = discover_apps();
    for exec in checked {
        if apps.iter().any(|a| &a.exec == exec) {
            continue;
        }
        if std::path::Path::new(exec).exists() {
            apps.push(AppEntry {
                name: name_from_exec(exec),
                exec: exec.clone(),
            });
        }
    }
    // Keep a single entry per executable (discovered entries win).
    apps.sort_by(|a, b| a.exec.cmp(&b.exec));
    apps.dedup_by(|a, b| a.exec == b.exec);
    apps
}

/// Discover installed applications for the current platform.
pub fn discover_apps() -> Vec<AppEntry> {
    #[cfg(target_os = "linux")]
    {
        linux::discover()
    }
    #[cfg(target_os = "macos")]
    {
        macos::discover()
    }
    #[cfg(target_os = "windows")]
    {
        windows::discover()
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "macos",
        target_os = "windows"
    )))]
    {
        Vec::new()
    }
}

// ---------------------------------------------------------------------------
// Linux — parse .desktop files.
// ---------------------------------------------------------------------------
#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    pub fn discover() -> Vec<AppEntry> {
        let mut dirs: Vec<PathBuf> = vec![PathBuf::from("/usr/share/applications")];
        if let Some(d) = dirs::data_dir() {
            dirs.push(d.join("applications"));
        }
        if let Some(h) = dirs::home_dir() {
            dirs.push(h.join(".local/share/applications"));
        }

        let mut map: BTreeMap<String, AppEntry> = BTreeMap::new();
        for dir in dirs {
            let rd = match std::fs::read_dir(&dir) {
                Ok(r) => r,
                Err(_) => continue,
            };
            for entry in rd.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                    continue;
                }
                if let Some(app) = parse_desktop(&path) {
                    map.entry(app.exec.clone()).or_insert(app);
                }
            }
        }

        let mut apps: Vec<AppEntry> = map.into_values().collect();
        apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        apps
    }

    fn parse_desktop(path: &Path) -> Option<AppEntry> {
        let content = std::fs::read_to_string(path).ok()?;
        if content.contains("NoDisplay=true") || content.contains("Hidden=true") {
            return None;
        }

        let mut name: Option<String> = None;
        let mut exec: Option<String> = None;
        let mut in_desktop_entry = false;

        for line in content.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                in_desktop_entry = line.contains("Desktop Entry");
                continue;
            }
            if !in_desktop_entry {
                continue;
            }
            if name.is_none() {
                if let Some(v) = line.strip_prefix("Name=") {
                    name = Some(v.trim().to_string());
                }
            }
            if let Some(v) = line.strip_prefix("Exec=") {
                exec = Some(v.trim().to_string());
            } else if let Some(v) = line.strip_prefix("Type=") {
                if v.trim() != "Application" {
                    return None;
                }
            }
        }

        let name = name.filter(|s| !s.is_empty())?;
        let exec = exec?;
        if exec.is_empty() {
            return None;
        }

        let cmd = strip_field_codes(&exec);
        let first = cmd.split_whitespace().next()?;
        let resolved = find_in_path(first)?;
        let resolved = normalize_exec(&resolved.to_string_lossy());
        if is_excluded(&resolved) {
            return None;
        }
        Some(AppEntry { name, exec: resolved })
    }

    /// Remove `%U`, `%f`, `%c`, etc. field codes from a desktop Exec line.
    fn strip_field_codes(s: &str) -> String {
        let mut out = String::new();
        for tok in s.split_whitespace() {
            if tok.len() == 2 && tok.starts_with('%') {
                continue;
            }
            out.push_str(tok);
            out.push(' ');
        }
        out.trim().to_string()
    }

    fn find_in_path(cmd: &str) -> Option<PathBuf> {
        let cmd = cmd.trim_matches('"').trim_matches('\'');
        let p = Path::new(cmd);
        if p.is_absolute() {
            return if p.exists() { Some(p.to_path_buf()) } else { None };
        }
        let path = std::env::var("PATH").unwrap_or_default();
        for dir in path.split(':') {
            if dir.is_empty() {
                continue;
            }
            let candidate = Path::new(dir).join(cmd);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }

    fn is_excluded(p: &str) -> bool {
        ["/bin/sh", "/bin/bash", "/usr/bin/env", "python", "dbus-launch", "/bin/csh"]
            .iter()
            .any(|e| p.contains(e))
    }
}

// ---------------------------------------------------------------------------
// macOS — scan .app bundles and read Info.plist.
// ---------------------------------------------------------------------------
#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use std::path::{Path, PathBuf};

    pub fn discover() -> Vec<AppEntry> {
        let mut dirs = vec![
            PathBuf::from("/Applications"),
            PathBuf::from("/System/Applications"),
        ];
        if let Some(h) = dirs::home_dir() {
            dirs.push(h.join("Applications"));
        }

        let mut apps = Vec::new();
        for dir in dirs {
            let rd = match std::fs::read_dir(&dir) {
                Ok(r) => r,
                Err(_) => continue,
            };
            for entry in rd.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("app") {
                    continue;
                }
                if let Some(app) = parse_app(&path) {
                    apps.push(app);
                }
            }
        }
        apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        apps.dedup_by(|a, b| a.exec == b.exec);
        apps
    }

    fn parse_app(app_path: &Path) -> Option<AppEntry> {
        let plist_path = app_path.join("Contents/Info.plist");
        let value = plist::Value::from_file(&plist_path).ok()?;
        let dict = value.as_dictionary()?;

        let name = dict
            .get("CFBundleDisplayName")
            .or_else(|| dict.get("CFBundleName"))
            .and_then(|v| v.as_string())
            .map(|s| s.to_string())?;

        let exec_name = dict.get("CFBundleExecutable")?.as_string()?.to_string();
        let exec = app_path.join("Contents/MacOS").join(exec_name);
        if !exec.exists() {
            return None;
        }
        Some(AppEntry {
            name,
            exec: exec.to_string_lossy().to_string(),
        })
    }
}

// ---------------------------------------------------------------------------
// Windows — registry App Paths + Uninstall entries.
// ---------------------------------------------------------------------------
#[cfg(target_os = "windows")]
mod windows {
    use super::*;
    use sysinfo::{Pid, ProcessesToUpdate, System};
    use winreg::enums::*;
    use winreg::RegKey;

    pub fn discover() -> Vec<AppEntry> {
        let mut apps = Vec::new();

        // 1. Registered "App Paths" map a name to an exe path directly.
        //    Check both machine-wide and per-user installs.
        for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
            let key = match RegKey::predef(hive)
                .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\App Paths")
            {
                Ok(key) => key,
                Err(_) => continue,
            };
            for sub in key.enum_keys().flatten() {
                let Ok(sk) = key.open_subkey(&sub) else {
                    continue;
                };
                let raw: String = sk.get_value("").unwrap_or_default();
                if let Some(exec) = exe_from_registry(&raw) {
                    let name = display_name(&sub);
                    apps.push(AppEntry { name, exec });
                }
            }
        }

        // 2. Uninstall entries expose DisplayName + DisplayIcon (exe path).
        let roots = [
            (HKEY_LOCAL_MACHINE, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
            (
                HKEY_LOCAL_MACHINE,
                r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
            ),
            (HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
        ];
        for (hive, path) in roots {
            let Ok(key) = RegKey::predef(hive).open_subkey(path) else {
                continue;
            };
            for sub in key.enum_keys().flatten() {
                let Ok(sk) = key.open_subkey(&sub) else {
                    continue;
                };
                let name: String = sk.get_value("DisplayName").unwrap_or_default();
                let icon: String = sk.get_value("DisplayIcon").unwrap_or_default();
                if name.trim().is_empty() {
                    continue;
                }
                if let Some(exec) = exe_from_registry(&icon) {
                    if is_installer(&exec) {
                        continue;
                    }
                    apps.push(AppEntry { name, exec });
                }
            }
        }

        // 3. Apps that are currently running with a visible window. This
        //    covers applications whose registry entries are missing or point
        //    at an updater instead of the real executable (Electron apps etc.).
        let own_exe = std::env::current_exe()
            .map(|p| normalize_exec(&p.to_string_lossy()))
            .unwrap_or_default();
        let mut system = System::new();
        system.refresh_processes(ProcessesToUpdate::All, true);
        for pid in crate::sys::visible_window_pids() {
            let Some(process) = system.process(Pid::from_u32(pid)) else {
                continue;
            };
            let Some(exe) = process.exe() else {
                continue;
            };
            let exec = normalize_exec(&exe.to_string_lossy());
            if !exec.ends_with(".exe") || exec == own_exe || is_system_exe(&exec) {
                continue;
            }
            let raw_name = process.name().to_string_lossy();
            let name = display_name(&raw_name);
            if !name.is_empty() {
                apps.push(AppEntry { name, exec });
            }
        }

        apps.sort_by(|a, b| a.exec.cmp(&b.exec));
        apps.dedup_by(|a, b| a.exec == b.exec);
        apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        apps
    }

    /// Turn a registry value into a normalized, existing `.exe` path.
    fn exe_from_registry(raw: &str) -> Option<String> {
        let cleaned = clean_windows_path(raw);
        if !cleaned.to_lowercase().ends_with(".exe") {
            return None;
        }
        let path = std::path::Path::new(&cleaned);
        if !path.is_file() {
            return None;
        }
        Some(normalize_exec(&cleaned))
    }

    /// `chrome.exe` → `Chrome`, `Discord.EXE` → `Discord`.
    fn display_name(key: &str) -> String {
        name_from_exec(key.trim())
    }

    /// Skip uninstallers, MSI stubs and other non-app executables.
    fn is_installer(exec: &str) -> bool {
        let file = exec
            .rsplit(|c| c == '\\' || c == '/')
            .next()
            .unwrap_or(exec)
            .to_ascii_lowercase();
        file.starts_with("unins")
            || file.starts_with("uninstall")
            || file == "msiexec.exe"
            || file == "setup.exe"
    }

    /// Shell / background processes that should never show up in the app list.
    fn is_system_exe(exec: &str) -> bool {
        let lower = exec.to_ascii_lowercase();
        if lower.contains("\\windows\\") {
            return true;
        }
        let file = lower.rsplit('\\').next().unwrap_or(&lower);
        matches!(
            file,
            "explorer.exe"
                | "applicationframehost.exe"
                | "textinputhost.exe"
                | "searchhost.exe"
                | "startmenuexperiencehost.exe"
                | "shellexperiencehost.exe"
                | "lockapp.exe"
                | "runtimebroker.exe"
                | "msedgewebview2.exe"
                | "dwm.exe"
                | "sihost.exe"
                | "taskhostw.exe"
        )
    }
}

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
pub fn normalize_exec(path: &str) -> String {
    if let Ok(c) = std::fs::canonicalize(path) {
        return c.to_string_lossy().to_string();
    }
    path.to_string()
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
    use winreg::enums::*;
    use winreg::RegKey;

    pub fn discover() -> Vec<AppEntry> {
        let mut apps = Vec::new();

        // 1. Registered "App Paths" map a name to an exe path directly.
        if let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\App Paths")
        {
            for sub in key.enum_keys().flatten() {
                if let Ok(sk) = key.open_subkey(&sub) {
                    let exe: String = sk.get_value("").unwrap_or_default();
                    if exe.to_lowercase().ends_with(".exe") {
                        apps.push(AppEntry { name: sub, exec: exe });
                    }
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
            if let Ok(key) = RegKey::predef(hive).open_subkey(path) {
                for sub in key.enum_keys().flatten() {
                    if let Ok(sk) = key.open_subkey(&sub) {
                        let name: String = sk.get_value("DisplayName").unwrap_or_default();
                        let icon: String = sk.get_value("DisplayIcon").unwrap_or_default();
                        if name.is_empty() {
                            continue;
                        }
                        // DisplayIcon is typically "C:\path\app.exe,0"
                        let exe = icon.split(',').next().unwrap_or("").trim().to_string();
                        if exe.to_lowercase().ends_with(".exe") {
                            apps.push(AppEntry { name, exec: exe });
                        }
                    }
                }
            }
        }

        apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        apps.dedup_by(|a, b| a.exec.eq_ignore_ascii_case(&b.exec));
        apps
    }
}

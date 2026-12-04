//! Autostart management (per platform).

use crate::config::APP_NAME;

pub fn is_enabled() -> bool {
    #[cfg(target_os = "linux")]
    {
        linux::is_enabled()
    }
    #[cfg(target_os = "macos")]
    {
        macos::is_enabled()
    }
    #[cfg(target_os = "windows")]
    {
        windows::is_enabled()
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "macos",
        target_os = "windows"
    )))]
    {
        false
    }
}

pub fn set_enabled(enable: bool) {
    #[cfg(target_os = "linux")]
    linux::set_enabled(enable);
    #[cfg(target_os = "macos")]
    macos::set_enabled(enable);
    #[cfg(target_os = "windows")]
    windows::set_enabled(enable);
    #[cfg(not(any(
        target_os = "linux",
        target_os = "macos",
        target_os = "windows"
    )))]
    let _ = enable;
}

// ---------------------------------------------------------------------------
// Linux — XDG autostart .desktop file.
// ---------------------------------------------------------------------------
#[cfg(target_os = "linux")]
mod linux {
    use super::APP_NAME;
    use std::path::PathBuf;

    fn desktop_file() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_default()
            .join("autostart")
            .join("focus-mode.desktop")
    }

    pub fn is_enabled() -> bool {
        desktop_file().exists()
    }

    pub fn set_enabled(enable: bool) {
        let dir = dirs::config_dir().unwrap_or_default().join("autostart");
        let _ = std::fs::create_dir_all(&dir);
        let file = desktop_file();

        if enable {
            let exe = std::env::current_exe()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            let content = format!(
                "[Desktop Entry]\n\
                 Type=Application\n\
                 Name={name}\n\
                 Comment=Cross-platform focus mode\n\
                 Exec={exe} --hidden\n\
                 Terminal=false\n\
                 X-GNOME-Autostart-enabled=true\n\
                 NoDisplay=false\n\
                 Hidden=false\n",
                name = APP_NAME,
                exe = exe,
            );
            let _ = std::fs::write(&file, content);
        } else {
            let _ = std::fs::remove_file(&file);
        }
    }
}

// ---------------------------------------------------------------------------
// macOS — LaunchAgent plist.
// ---------------------------------------------------------------------------
#[cfg(target_os = "macos")]
mod macos {
    use std::path::PathBuf;

    fn plist_file() -> PathBuf {
        dirs::home_dir()
            .unwrap_or_default()
            .join("Library/LaunchAgents")
            .join("com.focusmode.plist")
    }

    pub fn is_enabled() -> bool {
        plist_file().exists()
    }

    pub fn set_enabled(enable: bool) {
        let dir = dirs::home_dir()
            .unwrap_or_default()
            .join("Library/LaunchAgents");
        let _ = std::fs::create_dir_all(&dir);
        let file = plist_file();

        if enable {
            let exe = std::env::current_exe()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            let content = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
                 <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
                 <plist version=\"1.0\">\n\
                 <dict>\n\
                 \t<key>Label</key>\n\
                 \t<string>com.focusmode</string>\n\
                 \t<key>ProgramArguments</key>\n\
                 \t<array>\n\
                 \t\t<string>{exe}</string>\n\
                 \t\t<string>--hidden</string>\n\
                 \t</array>\n\
                 \t<key>RunAtLoad</key>\n\
                 \t<true/>\n\
                 </dict>\n\
                 </plist>\n",
                exe = exe,
            );
            let _ = std::fs::write(&file, content);
        } else {
            let _ = std::fs::remove_file(&file);
        }
    }
}

// ---------------------------------------------------------------------------
// Windows — HKCU Run registry key.
// ---------------------------------------------------------------------------
#[cfg(target_os = "windows")]
mod windows {
    use winreg::enums::*;
    use winreg::RegKey;

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE: &str = "FocusMode";

    pub fn is_enabled() -> bool {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey(RUN_KEY) {
            let v: Result<String, _> = key.get_value(VALUE);
            return v.is_ok();
        }
        false
    }

    pub fn set_enabled(enable: bool) {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok((key, _)) = hkcu.create_subkey(RUN_KEY) {
            if enable {
                let exe = std::env::current_exe()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default();
                let _ = key.set_value(VALUE, &format!("\"{}\" --hidden", exe));
            } else {
                let _ = key.delete_value(VALUE);
            }
        }
    }
}

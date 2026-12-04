//! System notifications. Used only for "break is over".

#[allow(unused_variables)]
pub fn notify(title: &str, body: &str) {
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("notify-send")
            .arg("--app-name=Focus Mode")
            .arg(title)
            .arg(body)
            .status();
    }
    #[cfg(target_os = "macos")]
    {
        let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!(
            "display notification \"{}\" with title \"{}\"",
            esc(body),
            esc(title)
        );
        let _ = std::process::Command::new("osascript")
            .arg("-e")
            .arg(script)
            .status();
    }
    #[cfg(target_os = "windows")]
    {
        let _ = notify_rust::Notification::new()
            .app_id("FocusMode")
            .summary(title)
            .body(body)
            .show();
    }
}

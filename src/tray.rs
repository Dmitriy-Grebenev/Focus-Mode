//! Cross-platform system tray (best effort).
//!
//! Linux: StatusNotifierItem via `ksni`. Works on KDE / XFCE / GNOME with the
//! AppIndicator extension. Plain GNOME has no tray host, so there we still run
//! in the background and the window can be reopened by launching the app again
//! (single-instance IPC sends "SHOW").
//!
//! Windows / macOS: native tray via `tray-icon`.

use std::sync::mpsc::Receiver;

use crate::i18n::Lang;

#[derive(Debug, Clone, Copy)]
pub enum TrayCommand {
    Show,
    ToggleFocus,
    Quit,
}

pub struct TrayHandle {
    rx: Receiver<TrayCommand>,
    #[cfg(target_os = "linux")]
    handle: ksni::Handle<linux::LinuxTray>,
    #[cfg(target_os = "linux")]
    online: std::sync::Arc<std::sync::atomic::AtomicBool>,
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    _icon: tray_icon::TrayIcon,
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    menu: desktop::DesktopMenu,
}

impl TrayHandle {
    pub fn try_recv(&self) -> Option<TrayCommand> {
        self.rx.try_recv().ok()
    }

    /// Whether a usable system tray host is currently present.
    pub fn available(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            self.online.load(std::sync::atomic::Ordering::Relaxed)
        }
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        {
            true
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            false
        }
    }

    /// Refresh the tray to reflect the current state (tooltip / menu).
    pub fn update(&self, focus_enabled: bool, lang: Lang) {
        #[cfg(target_os = "linux")]
        {
            self.handle.update(|t| {
                t.focus_enabled = focus_enabled;
                t.lang = lang;
            });
        }
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        {
            let s = lang.strings();
            self.menu.open.set_text(s.tray_open);
            self.menu.toggle.set_text(format!(
                "{}: {}",
                s.tray_toggle,
                if focus_enabled { s.active } else { s.paused }
            ));
            self.menu.quit.set_text(s.tray_quit);
        }
        #[cfg(not(any(
            target_os = "linux",
            target_os = "windows",
            target_os = "macos"
        )))]
        {
            let _ = (focus_enabled, lang);
        }
    }
}

pub fn start(focus_enabled: bool, lang: Lang) -> Option<TrayHandle> {
    #[cfg(target_os = "linux")]
    {
        linux::start(focus_enabled, lang)
    }
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        desktop::start(focus_enabled, lang)
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "windows",
        target_os = "macos"
    )))]
    {
        let _ = (focus_enabled, lang);
        None
    }
}

// ---------------------------------------------------------------------------
// Linux — ksni (StatusNotifierItem)
// ---------------------------------------------------------------------------
#[cfg(target_os = "linux")]
mod linux {
    use super::{TrayCommand, TrayHandle};
    use crate::i18n::Lang;
    use ksni::menu::{MenuItem, StandardItem};
    use ksni::{Icon, Tray, TrayService, ToolTip};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{channel, Sender};
    use std::sync::Arc;

    pub struct LinuxTray {
        pub tx: Sender<TrayCommand>,
        pub focus_enabled: bool,
        pub lang: Lang,
        pub online: Arc<AtomicBool>,
    }

    impl Tray for LinuxTray {
        fn id(&self) -> String {
            "focus-mode".into()
        }
        fn title(&self) -> String {
            "Focus Mode".into()
        }
        fn icon_name(&self) -> String {
            "focus-mode".into()
        }
        fn icon_pixmap(&self) -> Vec<Icon> {
            icon_pixmaps()
        }
        fn tool_tip(&self) -> ToolTip {
            let s = self.lang.strings();
            ToolTip {
                icon_name: "focus-mode".into(),
                icon_pixmap: icon_pixmaps(),
                title: "Focus Mode".into(),
                description: if self.focus_enabled {
                    s.active.to_string()
                } else {
                    s.paused.to_string()
                },
            }
        }
        fn menu(&self) -> Vec<MenuItem<Self>> {
            let s = self.lang.strings();
            let state = if self.focus_enabled {
                s.active
            } else {
                s.paused
            };
            vec![
                StandardItem {
                    label: s.tray_open.into(),
                    activate: Box::new(|t: &mut Self| {
                        let _ = t.tx.send(TrayCommand::Show);
                    }),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: format!("{}: {}", s.tray_toggle, state),
                    activate: Box::new(|t: &mut Self| {
                        let _ = t.tx.send(TrayCommand::ToggleFocus);
                    }),
                    ..Default::default()
                }
                .into(),
                MenuItem::Separator,
                StandardItem {
                    label: s.tray_quit.into(),
                    activate: Box::new(|t: &mut Self| {
                        let _ = t.tx.send(TrayCommand::Quit);
                    }),
                    ..Default::default()
                }
                .into(),
            ]
        }
        fn activate(&mut self, _x: i32, _y: i32) {
            let _ = self.tx.send(TrayCommand::Show);
        }
        fn watcher_online(&self) {
            self.online.store(true, Ordering::Relaxed);
        }
        fn watcher_offine(&self) -> bool {
            self.online.store(false, Ordering::Relaxed);
            true
        }
    }

    fn icon_pixmaps() -> Vec<Icon> {
        let mut out = Vec::new();
        for bytes in [
            &include_bytes!("../assets/icons/focus-mode-64.png")[..],
            &include_bytes!("../assets/icons/focus-mode-32.png")[..],
        ] {
            if let Ok(img) = eframe::icon_data::from_png_bytes(bytes) {
                // ksni wants ARGB32 in network byte order: [A, R, G, B].
                let mut data = Vec::with_capacity(img.rgba.len());
                for px in img.rgba.chunks_exact(4) {
                    data.push(px[3]);
                    data.push(px[0]);
                    data.push(px[1]);
                    data.push(px[2]);
                }
                out.push(Icon {
                    width: img.width as i32,
                    height: img.height as i32,
                    data,
                });
            }
        }
        out
    }

    pub fn start(focus_enabled: bool, lang: Lang) -> Option<TrayHandle> {
        let (tx, rx) = channel();
        let online = Arc::new(AtomicBool::new(false));
        let tray = LinuxTray {
            tx,
            focus_enabled,
            lang,
            online: Arc::clone(&online),
        };
        let service = TrayService::new(tray);
        let handle = service.handle();
        service.spawn();
        Some(TrayHandle { rx, handle, online })
    }
}

// ---------------------------------------------------------------------------
// Windows / macOS — tray-icon + muda
// ---------------------------------------------------------------------------
#[cfg(any(target_os = "windows", target_os = "macos"))]
mod desktop {
    use super::{TrayCommand, TrayHandle};
    use crate::i18n::Lang;
    use std::sync::mpsc::channel;
    use std::time::Duration;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};

    /// Kept so the menu labels can follow the language / focus state.
    pub struct DesktopMenu {
        pub open: MenuItem,
        pub toggle: MenuItem,
        pub quit: MenuItem,
    }

    pub fn start(focus_enabled: bool, lang: Lang) -> Option<TrayHandle> {
        let s = lang.strings();
        let (tx, rx) = channel();

        let img = eframe::icon_data::from_png_bytes(include_bytes!(
            "../assets/icons/focus-mode-64.png"
        ))
        .ok()?;
        let icon = tray_icon::Icon::from_rgba(img.rgba, img.width, img.height).ok()?;

        let open = MenuItem::with_id("open", s.tray_open, true, None);
        let toggle = MenuItem::with_id("toggle", s.tray_toggle, true, None);
        let sep = PredefinedMenuItem::separator();
        let quit = MenuItem::with_id("quit", s.tray_quit, true, None);
        let items: [&dyn tray_icon::menu::IsMenuItem; 4] = [&open, &toggle, &sep, &quit];
        let menu = Menu::with_items(&items).ok()?;

        let tray = tray_icon::TrayIconBuilder::new()
            .with_icon(icon)
            .with_menu(Box::new(menu))
            .with_tooltip("Focus Mode")
            // Left click should reopen the window; right click opens the menu.
            .with_menu_on_left_click(false)
            .build()
            .ok()?;

        let _ = focus_enabled;

        // Forward tray / menu events to the UI via a channel.
        let tx2 = tx.clone();
        std::thread::spawn(move || loop {
            if let Ok(ev) = tray_icon::TrayIconEvent::receiver().try_recv() {
                if let tray_icon::TrayIconEvent::Click {
                    button: tray_icon::MouseButton::Left,
                    ..
                } = ev
                {
                    // Belt and braces: restore the window directly, in case
                    // the UI loop is not currently painting.
                    crate::sys::restore_main_window();
                    let _ = tx2.send(TrayCommand::Show);
                }
            }
            if let Ok(ev) = MenuEvent::receiver().try_recv() {
                match ev.id().0.as_str() {
                    "open" => {
                        crate::sys::restore_main_window();
                        let _ = tx2.send(TrayCommand::Show);
                    }
                    "toggle" => {
                        let _ = tx2.send(TrayCommand::ToggleFocus);
                    }
                    "quit" => {
                        let _ = tx2.send(TrayCommand::Quit);
                    }
                    _ => {}
                }
            }
            std::thread::sleep(Duration::from_millis(60));
        });

        Some(TrayHandle {
            rx,
            _icon: tray,
            menu: DesktopMenu { open, toggle, quit },
        })
    }
}

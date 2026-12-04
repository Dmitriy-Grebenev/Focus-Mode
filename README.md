# 🎯 Focus Mode

<p align="center">
  <img src="assets/focus-mode.svg" width="120" alt="Focus Mode logo" />
</p>

**A cross-platform focus / distraction blocker for Windows, macOS and Linux — built in Rust.**

Block the apps that break your concentration. When a blocked app is launched it is
**frozen instantly**, an always-on-top popup asks what to do, and you either close it
or take a short, time-boxed break.

[![Release](https://img.shields.io/github/v/release/Dmitriy-Grebenev/Focus-Mode?style=flat-square)](https://github.com/Dmitriy-Grebenev/Focus-Mode/releases)
[![Build](https://github.com/Dmitriy-Grebenev/Focus-Mode/actions/workflows/release.yml/badge.svg)](https://github.com/Dmitriy-Grebenev/Focus-Mode/actions/workflows/release.yml)
[![Platforms](https://img.shields.io/badge/platforms-Linux%20%7C%20macOS%20%7C%20Windows-4ec9b0?style=flat-square)](#platform-support)
[![License](https://img.shields.io/badge/license-MIT-8b5cf6?style=flat-square)](LICENSE)

---

## ✨ Features

- 🛡 **App blocking** — pick the apps that distract you; when one launches it is
  frozen (its window appears but it does not respond), so you can't just ignore the popup.
- ⏳ **Time-boxed breaks** — "Take a break (N min)" unfreezes the app for a while;
  when the break ends it is closed automatically.
- 🎛 **Global toggle** — turn the whole focus mode on/off instantly.
- 🔍 **Search & sort** — search your installed apps; selected ones float to the top.
- 🚀 **Launch at login** — native autostart on every OS.
- 💾 **Persistent state** — your selections and settings live in a simple JSON file.
- 🔒 **Single instance** — only one copy can run at a time; launching it again brings the existing window back.
- 🖥 **Runs in the background** — closing the window keeps Focus Mode monitoring; reopen it from the app menu. A tray icon is shown on desktops that support one.
- 📊 **Statistics** — blocks, breaks, focus time and a 7-day chart.
- 🌐 **English / Русский** — auto-detected from your locale, switchable in-app.
- 🔔 **Break notifications** — a system notification when a break ends.
- 🎨 **Modern UI** — animated "aurora" background, glowing switches, glassy cards and
  smooth transitions, rendered on the GPU with [`egui`](https://github.com/emilk/egui).

---

## 🚀 Install

Grab a prebuilt package from the [**Releases**](https://github.com/Dmitriy-Grebenev/Focus-Mode/releases) page:

| Platform | Asset |
| --- | --- |
| **Linux (x86_64)** | `focus-mode_<version>_amd64.deb`, `focus-mode-linux-x86_64.tar.gz` |
| **Windows (x86_64)** | `Focus-Mode-<version>-windows-x64-setup.exe`, `...-portable.zip` |
| **macOS (Apple Silicon)** | `Focus-Mode-<version>-macos-arm64.dmg`, `.zip` |
| **macOS (Intel)** | `Focus-Mode-<version>-macos-x86_64.dmg`, `.zip` |

Each package registers the app with the OS, so it shows up in the system app
list — Start Menu on Windows, Launchpad/Applications on macOS, the application
menu (and software centers) on Linux.

**Windows** — run `Focus-Mode-…-setup.exe`. It installs per-user into
`%LOCALAPPDATA%\Programs\Focus Mode`, creates a Start Menu entry, registers an
entry in *Settings → Apps → Installed apps* and sets up the uninstaller.
The portable zip is available if you prefer not to install. Release builds are
currently unsigned, so SmartScreen may ask for confirmation; code signing
(Authenticode) removes that warning.

**macOS** — open the `.dmg` and drag **Focus Mode** to *Applications* (or
`~/Applications`). That is what makes it visible in Launchpad and Spotlight.
Release builds are ad-hoc signed; if Gatekeeper complains, right-click the app
and choose **Open** once, or run:

```bash
xattr -dr com.apple.quarantine "/Applications/Focus Mode.app"
```

Proper distribution without this step requires a Developer ID signature and
notarization (see [Packaging](#packaging)).

**Linux** — install the `.deb`:

```bash
sudo apt install ./focus-mode_<version>_amd64.deb
```

or use the tarball with the bundled installer (see below).

> Prefer to build it yourself? See [Build from source](#-build-from-source).

### 🐧 Install into your system (Linux)

The tarball ships an installer that puts the binary on your `PATH`, adds SVG +
PNG icons, an application-menu entry and AppStream metadata:

```bash
tar xzf focus-mode-linux-x86_64.tar.gz
./install.sh                 # user-local: ~/.local/bin + ~/.local/share
sudo ./install.sh --system   # system-wide: /usr/local/bin + /usr/share
./install.sh --uninstall     # remove it again
```

From a git clone the script builds the release binary first if `cargo` is
available; inside the release tarball it uses the bundled binary.

Manual install (the same steps by hand):

```bash
cargo build --release
install -Dm755 target/release/focus-mode ~/.local/bin/focus-mode
install -Dm644 assets/focus-mode.svg \
  ~/.local/share/icons/hicolor/scalable/apps/focus-mode.svg
sed "s|^Exec=.*|Exec=$HOME/.local/bin/focus-mode|" packaging/linux/focus-mode.desktop \
  > ~/.local/share/applications/focus-mode.desktop
sed "s/@VERSION@/1.0.0/g" packaging/linux/focus-mode.metainfo.xml \
  > ~/.local/share/metainfo/focus-mode.metainfo.xml
update-desktop-database ~/.local/share/applications
```

After that, **Focus Mode** appears in your application menu with its icon.

---

## 🖱 Usage

1. Launch **Focus Mode**.
2. Flip the **Focus Mode** switch on (top card).
3. Tick the apps you want to block.
4. Done — when a blocked app starts, it is frozen and a popup appears:
   - **Close app** — kill it right now;
   - **Take a break (N min)** — unfreeze it and allow it until the break timer ends.

Closing the window **keeps Focus Mode running**:
- with a system tray (KDE/XFCE, Windows, macOS, or GNOME + the AppIndicator
  extension) it hides to the tray;
- without a tray (plain GNOME) it **minimizes to the panel/taskbar** so it stays
  recoverable.

To quit completely, turn **Close to tray** off and close the window (or use
“Quit” in the tray menu). You can always reopen it by launching Focus Mode again.

The window can stay open or be started at login; Focus Mode keeps working while it runs.

---

## ⚙️ How it works

| Platform | Blocking mechanism |
| --- | --- |
| **Linux / macOS** | The blocked process is frozen with `SIGSTOP` (window shows, app unresponsive). **Take a break** → `SIGCONT`, **Close app** → `SIGKILL`. On exit — including `kill` / session shutdown — a watchdog resumes everything that was frozen, so nothing is ever left stuck. |
| **Windows** | The blocked process (and all running instances of it) is frozen with `NtSuspendProcess` (window shows, app unresponsive). **Take a break** → `NtResumeProcess`, **Close app** → `TerminateProcess`. Frozen PIDs are persisted, so a crash or "End task" cannot leave apps stuck: the next launch resumes them automatically. |

Detection runs on a background thread via [`sysinfo`](https://github.com/GuillaumeGomez/sysinfo)
and is intentionally cheap (≈250 ms poll) to stay light on the system.

---

## 🔧 Build from source

Requires a stable [Rust toolchain](https://rustup.rs).

```bash
git clone https://github.com/Dmitriy-Grebenev/Focus-Mode.git
cd Focus-Mode
cargo build --release
# binary: target/release/focus-mode
```

**Linux build dependencies** (Debian/Ubuntu):
```bash
sudo apt install build-essential libxkbcommon-dev libwayland-dev libx11-dev \
                 libxi-dev libxcursor-dev libxrandr-dev libxinerama-dev \
                 libgl1-mesa-dev libegl1-mesa-dev
```
On Arch/Manjaro the `base-devel` group is enough.

The Windows build embeds the application icon, version info and a DPI-aware
manifest via `build.rs`; this requires the MSVC resource compiler (`rc.exe`,
part of the Visual Studio Build Tools).

### Packaging

The release workflow produces all packages, but the same scripts can be run
locally:

```powershell
# Windows installer (Inno Setup)
iscc /DAppVersion=1.0.0 packaging\windows\focus-mode.iss
```

```bash
# macOS .app bundle (run on macOS)
cargo build --release --target aarch64-apple-darwin
./packaging/macos/make-app.sh aarch64-apple-darwin 1.0.0

# Linux .deb (run on Debian/Ubuntu)
./packaging/linux/build-deb.sh 1.0.0
```

Regenerate the Windows `.ico` and macOS `.icns` after changing the PNG icons:

```bash
python packaging/icons/make-icons.py   # requires Pillow
```

For a signed macOS build, set `CODESIGN_IDENTITY` to your Developer ID
identity before running `make-app.sh`; notarization still has to be done
separately (`notarytool`).

### Linux / Wayland note

Wayland does not guarantee "always on top" for popups. Focus Mode detects Wayland and,
if X11/XWayland is available, switches to the X11 backend so the popup reliably appears
above the frozen app. Force a backend with:

```bash
FOCUS_BACKEND=wayland ./focus-mode   # or x11
```

---

## 💾 Where settings are stored

| OS | Path |
| --- | --- |
| Linux | `~/.config/focus-mode/state.json` |
| macOS | `~/Library/Application Support/focus-mode/state.json` |
| Windows | `%APPDATA%\focus-mode\state.json` |

Autostart is registered via XDG autostart (Linux), a LaunchAgent (macOS) or the
`HKCU\...\Run` registry key (Windows).

---

## 🖥 Platform support

| Platform | Status |
| --- | --- |
| **Linux** (X11 / Wayland via XWayland) | ✅ Fully supported & tested |
| **macOS** (Intel & Apple Silicon) | ✅ Supported (builds in CI) |
| **Windows** (x86_64) | ✅ Supported (builds in CI) |

---

## 🧱 Tech stack

- [`eframe` / `egui`](https://github.com/emilk/egui) — GPU-accelerated, pure-Rust GUI
- [`sysinfo`](https://github.com/GuillaumeGomez/sysinfo) — cross-platform process monitoring
- [`serde`](https://serde.rs) + [`serde_json`](https://github.com/serde-rs/json) — settings
- [`dirs`](https://github.com/soc/dirs-rs) — system paths
- `winreg` (Windows), `plist` (macOS) — platform-specific bits
- **UI font:** [Onest](https://github.com/google/fonts/tree/main/ofl/onest) (SIL Open Font License), bundled in `assets/fonts/`

---

## 🤝 Contributing

Issues and pull requests are welcome. Builds run **only for releases**: tag
`vX.Y.Z` to build all platforms and publish a release, or trigger the **Release**
workflow manually from the Actions tab (manual runs build artifacts without
publishing). This keeps CI usage low.

---

## 📄 License

[MIT](LICENSE) © 2026 Dmitry Grebenev

---

<details>
<summary><b>Русский</b></summary>

**Focus Mode** — кроссплатформенный режим сосредоточения на Rust (Linux / macOS / Windows).
Выбираешь отвлекающие приложения — при их запуске процесс **замораживается** (`SIGSTOP`),
появляется попап поверх всех окон: «Закрыть» или «Перерыв на N минут». Настройки и автозапуск
поддерживаются на всех ОС. Готовые сборки — в разделе
[Releases](https://github.com/Dmitriy-Grebenev/Focus-Mode/releases).

</details>

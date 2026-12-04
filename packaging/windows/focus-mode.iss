; Inno Setup script for Focus Mode (Windows, per-user install).
;
; Build from the repository root:
;   iscc /DAppVersion=1.0.0 packaging\windows\focus-mode.iss
;
; The resulting installer lands in dist\ and creates:
;   * %LOCALAPPDATA%\Programs\Focus Mode\focus-mode.exe
;   * a Start Menu shortcut (shows up in Windows search / "All apps")
;   * an entry in Settings -> Apps -> Installed apps
;   * an optional desktop shortcut and optional start-at-login entry

#ifndef AppVersion
  #define AppVersion "1.0.0"
#endif

; Path to the built executable. Local builds use target\release; CI passes an
; absolute path because it builds with an explicit --target triple.
#ifndef AppBinary
  #define AppBinary "..\..\target\release\focus-mode.exe"
#endif

#define AppName "Focus Mode"
#define AppExe "focus-mode.exe"
#define AppPublisher "Dmitriy Grebenev"
#define AppUrl "https://github.com/Dmitriy-Grebenev/Focus-Mode"
#define AppId "{{8B0E2F0A-2A5E-4C7E-9B5D-6A9C3D2E1F40}"

[Setup]
AppId={#AppId}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppUrl}
AppSupportURL={#AppUrl}
AppUpdatesURL={#AppUrl}/releases
DefaultDirName={localappdata}\Programs\Focus Mode
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\dist
OutputBaseFilename=Focus-Mode-{#AppVersion}-windows-x64-setup
SetupIconFile=focus-mode.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
LicenseFile=..\..\LICENSE
InfoBeforeFile=README.txt
MinVersion=10.0

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "autostart"; Description: "Start {#AppName} when Windows starts (minimized to tray)"; GroupDescription: "Options:"; Flags: unchecked

[Files]
Source: "{#AppBinary}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
; AppUserModelID must match SetCurrentProcessExplicitAppUserModelID in the app.
Name: "{userprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; \
  WorkingDir: "{app}"; IconFilename: "{app}\{#AppExe}"; \
  AppUserModelID: "FocusMode"; Comment: "Block distracting apps"
Name: "{userdesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; \
  WorkingDir: "{app}"; IconFilename: "{app}\{#AppExe}"; \
  AppUserModelID: "FocusMode"; Tasks: desktopicon

[Registry]
; Let users type "focus-mode" in Win+R / the Run dialog.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\focus-mode.exe"; \
  ValueType: string; ValueName: ""; ValueData: "{app}\{#AppExe}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\focus-mode.exe"; \
  ValueType: string; ValueName: "Path"; ValueData: "{app}"; Flags: uninsdeletekey

; Optional autostart. The app itself also manages this value (its UI toggle).
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; \
  ValueType: string; ValueName: "FocusMode"; \
  ValueData: """{app}\{#AppExe}"" --hidden"; \
  Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#StringChange(AppName, '&', '&&')}}"; \
  Flags: nowait postinstall skipifsilent

[UninstallDelete]
; Keep %APPDATA%\focus-mode (user settings/statistics) on uninstall.
Type: filesandordirs; Name: "{app}"

# Windows installer

Build script and Inno Setup definition for the Ambient Pomodoro setup EXE.

Output: `release/installer/Ambient-Pomodoro-Setup-1.0.0-x64.exe`

## What the installer does

- Installs for the current user only, in `%LOCALAPPDATA%\Programs\Ambient Pomodoro`.
  No administrator rights, no system folders, no services, no startup entry.
- Copies `ambient-pomodoro.exe`, `LICENSE.txt`, `ASSET_LICENSES.md` and `ChineseSimplified.LICENSE.txt`.
- Adds a Start Menu shortcut. Adds a desktop shortcut only if the user ticks
  the box on the Shortcuts page.
- Registers the app in Settings → Apps → Installed apps, with version 1.0,
  publisher "Ambient Pomodoro" and the app icon.
- Installs an uninstaller. The uninstaller asks before it removes
  `%LOCALAPPDATA%\AmbientPomodoro`; the default answer keeps user settings.
- Waits for a running Ambient Pomodoro to close. Setup checks the mutex
  `Local\AmbientPomodoro.SingleInstance` that the app creates in
  `src/main.rs`. It does not kill the app.
- Runs the installed app after Setup if "Launch Ambient Pomodoro" stays ticked.

The application embeds its audio, fonts and icon, so there are no data folders
to copy and no paths that depend on the working directory.

## Build

The Simplified Chinese wizard uses the bundled [ChineseSimplified.isl](https://github.com/kira-96/Inno-Setup-Chinese-Simplified-Translation)
([MIT license](ChineseSimplified.LICENSE)). Keep the script and language file in UTF-8 with BOM.

Needed on the build machine only:

- Rust with the `x86_64-pc-windows-msvc` target (already the default here).
- Inno Setup 6.5 or later in the 6.x series. `ISCC.exe` is found in `INNO_SETUP_DIR`, on `PATH`, or in the
  usual per-user and machine install folders.

```powershell
powershell -ExecutionPolicy Bypass -File installer\build-installer.ps1
```

The script reads the version from `Cargo.toml`, builds `target\x86_64-pc-windows-msvc\release\ambient-pomodoro.exe`
with `-C target-feature=+crt-static`, compiles the installer and prints its
SHA-256.

Options:

- `-SkipBuild` uses the existing release EXE.
- `-DynamicCrt` builds against the system CRT instead (then the VC++ 2015–2022
  Redistributable is needed on the target PC).

Manual build:

```powershell
ISCC.exe /DMyAppVersion=1.0 /DMyAppFullVersion=1.0.0 `
  /DAppExePath=C:\path\to\ambient-pomodoro.exe installer\AmbientPomodoro.iss
```

`installer\assets\wizard.bmp` and `wizard-small.bmp` are made from
`assets\logo.png`; regenerate them only if the logo changes.
`installer\assets\app-icon.ico` is a copy of `assets\app-icon.ico`.

## Version and identity

- `AppId` is fixed in `AmbientPomodoro.iss`:
  `{5C1F7A3D-9E24-4B6C-8F51-2D7A6B0C93E8}`. Never change it; upgrades and
  uninstall depend on it.
- Displayed version is `1.0`; file and folder names use `1.0.0`; the EXE
  version resource uses `1.0.0.0`.
- To ship a new version, raise `version` in `Cargo.toml` and rerun the script.
  The setup detects the old install, reuses its folder and replaces the files.

## Bundled dependencies and runtime requirements

Imports of the installed EXE: `KERNEL32`, `USER32`, `GDI32`, `ADVAPI32`,
`SHELL32`, `ole32`, `oleaut32`, `shlwapi`, `ntdll`, `dwmapi`, `uxtheme`,
`imm32`, `OPENGL32`, `bcryptprimitives`, and the Windows API-set stubs
`api-ms-win-core-synch-l1-2-0`, `api-ms-win-core-winrt-l1-1-0`,
`api-ms-win-shcore-scaling-l1-1-1`. All of these ship with Windows 10 and
later.

- Visual C++ Redistributable: not needed. The build uses the static CRT, so
  `VCRUNTIME140.dll` is not imported.
- No .NET, no WebView2, no Electron, no extra DLLs.
- No download during install or at runtime. Audio, fonts and icon are inside
  the EXE.
- Minimum Windows version: 10 (x64).

## Tests done on the development machine

The development PC is Windows 11 Home, which has no Windows Sandbox, and no
clean VM or Windows 10 PC was available, so the clean-machine test and a real
Windows 10 test are **not** done. The setup was tested as an installed
application on this PC instead:

- Wizard pages: Welcome, License (MIT text, accept required), Destination
  (default `%LOCALAPPDATA%\Programs\Ambient Pomodoro`, editable), Shortcuts
  (desktop box), Ready, Install, Finish with "Launch Ambient Pomodoro" ticked.
- Install: files, Start Menu shortcut, desktop shortcut, Installed Apps entry
  (version 1.0, publisher, size ~12 MB, icon) and uninstaller all correct.
- Launch from the Start Menu shortcut with `C:\Windows` as the working
  directory: the app opened and read the audio device ("Playing", 48 kHz).
- About page shows Version 1.0 and the config path
  `%LOCALAPPDATA%\AmbientPomodoro\config.json`.
- Running-app guard: with the app open, Setup showed the "close the app" text
  and waited.
- Upgrade: a test build with the same AppId and version 1.0.1 installed over
  1.0; one Start Menu entry, one desktop entry, settings byte-identical.
- Shortcut option: a test build with the desktop box off created only the
  Start Menu shortcut.
- Uninstall: EXE, shortcuts and registry entry removed. Answering No to
  "Also remove my settings and preferences?" kept `config.json`; answering Yes
  removed the settings folder.

## Known gaps

- No code-signing certificate was found on this machine, so the EXE and the
  setup are unsigned. SmartScreen may warn on first run. Sign both files with
  `signtool` when a certificate exists.
- Clean Windows installation is unverified (see above).

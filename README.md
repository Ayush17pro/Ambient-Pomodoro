# Ambient Pomodoro

> [!WARNING]
> **Built with AI help.** I made this app in my free time and used AI tools to
> work faster. If you do not want to use an AI-assisted app, please feel free
> to leave this page and not use it.

A small Pomodoro timer for Windows with a built-in ambient sound mixer. It is
written entirely in Rust: the interface, the timer, the audio engine, the tray
icon and the Windows integration are native code. There is no browser and no web
view. The app never opens a network connection.

![Ready view](docs/screenshots/expanded-dark.png)

| Focus | Break |
| --- | --- |
| ![Focus capsule](docs/screenshots/capsule-focus-dark.png) | ![Break capsule](docs/screenshots/capsule-break-dark.png) |

![Settings](docs/screenshots/settings-timer-dark.png)

## Why it exists

Most Pomodoro timers are either web pages in a large window, or small tools that
drift out of reach behind other windows. This one sits in the corner of the
desktop, stays out of the way while you work, and adds a quiet sound mix for
focus. Everything is local: no account, no sync, no telemetry.

## Features

- A floating timer anchored to the bottom-right of the usable desktop area,
  clear of a taskbar on any edge, always on top.
- Two views: a full ready view, and a capsule with three elements while the
  timer runs. Start turns one into the other; pausing keeps the capsule.
- Focus, Short Break and Long Break sessions, with an optional long-break cycle.
- Separate auto-start switches for breaks and for work.
- Four notification chimes with a master switch, per-event switches, a volume
  control, preview buttons, and native Windows notifications.
- Three ambient layers — Light Rain, Rain on Leaves and Brown Noise — mixed
  together, each with a switch, a volume and a preview, plus a master volume.
- A session accent colour everywhere: soft coral for focus, pastel blue for
  short and long breaks.
- Dark, Light and Follow-Windows themes, applied at once.
- A tray icon with Show Timer, Start/Pause Timer, Reset Session, Settings and
  Exit.
- Every preference is stored on this PC and restored on the next start.

## Requirements

To run: Windows 10 or Windows 11, 64-bit. No administrator rights and no
network connection. The setup does not need the Visual C++ Redistributable.

To build:

- Rust 1.80 or newer with the MSVC target `x86_64-pc-windows-msvc`.
- Visual Studio Build Tools with the "Desktop development with C++" workload,
  for the linker.
- A network connection once, to fetch the crates.

## Install and run

The setup file `Ambient-Pomodoro-Setup-1.0.0-x64.exe` installs the app for the
current user, adds Start Menu and desktop shortcuts, and registers it in
Installed apps. See [docs/INSTALL.md](docs/INSTALL.md) for the user steps and
[installer/README.md](installer/README.md) for the build.

The app reads no files next to the executable and writes all settings to:

```
%LOCALAPPDATA%\AmbientPomodoro\config.json
```

Only one copy runs at a time. A second launch shows a short message and exits.

## Using the timer

**Ready view.** A small session label, the countdown, a short status line, a thin
progress line, and three controls: reset, start/pause and skip. The sound and
settings buttons sit in the top-right corner. Drag anywhere on the card to move
it.

**Running capsule.** Press Start and the window becomes a 272 × 76 capsule with
exactly three elements: a round pause/resume button on the left, the countdown in
the middle, and a circular progress ring on the right. The ring, the icon and the
button tint follow the session: coral while you focus, pastel blue during a
break, and the colour changes by itself when a session ends.

Right-click the capsule for a short menu: Pause/Resume (or Start Next Session
when a session has ended), Stop Timer, Show Full Controls, Settings, Exit
Application. Stop returns to the ready view. Show Full Controls expands the
window and keeps the timer running.

When the window changes size, its bottom-right corner stays where it is, so the
two views grow and shrink towards the same corner.

The tray icon offers the same main actions and works while the window is hidden.
Closing the window sends it to the tray; this can be turned off under Display.
Use Exit in the tray menu to quit.

Defaults: 25 minute focus, 5 minute short break, 15 minute long break, long break
after 4 focus sessions, auto-start break on, auto-start work off.

## Using the ambience mixer

Open Settings → Ambience. The master row plays or pauses the mix and sets its
level. Each layer has its own switch, volume and preview. The preview plays one
layer alone for eight seconds and then puts the previous mix back.

Default mix: master 70%, Light Rain 20%, Rain on Leaves 0% (switched on but
silent), Brown Noise 70%. Ambience starts paused; nothing plays until you ask.

| Layer | Character | Source |
| --- | --- | --- |
| Light Rain | Steady fine rainfall | Synthesised |
| Rain on Leaves | Delicate droplets falling on foliage | Field recording |
| Brown Noise | Deep, smooth low-frequency bed | Synthesised |

Notification volume is separate from the ambient master volume.

## Settings

The window has a sidebar with six sections and a scrolling content column:

- **Timer** — session lengths, the long-break cycle, and automatic transitions.
  Turning the long break off keeps its duration and dims the cycle length.
- **Sounds** — the master chime switch, notification volume, Windows
  notifications, and a switch and preview for each of the four events.
- **Ambience** — the mixer above.
- **Appearance** — System, Dark or Light, applied immediately.
- **Display** — always on top, close to tray, preferred monitor, edge spacing and
  a button to restore the default position.
- **About** — version, licence, local data location, audio credits and the
  source link.

There is one hidden detail on the About page. It does nothing except draw a small
mark after seven clicks on the version number.

## Building from source

```bash
git clone https://github.com/Ayush17pro/Ambient-Pomodoro.git
cd Ambient-Pomodoro

cargo run --release      # build and start
cargo build --release    # build only
cargo test               # run the unit tests
```

The executable is written to `target\release\ambient-pomodoro.exe`. Copy it
anywhere you like.

`GITHUB_URL` in `src/ui/settings.rs` points at the public repository. The About
page has a "View source on GitHub" row that opens
<https://github.com/Ayush17pro/Ambient-Pomodoro>.

Dependencies are `eframe`/`egui` for the interface, `serde`/`serde_json` for the
settings file, `cpal` for audio output, `raw-window-handle`, and the
`windows` crate for Win32 calls. `Cargo.lock` is committed, so a build uses the
same versions that were tested.

## Project layout

```
build.rs             embeds the icon and version metadata into the EXE
assets/              logo, icon, audio recording and Inter fonts
docs/                install steps and screenshots
installer/           Inno Setup script, build script and wizard images
.github/workflows/   CI checks and the release package
src/
  main.rs            entry point, single-instance guard, window options
  app.rs             application state, window placement, event routing
  timer.rs           Pomodoro state machine and the background clock
  config.rs          settings schema, defaults, atomic load/save
  audio/
    engine.rs        cpal output stream, real-time mixer, lock-free controls
    dsp.rs           procedural light rain, brown noise and chimes
    sample.rs        WAV reader and seamless loop player for the leaves track
  platform/
    win.rs           monitors, work areas, DPI, system theme, native menu
    tray.rs          tray icon, menu and display-change messages
    notify.rs        Windows toast notifications
    icon.rs          the app icon, from assets/app-icon.ico
  ui/
    theme.rs         palettes, typography, accent colours
    widgets.rs       icons, sliders, switches, steppers, segmented picker
    floating.rs      the ready view and the running capsule
    settings.rs      the settings window
  probe.rs           developer tool: renders the audio layers and the icon
```

The timer runs on its own small thread, not in the render loop, so a hidden or
minimised window keeps counting and keeps playing the end-of-session chime. The
interface reads a snapshot of the clock. The audio engine owns one output stream;
volumes and switches are atomics, and chimes travel through a channel, so moving
a slider never allocates or locks inside the audio callback.

## Display handling

At start-up the app reads every monitor's work area (`rcWork`) and its effective
DPI. The window is anchored to the bottom-right of that area with a margin scaled
by DPI:

```
x = work.right  - window.width  - margin
y = work.bottom - window.height - margin
```

An automatic position is never stored as a fixed pixel pair: it is recomputed
from the live work area, so moving the taskbar, changing the resolution or
changing the scale keeps the window in the corner. A position you dragged is
kept, and a size change shifts it so your bottom-right corner stays put. Changes
come from `WM_DISPLAYCHANGE`, `WM_SETTINGCHANGE` and DPI scale changes, not from
polling.

## Privacy

- No network code, no telemetry, no crash reporting, no update check.
- The only file the app writes is `config.json` in `%LOCALAPPDATA%`.
- The settings file holds preferences and the timer state. It holds no personal
  data.
- The hidden About detail is local and is not saved anywhere.

## Licence

Application code: MIT, see `LICENSE`. Copyright (c) 2026 Ambient Pomodoro
contributors.

Bundled assets keep their own licences, listed in `ASSET_LICENSES.md`:

- **Rain on Leaves** — *Rain on leaves* by Gravity Sound, CC BY 4.0. It was
  shortened, mixed to mono, compressed and crossfaded for looping. The credit
  above, the source link and the list of changes must stay with any
  redistribution. The About page shows the credit too.
- **Inter typeface** — SIL Open Font License 1.1, full text in
  `assets/fonts/Inter-OFL.txt`.
- **Light Rain, Brown Noise, the chimes and the icon** — generated by this
  project, MIT.

`LICENSES.md` is a short index of the same information.

## Known limitations

- Windows only. The platform code is isolated in `src/platform`.
- The EXE and the setup are unsigned, so Windows SmartScreen may warn on the
  first run.
- Toast notifications need notifications enabled for desktop apps in Windows
  Settings. The chimes do not depend on them.
- The capsule's right-click menu is a native Windows menu, so it follows the
  Windows theme rather than the app theme.
- Rain on Leaves is a fixed recording, so its character cannot be adjusted like
  the two synthesised layers.
- One instance at a time.

## Development helpers

```bash
# render the three layers, the default mix, the four chimes and the icon
cargo run --release -- --probe

# open the audio device, play the mix and one chime, print peak levels,
# and send a test notification
cargo run --release -- --probe --probe-audio
```

`--probe` writes WAV files and `icon.png` to `%TEMP%\ambient-pomodoro-probe`.

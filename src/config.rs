//! Local configuration: schema, defaults, atomic load/save.
//!
//! Everything lives in `%LOCALAPPDATA%\AmbientPomodoro\config.json`.
//! No network, no cloud, no telemetry.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::timer::PersistedTimer;

pub const TRACK_COUNT: usize = 3;

/// Schema version. 2 moved the window to a bottom-right anchor and changed the
/// default ambience mix.
pub const VERSION: u32 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TimerPrefs {
    pub work_minutes: u32,
    pub short_break_minutes: u32,
    pub long_break_minutes: u32,
    pub long_break_enabled: bool,
    pub sessions_before_long_break: u32,
    pub auto_start_break: bool,
    pub auto_start_work: bool,
}

impl Default for TimerPrefs {
    fn default() -> Self {
        Self {
            work_minutes: 25,
            short_break_minutes: 5,
            long_break_minutes: 15,
            long_break_enabled: true,
            sessions_before_long_break: 4,
            auto_start_break: true,
            auto_start_work: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationPrefs {
    pub master_enabled: bool,
    pub work_start: bool,
    pub work_end: bool,
    pub break_start: bool,
    pub break_end: bool,
    pub volume: f32,
    pub desktop_toasts: bool,
}

impl Default for NotificationPrefs {
    fn default() -> Self {
        Self {
            master_enabled: true,
            work_start: true,
            work_end: true,
            break_start: true,
            break_end: true,
            volume: 0.7,
            desktop_toasts: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackPref {
    pub enabled: bool,
    pub volume: f32,
}

impl Default for TrackPref {
    fn default() -> Self {
        Self {
            enabled: true,
            volume: 0.5,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioPrefs {
    pub master_volume: f32,
    pub tracks: [TrackPref; TRACK_COUNT],
    pub playing: bool,
}

impl Default for AudioPrefs {
    fn default() -> Self {
        Self {
            master_volume: 0.7,
            // Mix from the reference screenshot: Light Rain 20%, Rain on
            // Leaves 0% (on, but silent), Brown Noise 70%.
            tracks: [
                TrackPref {
                    enabled: true,
                    volume: 0.20,
                },
                TrackPref {
                    enabled: true,
                    volume: 0.0,
                },
                TrackPref {
                    enabled: true,
                    volume: 0.70,
                },
            ],
            playing: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayPrefs {
    pub always_on_top: bool,
    pub close_to_tray: bool,
    /// Device name of the preferred monitor, e.g. `\\.\DISPLAY1`.
    pub monitor: Option<String>,
    /// Gap from the screen edges, in logical pixels.
    pub edge_margin: f32,
}

impl Default for DisplayPrefs {
    fn default() -> Self {
        Self {
            always_on_top: true,
            close_to_tray: true,
            monitor: None,
            edge_margin: 24.0,
        }
    }
}

/// Saved physical window placement, validated against the live display setup.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WindowGeometry {
    pub monitor: String,
    pub x: i32,
    pub y: i32,
    /// Work area that the placement was computed for: `[left, top, right, bottom]`.
    pub work_area: [i32; 4],
    pub dpi: u32,
    /// True once the user dragged the window, so display changes must not re-anchor it.
    pub manual: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppData {
    pub version: u32,
    pub theme: ThemeMode,
    pub timer: TimerPrefs,
    pub notification: NotificationPrefs,
    pub audio: AudioPrefs,
    pub display: DisplayPrefs,
    pub geometry: Option<WindowGeometry>,
    pub timer_state: Option<PersistedTimer>,
    /// One-time hints already shown to the user.
    pub hint_tray_shown: bool,
}

impl AppData {
    pub fn defaults() -> Self {
        Self {
            version: VERSION,
            theme: ThemeMode::System,
            timer: TimerPrefs::default(),
            notification: NotificationPrefs::default(),
            audio: AudioPrefs::default(),
            display: DisplayPrefs::default(),
            geometry: None,
            timer_state: None,
            hint_tray_shown: false,
        }
    }

    /// Bring an older file up to date without touching real user choices.
    pub fn migrate(&mut self) {
        if self.version >= VERSION {
            self.version = VERSION;
            return;
        }
        if self.version < 2 {
            // Only replace the mix if it is still the untouched old default.
            let old = [0.55f32, 0.35, 0.30];
            let untouched = self
                .audio
                .tracks
                .iter()
                .zip(old)
                .all(|(t, v)| t.enabled && (t.volume - v).abs() < 1e-4)
                && (self.audio.master_volume - 0.7).abs() < 1e-4;
            if untouched {
                let playing = self.audio.playing;
                self.audio = AudioPrefs::default();
                self.audio.playing = playing;
            }
            // Saved coordinates came from the old bottom-left anchor; a fresh
            // calculation puts the window in the bottom-right corner.
            self.geometry = None;
        }
        self.version = VERSION;
    }

    /// Keep every value inside a sane range.
    pub fn sanitize(&mut self) {
        let t = &mut self.timer;
        t.work_minutes = t.work_minutes.clamp(1, 180);
        t.short_break_minutes = t.short_break_minutes.clamp(1, 60);
        t.long_break_minutes = t.long_break_minutes.clamp(1, 120);
        t.sessions_before_long_break = t.sessions_before_long_break.clamp(1, 12);

        let n = &mut self.notification;
        n.volume = clamp01(n.volume);

        let a = &mut self.audio;
        a.master_volume = clamp01(a.master_volume);
        for track in a.tracks.iter_mut() {
            track.volume = clamp01(track.volume);
        }

        self.display.edge_margin = self.display.edge_margin.clamp(0.0, 240.0);
    }
}

fn clamp01(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("AmbientPomodoro")
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

/// Load the configuration, falling back to defaults on any error.
pub fn load() -> AppData {
    load_from(&config_path())
}

pub fn load_from(path: &Path) -> AppData {
    match fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<AppData>(&text) {
            Ok(mut data) => {
                data.migrate();
                data.sanitize();
                data
            }
            Err(_) => {
                // Keep the damaged file for support, then start clean.
                let _ = fs::copy(path, data_dir().join("config.broken.json"));
                let mut data = AppData::defaults();
                data.migrate();
                data.sanitize();
                data
            }
        },
        Err(_) => {
            let mut data = AppData::defaults();
            data.migrate();
            data.sanitize();
            data
        }
    }
}

/// Write the configuration atomically: temp file, flush, then replace.
pub fn save(data: &AppData) -> std::io::Result<()> {
    save_to(&config_path(), data)
}

pub fn save_to(path: &Path, data: &AppData) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let json = serde_json::to_string_pretty(data).map_err(std::io::Error::other)?;
    let mut tmp_name = path.file_name().unwrap_or_default().to_os_string();
    tmp_name.push(".tmp");
    let tmp = path.with_file_name(tmp_name);
    {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(json.as_bytes())?;
        file.sync_all()?;
    }
    // On Windows a rename over an existing file needs replace semantics.
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_requested_mix() {
        let data = AppData::defaults();
        assert_eq!(data.timer.work_minutes, 25);
        assert_eq!(data.timer.short_break_minutes, 5);
        assert_eq!(data.timer.long_break_minutes, 15);
        assert_eq!(data.timer.sessions_before_long_break, 4);
        assert!(
            data.audio.tracks[0].enabled
                && data.audio.tracks[1].enabled
                && data.audio.tracks[2].enabled
        );
        assert!((data.audio.master_volume - 0.70).abs() < 1e-6);
        assert!((data.audio.tracks[0].volume - 0.20).abs() < 1e-6);
        assert!((data.audio.tracks[1].volume - 0.00).abs() < 1e-6);
        assert!((data.audio.tracks[2].volume - 0.70).abs() < 1e-6);
        assert!(!data.audio.playing, "ambience must not start by itself");
    }

    #[test]
    fn upgrade_replaces_only_untouched_audio_defaults() {
        // An old, never-customised file gets the new mix and a fresh position.
        let mut old = AppData::defaults();
        old.version = 1;
        old.audio.tracks = [
            TrackPref {
                enabled: true,
                volume: 0.55,
            },
            TrackPref {
                enabled: true,
                volume: 0.35,
            },
            TrackPref {
                enabled: true,
                volume: 0.30,
            },
        ];
        old.geometry = Some(WindowGeometry {
            monitor: "\\\\.\\DISPLAY1".into(),
            x: 24,
            y: 824,
            work_area: [0, 32, 1920, 1080],
            dpi: 96,
            manual: false,
        });
        old.migrate();
        assert_eq!(old.version, VERSION);
        assert!((old.audio.tracks[0].volume - 0.20).abs() < 1e-6);
        assert!((old.audio.tracks[2].volume - 0.70).abs() < 1e-6);
        assert!(
            old.geometry.is_none(),
            "old bottom-left position is dropped"
        );

        // A customised file keeps every value.
        let mut custom = AppData::defaults();
        custom.version = 1;
        custom.audio.tracks[0].volume = 0.42;
        custom.audio.tracks[1].volume = 0.55;
        custom.migrate();
        assert!((custom.audio.tracks[0].volume - 0.42).abs() < 1e-6);
        assert!((custom.audio.tracks[1].volume - 0.55).abs() < 1e-6);
    }

    #[test]
    fn sanitize_clamps_wild_values() {
        let mut data = AppData::defaults();
        data.timer.work_minutes = 0;
        data.timer.long_break_minutes = 900;
        data.audio.master_volume = 4.0;
        data.audio.tracks[2].volume = f32::NAN;
        data.display.edge_margin = -5.0;
        data.sanitize();
        assert_eq!(data.timer.work_minutes, 1);
        assert_eq!(data.timer.long_break_minutes, 120);
        assert_eq!(data.audio.master_volume, 1.0);
        assert_eq!(data.audio.tracks[2].volume, 0.0);
        assert_eq!(data.display.edge_margin, 0.0);
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir =
            std::env::temp_dir().join(format!("ambient-pomodoro-test-{}", std::process::id()));
        let path = dir.join("config.json");
        let mut data = AppData::defaults();
        data.timer.work_minutes = 42;
        data.audio.tracks[1].volume = 0.11;
        data.theme = ThemeMode::Light;
        data.display.monitor = Some("\\\\.\\DISPLAY2".into());
        save_to(&path, &data).expect("save");
        assert!(path.exists());
        let loaded = load_from(&path);
        assert_eq!(loaded.timer.work_minutes, 42);
        assert!((loaded.audio.tracks[1].volume - 0.11).abs() < 1e-6);
        assert_eq!(loaded.theme, ThemeMode::Light);
        assert_eq!(loaded.display.monitor.as_deref(), Some("\\\\.\\DISPLAY2"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn damaged_file_falls_back_to_defaults() {
        let dir = std::env::temp_dir().join(format!("ambient-pomodoro-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(&path, "{ not json").unwrap();
        let loaded = load_from(&path);
        assert_eq!(loaded.timer.work_minutes, 25);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

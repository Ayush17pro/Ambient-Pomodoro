//! Application state and the glue between the timer, audio, tray and windows.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{Color32, ViewportCommand};

use crate::audio::engine::AudioEngine;
use crate::config::{self, AppData, TrackPref, WindowGeometry, TRACK_COUNT};
use crate::platform::{
    icon, notify,
    tray::{Event as TrayEvent, Tray},
    win::{self, Monitor},
};
use crate::timer::{Clock, ClockState, Pomodoro, Session, TimerEvent};
use crate::ui::{
    floating::{self, FloatingAction, FloatingModel, Mode},
    settings::{self, Action as SettingsAction},
    theme::{self, Palette},
};

pub struct App {
    data: AppData,
    clock: Arc<Clock>,
    audio: Option<AudioEngine>,
    tray: Option<Tray>,
    palette: Palette,
    system_light: bool,
    monitors: Vec<Monitor>,
    settings_open: bool,
    settings_section: usize,
    settings_egg: settings::Egg,
    placed: bool,
    /// Expanded / ready or compact / running.
    compact: bool,
    /// The user asked for the full controls and this session stays expanded.
    pin_expanded: bool,
    anim: Option<SizeAnim>,
    anim_alpha: f32,
    last_size: (i32, i32),
    last_ppp: f32,
    suppress_move_until: Option<Instant>,
    dirty_at: Option<Instant>,
    banner: Option<(String, Instant)>,
    preview: Option<Preview>,
    quitting: bool,
    last_display_cfg: (Option<String>, f32),
    main_hwnd: isize,
    /// The settings window handle, rounded once it exists.
    settings_hwnd: isize,
    /// The frameless, region-free shape has been applied to this window.
    settings_shaped: bool,
    /// Last window region applied to the timer window on Windows 10.
    main_region: Option<(i32, i32, bool)>,
}

/// A short window resize between the two modes.
#[derive(Clone, Copy)]
struct SizeAnim {
    from: egui::Vec2,
    to: egui::Vec2,
    start: Instant,
}

const TRANSITION_SECS: f32 = 0.17;

impl SizeAnim {
    fn t(&self) -> f32 {
        (self.start.elapsed().as_secs_f32() / TRANSITION_SECS).clamp(0.0, 1.0)
    }

    fn current(&self) -> egui::Vec2 {
        let t = self.t();
        let eased = 1.0 - (1.0 - t).powi(3);
        self.from + (self.to - self.from) * eased
    }
}

struct Preview {
    track: usize,
    until: Instant,
    saved_tracks: [TrackPref; TRACK_COUNT],
    saved_playing: bool,
}

fn banner_for(event: TimerEvent) -> &'static str {
    match event {
        TimerEvent::WorkStarted => "专注已开始",
        TimerEvent::WorkEnded => "专注完成",
        TimerEvent::BreakStarted => "休息已开始",
        TimerEvent::BreakEnded => "休息结束",
    }
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = cc.egui_ctx.clone();

        notify::register();
        win::set_app_user_model_id(notify::APP_ID);

        let mut data = config::load();
        data.sanitize();

        let system_light = win::system_is_light();
        let palette = theme::for_mode(data.theme, system_light);
        theme::install_fonts(&ctx);
        theme::apply_style(&ctx, &palette);

        let monitors = win::monitors();
        let mut timer = match data.timer_state.clone() {
            Some(saved) => Pomodoro::restore(saved, &data.timer),
            None => Pomodoro::new(&data.timer),
        };
        // A session that ran out while the app was closed advances silently.
        if timer.expired() {
            let _ = timer.complete(&data.timer);
        }
        let timer_running = timer.running;
        let clock = Clock::new(timer, data.timer.clone());

        let audio = AudioEngine::start();
        clock.set_audio(Some(audio.handle()));
        clock.set_toasts(data.notification.desktop_toasts);
        clock.start_ticker(ctx.clone());

        let tray = Tray::start(ctx.clone());
        if let Some(tray) = &tray {
            tray.attach_clock(Arc::clone(&clock));
        }

        let last_display_cfg = (data.display.monitor.clone(), data.display.edge_margin);

        let app = Self {
            data,
            clock,
            audio: Some(audio),
            tray,
            palette,
            system_light,
            monitors,
            settings_open: false,
            settings_section: 0,
            settings_egg: settings::Egg::default(),
            placed: false,
            // A timer restored in the running state opens as the capsule.
            compact: timer_running,
            pin_expanded: false,
            anim: None,
            anim_alpha: 1.0,
            last_size: (0, 0),
            last_ppp: 0.0,
            suppress_move_until: None,
            dirty_at: None,
            banner: None,
            preview: None,
            quitting: false,
            last_display_cfg,
            main_hwnd: 0,
            settings_hwnd: 0,
            settings_shaped: false,
            main_region: None,
        };
        app.push_audio();
        app.sync_tray_running();
        app
    }

    // -----------------------------------------------------------------------
    // Window placement
    // -----------------------------------------------------------------------

    /// Logical size of the window for the active mode.
    fn target_size(&self) -> egui::Vec2 {
        if self.compact {
            egui::vec2(floating::CAPSULE_W, floating::CAPSULE_H)
        } else {
            egui::vec2(floating::EXPANDED_W, floating::EXPANDED_H)
        }
    }

    fn window_size_physical(&self, ppp: f32) -> (i32, i32) {
        let size = self.target_size();
        ((size.x * ppp).round() as i32, (size.y * ppp).round() as i32)
    }

    fn window_level(&self) -> egui::WindowLevel {
        if self.data.display.always_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        }
    }

    fn apply_window_level(&self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(self.window_level()));
    }

    fn place_window(&mut self, ctx: &egui::Context) {
        self.place_with_size(ctx, self.target_size());
    }

    /// Resize the window to `logical` and keep it on the same anchor.
    fn place_with_size(&mut self, ctx: &egui::Context, logical: egui::Vec2) {
        let ppp = ctx.pixels_per_point().max(0.5);
        let size = (
            (logical.x * ppp).round() as i32,
            (logical.y * ppp).round() as i32,
        );
        let prev = if self.last_size.0 > 0 && self.last_size.1 > 0 {
            Some(self.last_size)
        } else {
            None
        };
        let placement = win::resolve_placement(
            self.data.geometry.as_ref(),
            &self.monitors,
            self.data.display.monitor.as_deref(),
            self.data.display.edge_margin,
            size,
            prev,
        );
        if let Some(pl) = placement {
            self.suppress_move_until = Some(Instant::now() + Duration::from_millis(700));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(logical));
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(
                pl.x as f32 / ppp,
                pl.y as f32 / ppp,
            )));
            self.apply_window_level(ctx);
            self.data.geometry = Some(WindowGeometry {
                monitor: pl.monitor,
                x: pl.x,
                y: pl.y,
                work_area: pl.work,
                dpi: pl.dpi,
                manual: pl.manual,
            });
            self.last_ppp = ppp;
            self.last_size = size;
            self.placed = true;
            self.mark_dirty();
            ctx.request_repaint();
        }
    }

    /// Switch between expanded and compact, with a short resize animation.
    fn set_compact(&mut self, ctx: &egui::Context, compact: bool) {
        if self.compact == compact {
            return;
        }
        self.compact = compact;
        if !self.placed {
            return;
        }
        let from = self.anim.map(|a| a.current()).unwrap_or_else(|| {
            let ppp = self.last_ppp.max(0.5);
            egui::vec2(self.last_size.0 as f32 / ppp, self.last_size.1 as f32 / ppp)
        });
        let to = self.target_size();
        if (from - to).length() < 0.5 {
            return;
        }
        self.anim = Some(SizeAnim {
            from,
            to,
            start: Instant::now(),
        });
        self.anim_alpha = 0.35;
        ctx.request_repaint();
    }

    /// Drive the resize animation; also guarantees the final size is applied.
    fn drive_transition(&mut self, ctx: &egui::Context) {
        let Some(anim) = self.anim else { return };
        let t = anim.t();
        let size = anim.current();
        self.place_with_size(ctx, size);
        self.anim_alpha = (0.35 + 0.65 * (1.0 - (1.0 - t).powi(3))).clamp(0.0, 1.0);
        if t >= 1.0 {
            self.anim = None;
            self.anim_alpha = 1.0;
            self.place_with_size(ctx, self.target_size());
        } else {
            ctx.request_repaint();
        }
    }

    /// A display change, or a DPI change on the monitor we live on.
    fn sync_display(&mut self, ctx: &egui::Context, force: bool) {
        let before = monitor_signature(&self.monitors);
        let fresh = win::monitors();
        let after = monitor_signature(&fresh);
        let monitors_changed = before != after;
        if monitors_changed || force {
            self.monitors = fresh;
        }

        let ppp = ctx.pixels_per_point().max(0.5);
        let scale_changed = (ppp - self.last_ppp).abs() > 0.01;
        if !monitors_changed && !scale_changed && !force {
            return;
        }

        let size = self.window_size_physical(ppp);
        let prev = if self.last_size.0 > 0 {
            Some(self.last_size)
        } else {
            None
        };
        if let Some(pl) = win::resolve_placement(
            self.data.geometry.as_ref(),
            &self.monitors,
            self.data.display.monitor.as_deref(),
            self.data.display.edge_margin,
            size,
            prev,
        ) {
            self.suppress_move_until = Some(Instant::now() + Duration::from_millis(600));
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(
                pl.x as f32 / ppp,
                pl.y as f32 / ppp,
            )));
            self.data.geometry = Some(WindowGeometry {
                monitor: pl.monitor,
                x: pl.x,
                y: pl.y,
                work_area: pl.work,
                dpi: pl.dpi,
                manual: pl.manual,
            });
        }
        self.last_size = size;
        self.last_ppp = ppp;
        self.mark_dirty();
        ctx.request_repaint();
    }

    fn track_user_move(&mut self, ctx: &egui::Context) {
        if !self.placed {
            return;
        }
        if let Some(until) = self.suppress_move_until {
            if Instant::now() < until {
                return;
            }
            self.suppress_move_until = None;
        }
        let ppp = ctx.pixels_per_point().max(0.5);
        let outer = ctx.input(|i| i.viewport().outer_rect);
        let Some(rect) = outer else { return };
        let x = (rect.min.x * ppp).round() as i32;
        let y = (rect.min.y * ppp).round() as i32;
        let w = (rect.width() * ppp).round() as i32;
        let h = (rect.height() * ppp).round() as i32;
        let Some(geo) = self.data.geometry.clone() else {
            return;
        };
        if (geo.x - x).abs() <= 1 && (geo.y - y).abs() <= 1 {
            return;
        }
        let Some(monitor) = win::monitor_at(&self.monitors, x + w / 2, y + h / 2) else {
            return;
        };
        self.data.geometry = Some(WindowGeometry {
            monitor: monitor.name.clone(),
            x,
            y,
            work_area: monitor.work,
            dpi: monitor.dpi,
            manual: true,
        });
        self.mark_dirty();
    }

    // -----------------------------------------------------------------------
    // Timer control
    // -----------------------------------------------------------------------

    fn toggle_timer(&mut self, ctx: &egui::Context) {
        if let Some(event) = self.clock.toggle() {
            self.banner = Some((
                banner_for(event).to_string(),
                Instant::now() + Duration::from_secs(4),
            ));
        }
        let running = self.clock.snapshot().running;
        if running && !self.pin_expanded {
            // Starting from the ready view turns the window into the capsule.
            self.set_compact(ctx, true);
        }
        self.after_timer_change(ctx);
    }

    /// Stop the active timer: back to the ready view with a full session.
    fn stop_timer(&mut self, ctx: &egui::Context) {
        self.clock.reset();
        self.pin_expanded = false;
        self.banner = Some((
            "已停止".to_string(),
            Instant::now() + Duration::from_secs(2),
        ));
        self.set_compact(ctx, false);
        self.after_timer_change(ctx);
    }

    /// Begin the session after one that ended with automatic start off.
    fn start_next_session(&mut self, ctx: &egui::Context) {
        let prefs = self.data.timer.clone();
        let waiting = self
            .clock
            .with(|timer| !timer.running && timer.remaining <= 0.0);
        if waiting {
            self.clock.with(|timer| timer.next_and_start(&prefs));
            let session = self.clock.snapshot().session;
            self.clock.announce(if session == Session::Work {
                TimerEvent::WorkStarted
            } else {
                TimerEvent::BreakStarted
            });
        }
        self.after_timer_change(ctx);
    }

    /// The right-click menu of the compact capsule.
    fn open_capsule_menu(&mut self, ctx: &egui::Context) {
        let state = self.clock.snapshot();
        let completed = !state.running && state.remaining <= 0.01;
        let toggle_label = if state.running {
            "暂停"
        } else if completed {
            "开始下一阶段"
        } else {
            "继续"
        };
        let items: [(u32, &str); 6] = [
            (1, toggle_label),
            (2, "停止计时"),
            (3, "展开计时器"),
            (0, ""),
            (4, "设置"),
            (5, "退出应用"),
        ];
        let Some(choice) = win::context_menu(self.main_hwnd, &items) else {
            return;
        };
        match choice {
            1 => {
                if completed {
                    self.start_next_session(ctx);
                } else {
                    self.toggle_timer(ctx);
                }
            }
            2 => self.stop_timer(ctx),
            3 => {
                self.pin_expanded = true;
                self.set_compact(ctx, false);
                ctx.request_repaint();
            }
            4 => {
                self.settings_open = true;
                ctx.request_repaint();
            }
            5 => self.request_quit(ctx),
            _ => {}
        }
    }

    /// The one shutdown path for the close button, the tray and the capsule
    /// menu: stop the timer, persist, silence audio, remove the tray icon.
    fn request_quit(&mut self, ctx: &egui::Context) {
        if self.quitting {
            return;
        }
        self.quitting = true;
        self.clock.stop();
        self.preview = None;
        self.data.audio.playing = false;
        self.push_audio();
        self.save_now();
        // Dropping the engine joins its thread and releases the device.
        self.audio = None;
        if let Some(tray) = &self.tray {
            tray.quit();
        }
        self.settings_open = false;
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    fn reset_timer(&mut self, ctx: &egui::Context) {
        self.clock.with(|timer| timer.reset());
        self.banner = Some((
            "计时已重置".to_string(),
            Instant::now() + Duration::from_secs(2),
        ));
        self.after_timer_change(ctx);
    }

    fn skip_session(&mut self, ctx: &egui::Context) {
        let prefs = self.data.timer.clone();
        let events = self.clock.with(|timer| timer.skip(&prefs));
        for event in &events {
            self.clock.announce(*event);
        }
        let session = self.clock.snapshot().session;
        self.banner = Some((
            format!("已跳到{}", session.label()),
            Instant::now() + Duration::from_secs(3),
        ));
        self.after_timer_change(ctx);
    }

    /// Events produced by the background clock (session ended while we slept).
    fn collect_events(&mut self) {
        let events = self.clock.take_events();
        if let Some(last) = events.last() {
            self.banner = Some((
                banner_for(*last).to_string(),
                Instant::now() + Duration::from_secs(4),
            ));
            // Persist the transition as soon as the window is active again.
            self.mark_dirty();
        }
    }

    fn after_timer_change(&mut self, ctx: &egui::Context) {
        self.mark_dirty();
        self.sync_tray_running();
        ctx.request_repaint();
    }

    fn sync_tray_running(&self) {
        if let Some(tray) = &self.tray {
            tray.set_running(self.clock.snapshot().running);
        }
    }

    // -----------------------------------------------------------------------
    // Audio
    // -----------------------------------------------------------------------

    fn effective_tracks(&self) -> [TrackPref; TRACK_COUNT] {
        let mut tracks = self.data.audio.tracks;
        if let Some(preview) = &self.preview {
            for (i, track) in tracks.iter_mut().enumerate() {
                if i == preview.track {
                    track.enabled = true;
                    track.volume = track.volume.max(0.6);
                } else {
                    track.enabled = false;
                }
            }
        }
        tracks
    }

    fn push_audio(&self) {
        let Some(audio) = &self.audio else { return };
        let shared = &audio.shared;
        let playing = self.data.audio.playing || self.preview.is_some();
        shared.playing.store(playing, Ordering::Relaxed);
        shared
            .master
            .store(self.data.audio.master_volume.to_bits(), Ordering::Relaxed);
        let tracks = self.effective_tracks();
        for (i, track) in tracks.iter().enumerate() {
            shared.track_on[i].store(track.enabled, Ordering::Relaxed);
            shared.track_vol[i].store(track.volume.to_bits(), Ordering::Relaxed);
        }
        shared
            .notes_on
            .store(self.data.notification.master_enabled, Ordering::Relaxed);
        shared
            .notes_vol
            .store(self.data.notification.volume.to_bits(), Ordering::Relaxed);
        let n = &self.data.notification;
        for (i, flag) in [n.work_start, n.work_end, n.break_start, n.break_end]
            .iter()
            .enumerate()
        {
            shared.note_enabled[i].store(*flag, Ordering::Relaxed);
        }
        self.clock.set_toasts(n.desktop_toasts);
    }

    fn toggle_ambience(&mut self, ctx: &egui::Context) {
        self.data.audio.playing = !self.data.audio.playing;
        if self.data.audio.playing && !self.data.audio.tracks.iter().any(|t| t.enabled) {
            for track in self.data.audio.tracks.iter_mut() {
                track.enabled = true;
            }
        }
        self.push_audio();
        self.mark_dirty();
        ctx.request_repaint();
    }

    fn preview_track(&mut self, index: usize, ctx: &egui::Context) {
        let saved_tracks = self.data.audio.tracks;
        let saved_playing = self.data.audio.playing;
        self.preview = Some(Preview {
            track: index,
            until: Instant::now() + Duration::from_secs(8),
            saved_tracks,
            saved_playing,
        });
        self.push_audio();
        ctx.request_repaint_after(Duration::from_millis(200));
    }

    fn poll_preview(&mut self, ctx: &egui::Context) {
        let expired = match &self.preview {
            Some(preview) => Instant::now() >= preview.until,
            None => false,
        };
        if expired {
            if let Some(preview) = self.preview.take() {
                self.data.audio.tracks = preview.saved_tracks;
                self.data.audio.playing = preview.saved_playing;
            }
            self.push_audio();
            ctx.request_repaint();
        } else if self.preview.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }

    // -----------------------------------------------------------------------
    // Settings
    // -----------------------------------------------------------------------

    fn after_settings_change(&mut self, ctx: &egui::Context) {
        self.data.sanitize();
        self.clock.set_prefs(self.data.timer.clone());
        self.clock
            .with(|timer| timer.sync_durations(&self.data.timer));
        self.push_audio();

        let new_palette = theme::for_mode(self.data.theme, self.system_light);
        if new_palette.bg != self.palette.bg || new_palette.dark != self.palette.dark {
            self.palette = new_palette;
            theme::apply_style(ctx, &self.palette);
        }
        self.apply_window_level(ctx);

        let display_cfg = (
            self.data.display.monitor.clone(),
            self.data.display.edge_margin,
        );
        if display_cfg != self.last_display_cfg {
            self.last_display_cfg = display_cfg;
            self.data.geometry = None;
            self.placed = false;
        }
        self.mark_dirty();
        ctx.request_repaint();
    }

    fn handle_settings_action(&mut self, action: SettingsAction, ctx: &egui::Context) {
        match action {
            SettingsAction::Close => self.settings_open = false,
            SettingsAction::PreviewNote(kind) => {
                if let Some(audio) = &self.audio {
                    audio.preview_chime(kind);
                }
            }
            SettingsAction::PreviewTrack(index) => self.preview_track(index, ctx),
            SettingsAction::ToggleAmbience => self.toggle_ambience(ctx),
            SettingsAction::ResetPosition => {
                self.data.geometry = None;
                self.placed = false;
                self.mark_dirty();
                ctx.request_repaint();
            }
        }
    }

    // -----------------------------------------------------------------------
    // Persistence
    // -----------------------------------------------------------------------

    fn mark_dirty(&mut self) {
        self.dirty_at = Some(Instant::now());
    }

    fn save_now(&mut self) {
        self.data.timer_state = Some(self.clock.persist_state());
        if let Err(err) = config::save(&self.data) {
            eprintln!("could not save settings: {err}");
        }
        self.dirty_at = None;
    }

    fn maybe_save(&mut self, ctx: &egui::Context) {
        if let Some(at) = self.dirty_at {
            let elapsed = at.elapsed();
            if elapsed >= Duration::from_millis(700) {
                self.save_now();
            } else {
                ctx.request_repaint_after(Duration::from_millis(750) - elapsed);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Events and rendering
    // -----------------------------------------------------------------------

    fn drain_tray_events(&mut self, ctx: &egui::Context) {
        let mut events = Vec::new();
        if let Some(tray) = &self.tray {
            while let Ok(event) = tray.events.try_recv() {
                events.push(event);
            }
        }
        for event in events {
            match event {
                TrayEvent::Show => {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                    ctx.request_repaint();
                }
                TrayEvent::ToggleTimer => self.toggle_timer(ctx),
                TrayEvent::TimerSynced => {
                    // The tray already changed the timer; follow with the UI.
                    let running = self.clock.snapshot().running;
                    if running && !self.pin_expanded {
                        self.set_compact(ctx, true);
                    }
                    self.after_timer_change(ctx);
                }
                TrayEvent::ResetTimer => self.reset_timer(ctx),
                TrayEvent::OpenSettings => {
                    self.settings_open = true;
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                    ctx.request_repaint();
                }
                TrayEvent::Quit => self.request_quit(ctx),
                TrayEvent::DisplayChanged => {
                    self.system_light = win::system_is_light();
                    self.refresh_theme(ctx);
                    self.sync_display(ctx, false);
                }
            }
        }
    }

    fn refresh_theme(&mut self, ctx: &egui::Context) {
        let palette = theme::for_mode(self.data.theme, self.system_light);
        if palette.bg != self.palette.bg || palette.dark != self.palette.dark {
            self.palette = palette;
            theme::apply_style(ctx, &self.palette);
            ctx.request_repaint();
        }
    }

    fn handle_close(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.quitting || !self.data.display.close_to_tray {
            self.save_now();
            return;
        }
        ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        if !self.data.hint_tray_shown {
            self.data.hint_tray_shown = true;
            self.mark_dirty();
            notify::toast(
                "仍在后台运行",
                "Ambient Pomodoro 已收起到系统托盘。右键单击托盘图标即可打开菜单。",
            );
        }
    }

    fn render_floating(&mut self, ctx: &egui::Context, state: &ClockState) {
        let now = Instant::now();
        if let Some((_, until)) = &self.banner {
            if now >= *until {
                self.banner = None;
            }
        }
        let status = match &self.banner {
            Some((text, _)) => text.clone(),
            None => {
                if state.running {
                    "计时中".to_string()
                } else if state.fresh {
                    "准备就绪".to_string()
                } else {
                    "已暂停".to_string()
                }
            }
        };
        let model = FloatingModel {
            palette: &self.palette,
            mode: if self.compact {
                Mode::Compact
            } else {
                Mode::Expanded
            },
            opacity: self.anim_alpha,
            session: state.session,
            time: format_time(state.remaining),
            progress: state.progress,
            running: state.running,
            toggle_tip: if state.running {
                "暂停计时"
            } else if state.remaining <= 0.0 {
                "开始下一阶段"
            } else if state.fresh {
                "开始计时"
            } else {
                "继续计时"
            },
            ambience_playing: self.data.audio.playing || self.preview.is_some(),
            status: &status,
        };
        let actions = floating::show(ctx, &model);
        for action in actions {
            match action {
                FloatingAction::Toggle => self.toggle_timer(ctx),
                FloatingAction::Reset => self.reset_timer(ctx),
                FloatingAction::Skip => self.skip_session(ctx),
                FloatingAction::OpenSettings => {
                    self.settings_open = true;
                    ctx.request_repaint();
                }
                FloatingAction::ToggleAmbience => self.toggle_ambience(ctx),
                FloatingAction::Quit => self.request_quit(ctx),
                FloatingAction::ContextMenu => self.open_capsule_menu(ctx),
            }
        }
    }

    fn render_settings(&mut self, ctx: &egui::Context) {
        let audio_status = match &self.audio {
            Some(audio) => audio.status(),
            None => "音频引擎不可用".to_string(),
        };
        let config_path = config::config_path().display().to_string();
        let builder = egui::ViewportBuilder::default()
            .with_title("Ambient Pomodoro 设置")
            .with_inner_size([settings::SETTINGS_W, settings::SETTINGS_H])
            .with_min_inner_size([settings::SETTINGS_W, settings::SETTINGS_H])
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_taskbar(true)
            .with_window_level(egui::WindowLevel::Normal)
            .with_icon(std::sync::Arc::new(icon::egui_icon()));

        let mut close = false;
        let mut changed = false;
        let mut actions: Vec<SettingsAction> = Vec::new();

        let palette = &self.palette;
        let monitors = &self.monitors;
        let data = &mut self.data;
        let section = &mut self.settings_section;
        let egg = &mut self.settings_egg;
        let audio_status = audio_status.as_str();
        let config_path = config_path.as_str();

        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("settings"),
            builder,
            |ctx, _class| {
                if ctx.input(|i| i.viewport().close_requested()) {
                    close = true;
                }
                let mut model = settings::Model {
                    data,
                    palette,
                    monitors,
                    audio_status,
                    config_path,
                    section,
                    egg,
                    changed: false,
                };
                actions = settings::show(ctx, &mut model);
                changed = model.changed;
            },
        );

        if close {
            self.settings_open = false;
        }
        if self.settings_open {
            self.round_settings_window(ctx);
        } else {
            self.settings_hwnd = 0;
            self.settings_shaped = false;
        }
        for action in actions {
            self.handle_settings_action(action, ctx);
        }
        if changed {
            self.after_settings_change(ctx);
        }
    }

    /// Remove the settings window frame and round its corners, so the surface,
    /// the border and the window bounds follow the same shape as the timer.
    fn round_settings_window(&mut self, ctx: &egui::Context) {
        if self.settings_shaped {
            return;
        }
        if self.settings_hwnd == 0 {
            match win::find_window("Ambient Pomodoro 设置") {
                Some(hwnd) => self.settings_hwnd = hwnd,
                None => return,
            }
        }
        // eframe ignores decorations on a child viewport, so strip the frame
        // and restore the client size the caption used to take.
        let ppp = ctx.pixels_per_point().max(0.5);
        let width = (settings::SETTINGS_W * ppp).round() as i32;
        let height = (settings::SETTINGS_H * ppp).round() as i32;
        win::round_window(self.settings_hwnd, width, height);
        if !win::has_per_pixel_alpha() {
            let radius = (settings::CARD_RADIUS * ppp).round() as i32;
            win::shape_rounded_region(self.settings_hwnd, 0, 0, width, height, radius);
        }
        self.settings_shaped = true;
        ctx.request_repaint();
    }

    /// On Windows 10 the OpenGL surface's transparent padding may show as an
    /// opaque black frame. Clip the window to the visible rounded card instead,
    /// so the desktop shows around the corners.
    fn shape_floating_window(&mut self, ctx: &egui::Context) {
        if win::has_per_pixel_alpha() || self.main_hwnd == 0 || !self.placed {
            return;
        }
        let key = (self.last_size.0, self.last_size.1, self.compact);
        if self.last_size.0 <= 0 || self.last_size.1 <= 0 || self.main_region == Some(key) {
            return;
        }
        let ppp = ctx.pixels_per_point().max(0.5);
        let inset = (floating::INSET * ppp).round() as i32;
        let width = self.last_size.0 - inset * 2;
        let height = self.last_size.1 - inset * 2;
        if width < 2 || height < 2 {
            return;
        }
        let radius = if self.compact {
            height / 2
        } else {
            (floating::CARD_RADIUS * ppp).round() as i32
        };
        win::shape_rounded_region(self.main_hwnd, inset, inset, width, height, radius);
        self.main_region = Some(key);
    }

    fn schedule_repaint(&self, ctx: &egui::Context, state: &ClockState) {
        if state.running {
            // Four updates a second is enough for a seconds display and a slow
            // progress line, and keeps background CPU use minimal.
            ctx.request_repaint_after(Duration::from_millis(250));
        } else if let Some((_, until)) = &self.banner {
            ctx.request_repaint_after(until.saturating_duration_since(Instant::now()));
        } else if let Some(at) = self.dirty_at {
            ctx.request_repaint_after(Duration::from_millis(750).saturating_sub(at.elapsed()));
        }
        // Otherwise nothing is requested: an idle, paused timer uses no CPU
        // until input, a tray command or a clock event arrives. Widget
        // animations ask for their own frames.
    }
}

/// The native handle of the timer window, used by the tray to restore it.
fn native_hwnd(frame: &eframe::Frame) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match frame.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.main_hwnd == 0 {
            if let Some(hwnd) = native_hwnd(frame) {
                self.main_hwnd = hwnd;
                if let Some(tray) = &self.tray {
                    tray.set_main_hwnd(hwnd);
                }
            }
        }
        if !self.placed {
            self.place_window(ctx);
        }
        self.drive_transition(ctx);
        self.shape_floating_window(ctx);
        self.drain_tray_events(ctx);
        self.poll_preview(ctx);
        self.collect_events();
        self.track_user_move(ctx);

        let ppp = ctx.pixels_per_point();
        if self.placed && self.last_ppp > 0.0 && (ppp - self.last_ppp).abs() > 0.01 {
            self.sync_display(ctx, false);
        }

        let state = self.clock.snapshot();
        self.render_floating(ctx, &state);
        if self.settings_open {
            self.render_settings(ctx);
        }

        self.handle_close(ctx);
        self.maybe_save(ctx);
        self.schedule_repaint(ctx, &state);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        Color32::TRANSPARENT.to_normalized_gamma_f32()
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.clock.stop();
        self.data.audio.playing = false;
        self.save_now();
        self.audio = None;
        if let Some(tray) = &self.tray {
            tray.quit();
        }
    }
}

fn format_time(seconds: f64) -> String {
    let total = seconds.max(0.0).ceil() as u64;
    let minutes = total / 60;
    let secs = total % 60;
    format!("{minutes:02}:{secs:02}")
}

fn monitor_signature(list: &[Monitor]) -> Vec<(String, [i32; 4], u32, bool)> {
    list.iter()
        .map(|m| (m.name.clone(), m.work, m.dpi, m.primary))
        .collect()
}

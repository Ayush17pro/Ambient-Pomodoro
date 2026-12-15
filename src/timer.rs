//! The Pomodoro state machine.
//!
//! Timing uses a monotonic `Instant` deadline, so the countdown never drifts
//! and stays correct while the app is in the background.

use serde::{Deserialize, Serialize};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::config::TimerPrefs;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Session {
    Work,
    ShortBreak,
    LongBreak,
}

impl Session {
    #[allow(dead_code)]
    pub fn is_break(self) -> bool {
        !matches!(self, Session::Work)
    }

    pub fn label(self) -> &'static str {
        match self {
            Session::Work => "Focus",
            Session::ShortBreak => "Short Break",
            Session::LongBreak => "Long Break",
        }
    }
}

/// Notification / sound events produced by the engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerEvent {
    WorkStarted,
    WorkEnded,
    BreakStarted,
    BreakEnded,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersistedTimer {
    pub session: Session,
    pub total_secs: f64,
    pub remaining_secs: f64,
    pub running: bool,
    pub deadline_unix: Option<f64>,
    pub completed: u32,
    /// The session ended and waits for the user, because automatic start is off.
    #[serde(default)]
    pub finished: bool,
}

pub fn session_duration(session: Session, prefs: &TimerPrefs) -> f64 {
    let minutes = match session {
        Session::Work => prefs.work_minutes,
        Session::ShortBreak => prefs.short_break_minutes,
        Session::LongBreak => prefs.long_break_minutes,
    };
    minutes.max(1) as f64 * 60.0
}

pub struct Pomodoro {
    pub session: Session,
    pub total: f64,
    pub remaining: f64,
    pub running: bool,
    pub completed: u32,
    /// The session ran out and waits at 00:00 for the next one.
    pub finished: bool,
    deadline: Option<Instant>,
    /// Wall-clock deadline, so sleep and clock-duration quirks cannot stretch a
    /// session. The monotonic deadline keeps the display smooth.
    wall_deadline: Option<f64>,
}

impl Pomodoro {
    pub fn new(prefs: &TimerPrefs) -> Self {
        let total = session_duration(Session::Work, prefs);
        Self {
            session: Session::Work,
            total,
            remaining: total,
            running: false,
            completed: 0,
            finished: false,
            deadline: None,
            wall_deadline: None,
        }
    }

    pub fn remaining_now(&self) -> f64 {
        match (self.running, self.deadline) {
            (true, Some(deadline)) => {
                let now = Instant::now();
                let monotonic = if deadline > now {
                    deadline.duration_since(now).as_secs_f64()
                } else {
                    0.0
                };
                match self.wall_deadline {
                    // A sleeping machine can pause the monotonic clock; the
                    // wall-clock deadline catches up on wake.
                    Some(wall) => monotonic.min((wall - unix_now()).max(0.0)),
                    None => monotonic,
                }
            }
            _ => self.remaining.max(0.0),
        }
    }

    /// 0.0 at the start of the session, 1.0 at the end.
    pub fn progress(&self) -> f32 {
        if self.total <= 0.0 {
            return 0.0;
        }
        let left = self.remaining_now();
        (1.0 - left / self.total).clamp(0.0, 1.0) as f32
    }

    pub fn is_fresh(&self) -> bool {
        !self.running && (self.remaining - self.total).abs() < 1e-6
    }

    pub fn start(&mut self) -> bool {
        if self.running {
            return false;
        }
        if self.remaining <= 0.0 {
            self.remaining = self.total;
        }
        self.deadline = Some(Instant::now() + std::time::Duration::from_secs_f64(self.remaining));
        self.wall_deadline = Some(unix_now() + self.remaining);
        self.running = true;
        true
    }

    pub fn pause(&mut self) {
        if self.running {
            self.remaining = self.remaining_now();
            self.running = false;
            self.deadline = None;
            self.wall_deadline = None;
        }
    }

    pub fn reset(&mut self) {
        self.running = false;
        self.finished = false;
        self.deadline = None;
        self.wall_deadline = None;
        self.remaining = self.total;
    }

    /// Hold the finished session at 00:00 until the user asks for the next one.
    fn wait_at_zero(&mut self) {
        self.running = false;
        self.finished = true;
        self.deadline = None;
        self.wall_deadline = None;
        self.remaining = 0.0;
    }

    /// Leave a finished session and start the next one right away.
    pub fn next_and_start(&mut self, prefs: &TimerPrefs) {
        let next = match self.session {
            Session::Work => self.next_break(prefs),
            _ => Session::Work,
        };
        self.enter(next, prefs, false);
        self.start();
    }

    /// Start the given session from the beginning.
    fn enter(&mut self, session: Session, prefs: &TimerPrefs, auto_start: bool) {
        self.session = session;
        self.total = session_duration(session, prefs);
        self.remaining = self.total;
        self.running = false;
        self.finished = false;
        self.deadline = None;
        self.wall_deadline = None;
        if auto_start {
            self.start();
        }
    }

    fn next_break(&self, prefs: &TimerPrefs) -> Session {
        let n = prefs.sessions_before_long_break.max(1);
        let long_due = prefs.long_break_enabled && self.completed > 0 && self.completed % n == 0;
        if long_due {
            Session::LongBreak
        } else {
            Session::ShortBreak
        }
    }

    /// Finish the current session and move on. Returns the events to announce.
    pub fn complete(&mut self, prefs: &TimerPrefs) -> Vec<TimerEvent> {
        let mut events = Vec::new();
        match self.session {
            Session::Work => {
                self.completed = self.completed.saturating_add(1);
                events.push(TimerEvent::WorkEnded);
                if prefs.auto_start_break {
                    let next = self.next_break(prefs);
                    self.enter(next, prefs, true);
                    events.push(TimerEvent::BreakStarted);
                } else {
                    self.wait_at_zero();
                }
            }
            _ => {
                events.push(TimerEvent::BreakEnded);
                if prefs.auto_start_work {
                    self.enter(Session::Work, prefs, true);
                    events.push(TimerEvent::WorkStarted);
                } else {
                    self.wait_at_zero();
                }
            }
        }
        events
    }

    /// True when the running session has reached its deadline.
    pub fn expired(&self) -> bool {
        self.running && self.remaining_now() <= 0.0
    }

    /// Move to the next session without counting the current one, used by Skip.
    pub fn skip(&mut self, prefs: &TimerPrefs) -> Vec<TimerEvent> {
        let mut events = Vec::new();
        match self.session {
            Session::Work => {
                let next = self.next_break(prefs);
                let auto = prefs.auto_start_break;
                self.enter(next, prefs, auto);
                if auto {
                    events.push(TimerEvent::BreakStarted);
                }
            }
            _ => {
                let auto = prefs.auto_start_work;
                self.enter(Session::Work, prefs, auto);
                if auto {
                    events.push(TimerEvent::WorkStarted);
                }
            }
        }
        events
    }

    /// Keep the visible duration in step with edited settings.
    pub fn sync_durations(&mut self, prefs: &TimerPrefs) {
        let fresh = self.is_fresh();
        let duration = session_duration(self.session, prefs);
        if fresh && (duration - self.total).abs() > 1e-6 {
            self.total = duration;
            self.remaining = duration;
        }
    }

    pub fn persist(&self) -> PersistedTimer {
        let deadline_unix = if self.running {
            Some(
                self.wall_deadline
                    .unwrap_or_else(|| unix_now() + self.remaining_now()),
            )
        } else {
            None
        };
        PersistedTimer {
            session: self.session,
            total_secs: self.total,
            remaining_secs: self.remaining_now(),
            running: self.running,
            deadline_unix,
            completed: self.completed,
            finished: self.finished,
        }
    }

    /// Restore a saved timer. A running timer longer than the session length is clamped.
    pub fn restore(saved: PersistedTimer, prefs: &TimerPrefs) -> Self {
        let total = if saved.total_secs > 0.0 {
            saved.total_secs
        } else {
            session_duration(saved.session, prefs)
        };
        let remaining = if saved.running {
            match saved.deadline_unix {
                Some(deadline) => (deadline - unix_now()).clamp(0.0, total),
                None => saved.remaining_secs.clamp(0.0, total),
            }
        } else {
            saved.remaining_secs.clamp(0.0, total)
        };
        let mut timer = Self {
            session: saved.session,
            total,
            remaining,
            running: false,
            completed: saved.completed,
            finished: saved.finished && remaining <= 0.0,
            deadline: None,
            wall_deadline: None,
        };
        if saved.running && remaining > 0.0 {
            timer.deadline = Some(Instant::now() + std::time::Duration::from_secs_f64(remaining));
            timer.wall_deadline = saved.deadline_unix.or(Some(unix_now() + remaining));
            timer.running = true;
        }
        timer
    }
}

// ---------------------------------------------------------------------------
// Background clock
// ---------------------------------------------------------------------------

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::audio::engine::AudioHandle;

/// The timer, shared with a background thread.
///
/// Rendering and the clock are independent: a hidden, minimised or covered
/// window never stops the countdown or its sounds.
#[derive(Clone)]
pub struct ClockState {
    pub session: Session,
    pub running: bool,
    pub remaining: f64,
    pub fresh: bool,
    pub progress: f32,
}

pub struct Clock {
    timer: Mutex<Pomodoro>,
    prefs: Mutex<TimerPrefs>,
    pending: Mutex<Vec<TimerEvent>>,
    audio: Mutex<Option<AudioHandle>>,
    toasts: AtomicBool,
    stopping: AtomicBool,
}

impl Clock {
    pub fn new(timer: Pomodoro, prefs: TimerPrefs) -> Arc<Self> {
        Arc::new(Self {
            timer: Mutex::new(timer),
            prefs: Mutex::new(prefs),
            pending: Mutex::new(Vec::new()),
            audio: Mutex::new(None),
            toasts: AtomicBool::new(true),
            stopping: AtomicBool::new(false),
        })
    }

    pub fn snapshot(&self) -> ClockState {
        let timer = self.timer.lock().unwrap();
        ClockState {
            session: timer.session,
            running: timer.running,
            remaining: timer.remaining_now(),
            fresh: timer.is_fresh(),
            progress: timer.progress(),
        }
    }

    pub fn with<R>(&self, f: impl FnOnce(&mut Pomodoro) -> R) -> R {
        f(&mut self.timer.lock().unwrap())
    }

    pub fn set_prefs(&self, prefs: TimerPrefs) {
        *self.prefs.lock().unwrap() = prefs;
    }

    fn prefs_snapshot(&self) -> TimerPrefs {
        self.prefs.lock().unwrap().clone()
    }

    pub fn set_audio(&self, handle: Option<AudioHandle>) {
        *self.audio.lock().unwrap() = handle;
    }

    pub fn set_toasts(&self, on: bool) {
        self.toasts.store(on, Ordering::Relaxed);
    }

    pub fn persist_state(&self) -> PersistedTimer {
        self.timer.lock().unwrap().persist()
    }

    pub fn take_events(&self) -> Vec<TimerEvent> {
        std::mem::take(&mut *self.pending.lock().unwrap())
    }

    pub fn announce(&self, event: TimerEvent) {
        let kind = match event {
            TimerEvent::WorkStarted => crate::audio::dsp::NoteKind::WorkStart,
            TimerEvent::WorkEnded => crate::audio::dsp::NoteKind::WorkEnd,
            TimerEvent::BreakStarted => crate::audio::dsp::NoteKind::BreakStart,
            TimerEvent::BreakEnded => crate::audio::dsp::NoteKind::BreakEnd,
        };
        if let Some(handle) = self.audio.lock().unwrap().as_ref() {
            handle.play_chime(kind);
        }
        if self.toasts.load(Ordering::Relaxed) {
            let (title, body) = match event {
                TimerEvent::WorkStarted => ("Focus started", "Your focus session is running."),
                TimerEvent::WorkEnded => ("Focus session complete", "Nice work. Take the break."),
                TimerEvent::BreakStarted => ("Break started", "Step away for a moment."),
                TimerEvent::BreakEnded => ("Break over", "Ready for the next focus session."),
            };
            crate::platform::notify::toast(title, body);
        }
        self.pending.lock().unwrap().push(event);
    }

    /// Start or pause. Returns the event to announce when a session started.
    pub fn toggle(&self) -> Option<TimerEvent> {
        let prefs = self.prefs_snapshot();
        let mut timer = self.timer.lock().unwrap();
        if timer.running {
            timer.pause();
            None
        } else {
            if timer.remaining <= 0.0 {
                // A finished session hands over to the next one.
                timer.next_and_start(&prefs);
            } else {
                timer.start();
            }
            if !timer.running {
                return None;
            }
            let event = if timer.session == Session::Work {
                TimerEvent::WorkStarted
            } else {
                TimerEvent::BreakStarted
            };
            drop(timer);
            self.announce(event);
            Some(event)
        }
    }

    pub fn reset(&self) {
        self.timer.lock().unwrap().reset();
    }

    /// Move the state machine forward if the running session has ended.
    /// Returns true when events were produced.
    pub fn tick(&self) -> bool {
        let prefs = self.prefs_snapshot();
        let mut timer = self.timer.lock().unwrap();
        if !timer.expired() {
            return false;
        }
        let events = timer.complete(&prefs);
        drop(timer);
        for event in &events {
            self.announce(*event);
        }
        !events.is_empty()
    }

    /// Ask the background clock to run on its own thread.
    pub fn start_ticker(self: &Arc<Self>, ctx: egui::Context) {
        let clock = Arc::clone(self);
        let _ = std::thread::Builder::new()
            .name("clock".into())
            .spawn(move || {
                while !clock.stopping.load(Ordering::Relaxed) {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    if clock.tick() {
                        ctx.request_repaint();
                    }
                }
            });
    }

    pub fn stop(&self) {
        self.stopping.store(true, Ordering::Relaxed);
    }
}

pub fn unix_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

#[cfg(test)]
impl Pomodoro {
    /// Reach the end of the current session during a test.
    fn force_expire(&mut self) {
        self.start();
        self.deadline = Some(Instant::now() - std::time::Duration::from_millis(5));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prefs() -> TimerPrefs {
        TimerPrefs::default()
    }

    #[test]
    fn work_completion_starts_short_break() {
        let mut p = prefs();
        p.auto_start_break = true;
        let mut timer = Pomodoro::new(&p);
        timer.force_expire();
        assert!(timer.expired());
        let events = timer.complete(&p);
        assert_eq!(
            events,
            vec![TimerEvent::WorkEnded, TimerEvent::BreakStarted]
        );
        assert_eq!(timer.session, Session::ShortBreak);
        assert_eq!(timer.completed, 1);
        assert!(timer.running, "auto-start break must start the break");
        assert!((timer.total - 300.0).abs() < 1e-6);
    }

    #[test]
    fn auto_start_break_off_waits_at_zero() {
        let mut p = prefs();
        p.auto_start_break = false;
        let mut timer = Pomodoro::new(&p);
        timer.force_expire();
        let events = timer.complete(&p);
        assert_eq!(events, vec![TimerEvent::WorkEnded]);
        // The finished session stays on screen at 00:00 until the user acts.
        assert_eq!(timer.session, Session::Work);
        assert!(timer.finished);
        assert!(!timer.running);
        assert_eq!(timer.remaining, 0.0);
        assert!((timer.progress() - 1.0).abs() < 1e-6);
        assert_eq!(timer.completed, 1, "a finished session still counts");
        // Starting again moves on to the break.
        timer.next_and_start(&p);
        assert_eq!(timer.session, Session::ShortBreak);
        assert!(timer.running);
        assert!(!timer.finished);
        assert!((timer.remaining_now() - 300.0).abs() < 1.0);
    }

    #[test]
    fn fourth_work_session_gives_a_long_break() {
        let mut p = prefs();
        p.auto_start_break = true;
        p.auto_start_work = true;
        p.sessions_before_long_break = 4;
        let mut timer = Pomodoro::new(&p);
        for round in 1..=4 {
            timer.force_expire();
            timer.complete(&p);
            assert!(timer.session.is_break());
            if round < 4 {
                assert_eq!(timer.session, Session::ShortBreak, "round {round}");
            } else {
                assert_eq!(timer.session, Session::LongBreak, "round {round}");
            }
            assert!(timer.running, "auto-start work must start the next block");
            // move through the break
            if timer.session.is_break() {
                timer.force_expire();
                let events = timer.complete(&p);
                assert_eq!(
                    events,
                    vec![TimerEvent::BreakEnded, TimerEvent::WorkStarted]
                );
                assert_eq!(timer.session, Session::Work);
                assert!(timer.running);
            }
        }
        assert_eq!(timer.completed, 4);
    }

    #[test]
    fn long_break_toggle_falls_back_to_short() {
        let mut p = prefs();
        p.long_break_enabled = false;
        p.sessions_before_long_break = 1;
        let mut timer = Pomodoro::new(&p);
        timer.force_expire();
        timer.complete(&p);
        assert_eq!(timer.session, Session::ShortBreak);
    }

    #[test]
    fn auto_start_options_are_independent() {
        let mut p = prefs();
        p.auto_start_break = false;
        p.auto_start_work = true;
        let mut timer = Pomodoro::new(&p);
        timer.force_expire();
        timer.complete(&p);
        assert!(!timer.running, "break waits");
        timer.next_and_start(&p);
        assert_eq!(timer.session, Session::ShortBreak);
        timer.force_expire();
        let events = timer.complete(&p);
        assert_eq!(
            events,
            vec![TimerEvent::BreakEnded, TimerEvent::WorkStarted]
        );
        assert!(timer.running, "work starts by itself");
        assert_eq!(timer.session, Session::Work);
    }

    #[test]
    fn skip_does_not_count_a_completed_session() {
        let mut p = prefs();
        p.auto_start_break = false;
        let mut timer = Pomodoro::new(&p);
        let events = timer.skip(&p);
        assert!(events.is_empty());
        assert_eq!(timer.session, Session::ShortBreak);
        assert_eq!(timer.completed, 0);
        assert!(!timer.running);
    }

    #[test]
    fn pause_keeps_time_and_resume_continues() {
        let p = prefs();
        let mut timer = Pomodoro::new(&p);
        timer.start();
        std::thread::sleep(std::time::Duration::from_millis(60));
        timer.pause();
        let left = timer.remaining;
        assert!(left < timer.total && left > timer.total - 1.0);
        assert!(!timer.running);
        timer.start();
        assert!(timer.running);
        assert!((timer.remaining_now() - left).abs() < 0.2);
    }

    #[test]
    fn reset_restores_the_full_session() {
        let p = prefs();
        let mut timer = Pomodoro::new(&p);
        timer.start();
        std::thread::sleep(std::time::Duration::from_millis(40));
        timer.reset();
        assert!(!timer.running);
        assert!(timer.is_fresh());
        assert!((timer.remaining - timer.total).abs() < 1e-6);
    }

    #[test]
    fn wall_clock_deadline_survives_sleep() {
        let p = prefs();
        let mut timer = Pomodoro::new(&p);
        timer.start();
        assert!(timer.remaining_now() > 1400.0);
        // Simulate a machine that slept past the end of the session.
        timer.wall_deadline = Some(unix_now() - 1.0);
        assert_eq!(timer.remaining_now(), 0.0);
        assert!(timer.expired());
    }

    #[test]
    fn running_state_survives_a_restart() {
        let p = prefs();
        let mut timer = Pomodoro::new(&p);
        timer.completed = 2;
        timer.start();
        std::thread::sleep(std::time::Duration::from_millis(30));
        let saved = timer.persist();
        let restored = Pomodoro::restore(saved, &p);
        assert!(restored.running);
        assert_eq!(restored.session, Session::Work);
        assert_eq!(restored.completed, 2);
        assert!((restored.remaining_now() - timer.remaining_now()).abs() < 0.2);
    }

    #[test]
    fn expired_deadline_is_clamped_to_zero() {
        let p = prefs();
        let timer = Pomodoro::new(&p);
        let mut saved = timer.persist();
        saved.running = true;
        saved.deadline_unix = Some(unix_now() - 120.0);
        let restored = Pomodoro::restore(saved, &p);
        assert!(!restored.running);
        assert_eq!(restored.remaining, 0.0);
    }

    #[test]
    fn edited_durations_apply_to_a_fresh_session() {
        let mut p = prefs();
        let mut timer = Pomodoro::new(&p);
        p.work_minutes = 50;
        let _ = &mut timer;
        timer.sync_durations(&p);
        assert!((timer.remaining - 3000.0).abs() < 1e-6);
        // A paused session keeps its own length.
        timer.start();
        std::thread::sleep(std::time::Duration::from_millis(30));
        timer.pause();
        p.work_minutes = 30;
        timer.sync_durations(&p);
        assert!((timer.total - 3000.0).abs() < 1e-6);
    }

    #[test]
    fn placement_anchors_bottom_right_and_keeps_the_corner() {
        use crate::config::WindowGeometry;
        use crate::platform::win::{resolve_placement, Monitor};

        let monitor = Monitor {
            name: "\\\\.\\DISPLAY1".into(),
            rect: [0, 0, 1920, 1080],
            work: [0, 32, 1920, 1080],
            dpi: 96,
            primary: true,
        };
        let list = [monitor];
        let size = (340, 232);

        // First launch: bottom-right, 24 px margin, below a top taskbar.
        let first = resolve_placement(None, &list, None, 24.0, size, None).unwrap();
        assert_eq!((first.x, first.y), (1920 - 340 - 24, 1080 - 232 - 24));

        // The capsule uses the same anchor with its own size.
        let capsule = resolve_placement(None, &list, None, 24.0, (272, 76), None).unwrap();
        assert_eq!((capsule.x, capsule.y), (1920 - 272 - 24, 1080 - 76 - 24));

        // A position the user dragged is reused untouched.
        let saved = WindowGeometry {
            monitor: "\\\\.\\DISPLAY1".into(),
            x: 700,
            y: 500,
            work_area: [0, 32, 1920, 1080],
            dpi: 96,
            manual: true,
        };
        let reused = resolve_placement(Some(&saved), &list, None, 24.0, size, None).unwrap();
        assert_eq!((reused.x, reused.y), (700, 500));

        // Shrinking keeps the user's bottom-right corner in place.
        let shrunk =
            resolve_placement(Some(&saved), &list, None, 24.0, (272, 76), Some(size)).unwrap();
        assert_eq!((shrunk.x, shrunk.y), (700 + 68, 500 + 156));

        // An automatic position always recomputes, even when it was saved.
        let auto = WindowGeometry {
            manual: false,
            ..saved.clone()
        };
        let again = resolve_placement(Some(&auto), &list, None, 24.0, size, None).unwrap();
        assert_eq!((again.x, again.y), (1920 - 340 - 24, 1080 - 232 - 24));

        // Taskbar moved to the bottom: the window re-anchors above it.
        let moved_taskbar = [Monitor {
            work: [0, 0, 1920, 1040],
            ..list[0].clone()
        }];
        let reanchored =
            resolve_placement(Some(&auto), &moved_taskbar, None, 24.0, size, None).unwrap();
        assert_eq!(reanchored.y, 1040 - 232 - 24);
        assert_eq!(reanchored.x, 1920 - 340 - 24);

        // Taskbar on the left: the usable area starts at x = 64.
        let left_taskbar = [Monitor {
            work: [64, 0, 1920, 1080],
            ..list[0].clone()
        }];
        let left = resolve_placement(None, &left_taskbar, None, 24.0, size, None).unwrap();
        assert_eq!((left.x, left.y), (1920 - 340 - 24, 1080 - 232 - 24));

        // A removed monitor falls back to the primary one.
        let missing = WindowGeometry {
            monitor: "\\\\.\\DISPLAY9".into(),
            ..saved
        };
        let fallback =
            resolve_placement(Some(&missing), &moved_taskbar, None, 24.0, size, None).unwrap();
        assert_eq!(fallback.monitor, "\\\\.\\DISPLAY1");
        assert_eq!(fallback.y, 1040 - 232 - 24);
        assert!(!fallback.manual);

        // Out-of-bounds positions are clamped into the work area.
        let offscreen = WindowGeometry {
            monitor: "\\\\.\\DISPLAY1".into(),
            x: 9000,
            y: -4000,
            work_area: [0, 0, 1920, 1040],
            dpi: 96,
            manual: true,
        };
        let clamped =
            resolve_placement(Some(&offscreen), &moved_taskbar, None, 24.0, size, None).unwrap();
        assert_eq!(clamped.x, 1920 - 340);
        assert_eq!(clamped.y, 0);
    }
}

//! The settings window: a quiet, grouped preferences surface.
//!
//! Layout is a fixed sidebar plus a scrolling content column. Related rows share
//! one soft surface and are separated by space only, with no divider lines.

use std::time::Instant;

use egui::{pos2, vec2, Color32, Rect, RichText, Sense, Shape, Stroke, Ui};

use super::theme::{font_medium, font_regular, font_semibold, paint_shadow, Palette};
use super::widgets::{icon_button, paint_icon, segmented, slider, stepper, toggle, Icon};
use crate::audio::dsp::NoteKind;
use crate::audio::engine::TRACK_NAMES;
use crate::config::{AppData, ThemeMode, TRACK_COUNT};
use crate::platform::win::Monitor;

pub const SETTINGS_W: f32 = 780.0;
pub const SETTINGS_H: f32 = 580.0;
/// The card fills the window, so the window region and the card share one shape.
pub const INSET: f32 = 0.0;
/// Corner radius of the settings card.
pub const CARD_RADIUS: f32 = 16.0;
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The user-facing version: 1.0, not 1.0.0.
fn version_label() -> String {
    let mut parts = APP_VERSION.split('.');
    match (parts.next(), parts.next()) {
        (Some(major), Some(minor)) => format!("{major}.{minor}"),
        _ => APP_VERSION.to_string(),
    }
}

/// Public repository. The About row opens this address.
const GITHUB_URL: &str = "https://github.com/Ayush17pro/Ambient-Pomodoro";

const SIDEBAR: f32 = 204.0;
/// Ambience layer rows: one icon column, one gap, then the track name.
const AMBIENCE_ICON_COL: f32 = 20.0;
const AMBIENCE_ICON_SIZE: f32 = 18.0;
const AMBIENCE_ICON_GAP: f32 = 11.0;
const GROUP_RADIUS: u8 = 12;

const SECTIONS: [(&str, Icon); 6] = [
    ("Timer", Icon::Clock),
    ("Sounds", Icon::Bell),
    ("Ambience", Icon::Speaker),
    ("Appearance", Icon::Sun),
    ("Display", Icon::Monitor),
    ("About", Icon::Info),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Close,
    PreviewNote(NoteKind),
    PreviewTrack(usize),
    ToggleAmbience,
    ResetPosition,
}

/// Local state for the hidden signature on the About page. It never leaves the
/// process and is not saved to disk.
#[derive(Default)]
pub struct Egg {
    clicks: u8,
    last_click: Option<Instant>,
    reveal: Option<Instant>,
}

impl Egg {
    /// Register a click on the version label. Seven quick clicks reveal the mark.
    fn click(&mut self, now: Instant) {
        let quick = self
            .last_click
            .map(|t| now.saturating_duration_since(t).as_secs_f32() < 1.4)
            .unwrap_or(false);
        self.last_click = Some(now);
        self.clicks = if quick { (self.clicks + 1) % 8 } else { 1 };
        if self.clicks == 7 {
            self.clicks = 0;
            self.reveal = Some(now);
        }
    }

    fn revealed(&self) -> bool {
        self.reveal.is_some()
    }

    fn progress(&self, now: Instant) -> f32 {
        match self.reveal {
            Some(at) => (now.saturating_duration_since(at).as_secs_f32() / 0.9).clamp(0.0, 1.0),
            None => 0.0,
        }
    }
}

pub struct Model<'a> {
    pub data: &'a mut AppData,
    pub palette: &'a Palette,
    pub monitors: &'a [Monitor],
    pub audio_status: &'a str,
    pub config_path: &'a str,
    pub section: &'a mut usize,
    pub egg: &'a mut Egg,
    pub changed: bool,
}

pub fn show(ctx: &egui::Context, m: &mut Model) -> Vec<Action> {
    let mut actions = Vec::new();
    let p = m.palette;

    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(Color32::TRANSPARENT))
        .show(ctx, |ui| {
            let full = ui.max_rect();
            let card = full.shrink(INSET);
            paint_shadow(ui.painter(), card, 16.0, 210);
            ui.painter().rect_filled(card, 16.0, p.bg);
            ui.painter()
                .rect_stroke(card, 16.0, Stroke::new(1.0_f32, p.stroke));

            // Sidebar.
            let sidebar = Rect::from_min_max(card.min, pos2(card.left() + SIDEBAR, card.bottom()));
            ui.painter().rect_filled(
                sidebar,
                egui::Rounding {
                    nw: 16.0,
                    sw: 16.0,
                    ne: 0.0,
                    se: 0.0,
                },
                p.sidebar(),
            );
            ui.painter().line_segment(
                [
                    pos2(sidebar.right(), card.top() + 1.0),
                    pos2(sidebar.right(), card.bottom() - 1.0),
                ],
                Stroke::new(1.0_f32, p.stroke),
            );

            ui.painter().text(
                pos2(sidebar.left() + 22.0, card.top() + 30.0),
                egui::Align2::LEFT_CENTER,
                "Ambient Pomodoro",
                font_semibold(13.5),
                p.text,
            );

            for (i, (label, icon)) in SECTIONS.iter().enumerate() {
                let row = Rect::from_min_size(
                    pos2(sidebar.left() + 12.0, card.top() + 58.0 + i as f32 * 36.0),
                    vec2(SIDEBAR - 24.0, 32.0),
                );
                let resp = ui.interact(row, ui.id().with(("nav", i)), Sense::click());
                let active = *m.section == i;
                if active {
                    ui.painter().rect_filled(
                        row,
                        8.0,
                        if p.dark { p.surface_hi } else { Color32::WHITE },
                    );
                } else if resp.hovered() {
                    ui.painter()
                        .rect_filled(row, 8.0, p.surface_hi.gamma_multiply(0.55));
                }
                let tint = if active { p.text } else { p.text_dim };
                paint_icon(
                    ui.painter(),
                    *icon,
                    Rect::from_min_size(
                        pos2(row.left() + 11.0, row.center().y - 8.0),
                        vec2(16.0, 16.0),
                    ),
                    if active { p.text_dim } else { p.text_faint },
                );
                ui.painter().text(
                    pos2(row.left() + 36.0, row.center().y),
                    egui::Align2::LEFT_CENTER,
                    *label,
                    if active {
                        font_medium(12.5)
                    } else {
                        font_regular(12.5)
                    },
                    tint,
                );
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    *m.section = i;
                }
            }

            ui.painter().text(
                pos2(sidebar.left() + 22.0, card.bottom() - 34.0),
                egui::Align2::LEFT_CENTER,
                format!("Version {}", version_label()),
                font_regular(10.0),
                p.text_faint,
            );
            ui.painter().text(
                pos2(sidebar.left() + 22.0, card.bottom() - 20.0),
                egui::Align2::LEFT_CENTER,
                "Local only · no network",
                font_regular(9.5),
                p.text_faint.gamma_multiply(0.8),
            );

            // Close.
            let close_rect = Rect::from_min_size(
                pos2(card.right() - 44.0, card.top() + 14.0),
                vec2(28.0, 28.0),
            );
            let close = ui
                .interact(close_rect, ui.id().with("close"), Sense::click())
                .on_hover_text("Close");
            if close.hovered() {
                ui.painter().rect_filled(close_rect, 8.0, p.surface_hi);
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            paint_icon(
                ui.painter(),
                Icon::Close,
                close_rect.shrink(8.0),
                p.text_faint,
            );
            if close.clicked() {
                actions.push(Action::Close);
            }

            // Content column.
            let content = Rect::from_min_max(
                pos2(sidebar.right() + 32.0, card.top() + 28.0),
                pos2(card.right() - 24.0, card.bottom() - 18.0),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(content.width() - 12.0);
                        let idx = *m.section;
                        ui.label(
                            RichText::new(SECTIONS[idx].0)
                                .font(font_semibold(21.0))
                                .color(p.text),
                        );
                        ui.add_space(20.0);
                        match idx {
                            0 => timer_section(ui, m),
                            1 => sounds_section(ui, m, &mut actions),
                            2 => ambience_section(ui, m, &mut actions),
                            3 => appearance_section(ui, m),
                            4 => display_section(ui, m, &mut actions),
                            _ => about_section(ui, m),
                        }
                        ui.add_space(20.0);
                    });
            });
        });

    if m.egg.revealed() {
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }

    actions
}

// ---------------------------------------------------------------------------
// Building blocks
// ---------------------------------------------------------------------------

/// A titled group of rows on one soft surface, with no outline and no dividers.
fn group(ui: &mut Ui, p: &Palette, title: Option<&str>, add: impl FnOnce(&mut Ui)) {
    if let Some(title) = title {
        ui.label(
            RichText::new(title)
                .font(font_semibold(10.5))
                .color(p.text_faint),
        );
        ui.add_space(8.0);
    }
    egui::Frame::none()
        .fill(p.surface)
        .rounding(GROUP_RADIUS as f32)
        .inner_margin(egui::Margin::symmetric(18.0, 6.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    ui.add_space(26.0);
}

/// One preference: title left, control right. Rows are separated by space only.
fn row(ui: &mut Ui, p: &Palette, title: &str, add: impl FnOnce(&mut Ui)) {
    let text_w = (ui.available_width() - 236.0).max(190.0);
    ui.add_space(7.0);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            vec2(text_w, 34.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(RichText::new(title).font(font_medium(12.5)).color(p.text));
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            add(ui)
        });
    });
    ui.add_space(7.0);
}

/// Small secondary value next to a slider.
fn value(ui: &mut Ui, text: String, p: &Palette) {
    ui.add_space(6.0);
    ui.label(
        RichText::new(text)
            .font(font_regular(11.0))
            .color(p.text_dim),
    );
}

// ---------------------------------------------------------------------------
// Sections
// ---------------------------------------------------------------------------

fn timer_section(ui: &mut Ui, m: &mut Model) {
    let p = m.palette;
    group(ui, p, Some("SESSION LENGTHS"), |ui| {
        row(ui, p, "Work session", |ui| {
            if stepper(ui, &mut m.data.timer.work_minutes, 1, 180, "min", p).changed() {
                m.changed = true;
            }
        });
        row(ui, p, "Short break", |ui| {
            if stepper(ui, &mut m.data.timer.short_break_minutes, 1, 60, "min", p).changed() {
                m.changed = true;
            }
        });
        row(ui, p, "Long break", |ui| {
            if stepper(ui, &mut m.data.timer.long_break_minutes, 1, 120, "min", p).changed() {
                m.changed = true;
            }
        });
    });

    group(ui, p, Some("CYCLE"), |ui| {
        row(ui, p, "Long break", |ui| {
            if toggle(ui, &mut m.data.timer.long_break_enabled, p, p.control).changed() {
                m.changed = true;
            }
        });
        let enabled = m.data.timer.long_break_enabled;
        ui.scope(|ui| {
            if !enabled {
                ui.set_opacity(0.38);
            }
            ui.add_enabled_ui(enabled, |ui| {
                row(ui, p, "Sessions before long break", |ui| {
                    if stepper(
                        ui,
                        &mut m.data.timer.sessions_before_long_break,
                        1,
                        12,
                        "×",
                        p,
                    )
                    .changed()
                    {
                        m.changed = true;
                    }
                });
            });
        });
    });

    group(ui, p, Some("AUTOMATIC TRANSITIONS"), |ui| {
        row(ui, p, "Auto-start break", |ui| {
            if toggle(ui, &mut m.data.timer.auto_start_break, p, p.control).changed() {
                m.changed = true;
            }
        });
        row(ui, p, "Auto-start work", |ui| {
            if toggle(ui, &mut m.data.timer.auto_start_work, p, p.control).changed() {
                m.changed = true;
            }
        });
    });
}

fn sounds_section(ui: &mut Ui, m: &mut Model, actions: &mut Vec<Action>) {
    let p = m.palette;
    group(ui, p, Some("NOTIFICATIONS"), |ui| {
        row(ui, p, "Notification sounds", |ui| {
            if toggle(ui, &mut m.data.notification.master_enabled, p, p.control).changed() {
                m.changed = true;
            }
        });
        row(ui, p, "Volume", |ui| {
            if slider(ui, &mut m.data.notification.volume, 150.0, p, p.control).changed() {
                m.changed = true;
            }
            value(
                ui,
                format!("{}%", (m.data.notification.volume * 100.0).round()),
                p,
            );
        });
        row(ui, p, "Windows notifications", |ui| {
            if toggle(ui, &mut m.data.notification.desktop_toasts, p, p.control).changed() {
                m.changed = true;
            }
        });
    });

    let events: [(NoteKind, &str); 4] = [
        (NoteKind::WorkStart, "Work starts"),
        (NoteKind::WorkEnd, "Work ends"),
        (NoteKind::BreakStart, "Break starts"),
        (NoteKind::BreakEnd, "Break ends"),
    ];
    group(ui, p, Some("EVENT SOUNDS"), |ui| {
        for (kind, title) in events.iter() {
            let flag = match kind {
                NoteKind::WorkStart => &mut m.data.notification.work_start,
                NoteKind::WorkEnd => &mut m.data.notification.work_end,
                NoteKind::BreakStart => &mut m.data.notification.break_start,
                NoteKind::BreakEnd => &mut m.data.notification.break_end,
            };
            row(ui, p, title, |ui| {
                if toggle(ui, flag, p, p.control).changed() {
                    m.changed = true;
                }
                ui.add_space(4.0);
                if icon_button(ui, Icon::Play, 28.0, p, p.text_faint)
                    .on_hover_text("Preview this sound")
                    .clicked()
                {
                    actions.push(Action::PreviewNote(*kind));
                }
            });
        }
    });
}

fn ambience_section(ui: &mut Ui, m: &mut Model, actions: &mut Vec<Action>) {
    let p = m.palette;
    let playing = m.data.audio.playing;

    group(ui, p, Some("MIX"), |ui| {
        ui.add_space(7.0);
        ui.horizontal(|ui| {
            if icon_button(
                ui,
                if playing { Icon::Pause } else { Icon::Play },
                34.0,
                p,
                p.text,
            )
            .on_hover_text(if playing {
                "Pause ambience"
            } else {
                "Play ambience"
            })
            .clicked()
            {
                actions.push(Action::ToggleAmbience);
            }
            ui.add_space(6.0);
            ui.label(
                RichText::new(if playing { "Playing" } else { "Paused" })
                    .font(font_medium(12.5))
                    .color(p.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                value(
                    ui,
                    format!("{}%", (m.data.audio.master_volume * 100.0).round()),
                    p,
                );
                if slider(ui, &mut m.data.audio.master_volume, 150.0, p, p.control).changed() {
                    m.changed = true;
                }
                ui.label(
                    RichText::new("Master")
                        .font(font_regular(11.5))
                        .color(p.text_dim),
                );
            });
        });
        ui.add_space(7.0);
    });

    group(ui, p, Some("LAYERS"), |ui| {
        for i in 0..TRACK_COUNT {
            let track = &mut m.data.audio.tracks[i];
            let text_w = (ui.available_width() - 244.0).max(180.0);
            ui.add_space(7.0);
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    vec2(text_w, 36.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        // A fixed icon column keeps the icon and the title centered
                        // on the same line, and all three titles on one x position.
                        let (cell, _) =
                            ui.allocate_exact_size(vec2(AMBIENCE_ICON_COL, 20.0), Sense::hover());
                        paint_icon(
                            ui.painter(),
                            match i {
                                0 => Icon::CloudDrizzle,
                                1 => Icon::Leaf,
                                _ => Icon::AudioWaveform,
                            },
                            Rect::from_center_size(
                                cell.center(),
                                vec2(AMBIENCE_ICON_SIZE, AMBIENCE_ICON_SIZE),
                            ),
                            if track.enabled {
                                p.text_dim
                            } else {
                                p.text_faint.gamma_multiply(0.7)
                            },
                        );
                        ui.add_space(AMBIENCE_ICON_GAP);
                        ui.label(
                            RichText::new(TRACK_NAMES[i])
                                .font(font_medium(12.5))
                                .color(p.text),
                        );
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if toggle(ui, &mut track.enabled, p, p.control).changed() {
                        m.changed = true;
                    }
                    ui.add_space(6.0);
                    // Monospace digits keep every layer's slider on one line.
                    ui.label(
                        RichText::new(format!("{:>3}%", (track.volume * 100.0).round()))
                            .font(egui::FontId::monospace(10.5))
                            .color(p.text_dim),
                    );
                    if slider(ui, &mut track.volume, 96.0, p, p.control).changed() {
                        m.changed = true;
                    }
                    if icon_button(ui, Icon::Play, 26.0, p, p.text_faint)
                        .on_hover_text("Preview this layer for 8 seconds")
                        .clicked()
                    {
                        actions.push(Action::PreviewTrack(i));
                    }
                });
            });
            ui.add_space(7.0);
        }
    });

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Audio output")
                .font(font_semibold(10.0))
                .color(p.text_faint),
        );
        ui.add_space(6.0);
        ui.label(
            RichText::new(m.audio_status)
                .font(font_regular(10.8))
                .color(p.text_dim),
        );
    });
}

fn appearance_section(ui: &mut Ui, m: &mut Model) {
    let p = m.palette;
    let mut selected = match m.data.theme {
        ThemeMode::System => 0,
        ThemeMode::Dark => 1,
        ThemeMode::Light => 2,
    };
    group(ui, p, Some("THEME"), |ui| {
        row(ui, p, "Theme", |ui| {
            if segmented(ui, &["System", "Dark", "Light"], &mut selected, 224.0, p).changed() {
                m.data.theme = match selected {
                    1 => ThemeMode::Dark,
                    2 => ThemeMode::Light,
                    _ => ThemeMode::System,
                };
                m.changed = true;
            }
        });
    });
}

fn display_section(ui: &mut Ui, m: &mut Model, actions: &mut Vec<Action>) {
    let p = m.palette;
    group(ui, p, Some("WINDOW"), |ui| {
        row(ui, p, "Always on top", |ui| {
            if toggle(ui, &mut m.data.display.always_on_top, p, p.control).changed() {
                m.changed = true;
            }
        });
        row(ui, p, "Close to system tray", |ui| {
            if toggle(ui, &mut m.data.display.close_to_tray, p, p.control).changed() {
                m.changed = true;
            }
        });
    });

    group(ui, p, Some("MONITOR"), |ui| {
        let mut options: Vec<(Option<String>, String)> =
            vec![(None, "Automatic · primary monitor".to_string())];
        for (index, monitor) in m.monitors.iter().enumerate() {
            let scale = if monitor.dpi != 96 {
                format!(" · {}%", (monitor.scale() * 100.0).round() as i32)
            } else {
                String::new()
            };
            let primary = if monitor.primary { " · Primary" } else { "" };
            options.push((
                Some(monitor.name.clone()),
                format!(
                    "Monitor {} · {}×{}{}{}",
                    index + 1,
                    monitor.width(),
                    monitor.height(),
                    scale,
                    primary
                ),
            ));
        }
        for (val, label) in options.iter() {
            let selected = m.data.display.monitor == *val;
            let (rect, resp) =
                ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
            if resp.hovered() {
                ui.painter()
                    .rect_filled(rect, 7.0, p.surface_hi.gamma_multiply(0.7));
            }
            let center = pos2(rect.left() + 6.0, rect.center().y);
            ui.painter()
                .circle_stroke(center, 6.0, Stroke::new(1.0_f32, p.stroke_strong));
            if selected {
                ui.painter().circle_filled(center, 3.0, p.text);
            }
            ui.painter().text(
                pos2(rect.left() + 22.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                font_regular(12.0),
                if selected { p.text } else { p.text_dim },
            );
            if resp.clicked() && !selected {
                m.data.display.monitor = val.clone();
                m.changed = true;
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        }
        ui.add_space(4.0);
    });

    group(ui, p, Some("POSITION"), |ui| {
        row(ui, p, "Edge spacing", |ui| {
            if slider(ui, &mut m.data.display.edge_margin, 150.0, p, p.control).changed() {
                m.changed = true;
            }
            value(ui, format!("{} px", m.data.display.edge_margin.round()), p);
        });
        ui.add_space(7.0);
        ui.horizontal(|ui| {
            let resp = ui
                .add(
                    egui::Button::new(
                        RichText::new("Restore default position")
                            .font(font_medium(11.5))
                            .color(p.text),
                    )
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::new(1.0_f32, p.stroke_strong))
                    .rounding(8.0)
                    .min_size(vec2(0.0, 28.0)),
                )
                .on_hover_text("Return to the bottom-right of the work area");
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                actions.push(Action::ResetPosition);
            }
        });
        ui.add_space(7.0);
    });
}

fn about_section(ui: &mut Ui, m: &mut Model) {
    let p = m.palette;
    let now = Instant::now();

    ui.label(
        RichText::new("Ambient Pomodoro")
            .font(font_semibold(17.0))
            .color(p.text),
    );
    ui.add_space(4.0);
    ui.label(
        RichText::new("Local only · no accounts · no network calls")
            .font(font_regular(10.8))
            .color(p.text_faint),
    );
    ui.add_space(18.0);

    group(ui, p, Some("DETAILS"), |ui| {
        row(ui, p, "Version", |ui| {
            let label = ui.add(
                egui::Label::new(
                    RichText::new(version_label())
                        .font(font_regular(11.5))
                        .color(p.text_dim),
                )
                .sense(Sense::click()),
            );
            if label.clicked() {
                m.egg.click(now);
            }
        });
        row(ui, p, "Licence", |ui| {
            ui.label(
                RichText::new("MIT")
                    .font(font_regular(11.5))
                    .color(p.text_dim),
            );
        });
        if let Some(url) = repository() {
            row(ui, p, "Source code", |ui| {
                let resp = ui
                    .horizontal(|ui| {
                        let (icon, _) = ui.allocate_exact_size(vec2(15.0, 15.0), Sense::hover());
                        paint_icon(ui.painter(), Icon::Git, icon, p.text_faint);
                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new("View source on GitHub")
                                    .font(font_regular(11.5))
                                    .color(p.text),
                            )
                            .sense(Sense::click()),
                        )
                    })
                    .inner;
                if resp.clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                }
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            });
        } else {
            row(ui, p, "Configuration file", |ui| {
                ui.label(
                    RichText::new(short_path(m.config_path))
                        .font(egui::FontId::monospace(10.0))
                        .color(p.text_faint),
                );
            });
        }
    });

    // The hidden signature: drawn only after seven clicks on the version label.
    if m.egg.revealed() {
        let t = m.egg.progress(now);
        let ease = 1.0 - (1.0 - t).powi(3);
        let alpha = (ease * 235.0) as u8;
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(16.0, 24.0), Sense::hover());
            paint_feather(
                ui.painter(),
                rect.shrink2(vec2(1.0, 1.0)),
                p.text_dim.gamma_multiply(alpha as f32 / 255.0),
                ease,
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("Keep the spark alive.")
                    .font(font_regular(10.5))
                    .color(p.text_faint.gamma_multiply(alpha as f32 / 255.0)),
            );
        });
        ui.add_space(14.0);
    }

    ui.label(
        RichText::new(
            "Rain on Leaves by Gravity Sound, CC BY 4.0. Other sounds generated here, MIT. Inter typeface, SIL Open Font License.",
        )
        .font(font_regular(10.8))
        .color(p.text_faint),
    );
}

fn repository() -> Option<&'static str> {
    if GITHUB_URL.contains("YOUR-USERNAME") {
        None
    } else {
        Some(GITHUB_URL)
    }
}

fn short_path(path: &str) -> String {
    const MAX: usize = 44;
    if path.chars().count() <= MAX {
        return path.to_string();
    }
    let tail: String = path
        .chars()
        .rev()
        .take(MAX - 3)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("…{tail}")
}

/// A small abstract phoenix feather: a curved spine with tapering barbs.
/// `t` grows it from 0 to 1 so the reveal animates.
fn paint_feather(painter: &egui::Painter, rect: Rect, color: Color32, t: f32) {
    let w = rect.width();
    let h = rect.height();
    let pt = |x: f32, y: f32| pos2(rect.left() + x * w, rect.top() + y * h);

    let base = pt(0.34, 0.99);
    let ctrl = pt(0.20, 0.42);
    let tip = pt(0.72, 0.03);
    let t = t.clamp(0.0, 1.0);

    let at = |s: f32| {
        let u = 1.0 - s;
        pos2(
            u * u * base.x + 2.0 * u * s * ctrl.x + s * s * tip.x,
            u * u * base.y + 2.0 * u * s * ctrl.y + s * s * tip.y,
        )
    };

    let steps = 22;
    let mut spine = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        spine.push(at((i as f32 / steps as f32) * t));
    }
    painter.add(Shape::line(spine, Stroke::new(1.2_f32, color)));

    let barbs = 7;
    for k in 0..barbs {
        let s = (k as f32 + 0.7) / barbs as f32 * 0.92;
        if s > t {
            break;
        }
        let p = at(s);
        let len = h * 0.19 * (1.0 - s * 0.55);
        let up = -0.75 + s * 0.45;
        painter.line_segment(
            [p, pos2(p.x + len * 0.72, p.y + len * up)],
            Stroke::new(1.0_f32, color),
        );
        painter.line_segment(
            [p, pos2(p.x - len * 0.55, p.y + len * (up - 0.15))],
            Stroke::new(1.0_f32, color.gamma_multiply(0.72)),
        );
    }

    // A tiny ember at the tip.
    if t > 0.6 {
        painter.circle_filled(tip, w * 0.09, color.gamma_multiply(0.85));
    }
}

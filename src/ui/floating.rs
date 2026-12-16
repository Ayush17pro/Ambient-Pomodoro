//! The floating timer: an expanded ready view and a compact running capsule.

use egui::{pos2, vec2, Color32, Rect, Sense, Stroke};
use std::f32::consts::{FRAC_PI_2, TAU};

use super::theme::{font_light, font_medium, stable_text, Palette};
use super::widgets::{paint_icon, Icon};
use crate::timer::Session;

/// Expanded / ready view.
pub const EXPANDED_W: f32 = 356.0;
pub const EXPANDED_H: f32 = 236.0;
/// Compact / running capsule.
pub const CAPSULE_W: f32 = 272.0;
pub const CAPSULE_H: f32 = 76.0;
/// Room around the card for the soft shadow.
pub const INSET: f32 = 8.0;
/// Corner radius of the expanded card.
pub const CARD_RADIUS: f32 = 18.0;

/// Backwards-compatible names for the ready view.
pub const WINDOW_W: f32 = EXPANDED_W;
pub const WINDOW_H: f32 = EXPANDED_H;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Expanded,
    Compact,
}

pub struct FloatingModel<'a> {
    pub palette: &'a Palette,
    pub mode: Mode,
    /// 1.0 normally, below 1.0 while the window morphs between modes.
    pub opacity: f32,
    pub session: Session,
    pub time: String,
    pub progress: f32,
    pub running: bool,
    pub toggle_tip: &'static str,
    pub ambience_playing: bool,
    pub status: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloatingAction {
    Toggle,
    Reset,
    Skip,
    OpenSettings,
    ToggleAmbience,
    /// Exit the application, not just the window.
    Quit,
    /// Right-click on the capsule.
    ContextMenu,
}

pub fn show(ctx: &egui::Context, m: &FloatingModel) -> Vec<FloatingAction> {
    let mut actions = Vec::new();
    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(Color32::TRANSPARENT))
        .show(ctx, |ui| {
            ui.set_opacity(1.0);
            match m.mode {
                Mode::Expanded => expanded(ui, m, &mut actions),
                Mode::Compact => capsule(ui, m, &mut actions),
            }
        });
    actions
}

// ---------------------------------------------------------------------------
// Expanded / ready view
// ---------------------------------------------------------------------------

/// One quiet header shortcut: a soft hover square and a monochrome glyph.
fn shortcut(
    ui: &mut egui::Ui,
    p: &Palette,
    rect: Rect,
    id: &str,
    icon: Icon,
    tint: Color32,
    tip: &str,
) -> bool {
    let resp = ui
        .interact(rect, ui.id().with(id), Sense::click())
        .on_hover_text(tip);
    if resp.hovered() {
        ui.painter().rect_filled(rect, 9.0, p.surface_hi);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_icon(
        ui.painter(),
        icon,
        rect.shrink(7.0),
        if resp.hovered() { p.text } else { tint },
    );
    resp.clicked()
}

fn expanded(ui: &mut egui::Ui, m: &FloatingModel, actions: &mut Vec<FloatingAction>) {
    let p = m.palette;
    let alpha = m.opacity.clamp(0.0, 1.0);

    let full = ui.max_rect();
    let card = Rect::from_min_size(
        full.min + vec2(INSET, INSET),
        vec2(EXPANDED_W - INSET * 2.0, EXPANDED_H - INSET * 2.0),
    );

    let drag = ui.interact(card, ui.id().with("card-drag"), Sense::drag());
    if drag.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }

    super::theme::paint_shadow(ui.painter(), card, CARD_RADIUS, (190.0 * alpha) as u8);
    let painter = ui.painter();
    painter.rect_filled(card, CARD_RADIUS, p.surface.gamma_multiply(alpha));
    painter.rect_stroke(
        card,
        CARD_RADIUS,
        Stroke::new(1.0_f32, p.stroke.gamma_multiply(alpha)),
    );

    // Header: a quiet session name, then sound, settings and close.
    let header_y = card.top() + 26.0;
    ui.painter().text(
        pos2(card.left() + 22.0, header_y),
        egui::Align2::LEFT_CENTER,
        m.session.label(),
        font_medium(11.0),
        p.text_dim.gamma_multiply(alpha),
    );

    let hit = 28.0;
    let gap = 2.0;
    let right = card.right() - 12.0;
    let close_rect = Rect::from_center_size(pos2(right - hit * 0.5, header_y), vec2(hit, hit));
    let gear_rect = Rect::from_center_size(
        pos2(close_rect.center().x - hit - gap, header_y),
        vec2(hit, hit),
    );
    let amb_rect = Rect::from_center_size(
        pos2(gear_rect.center().x - hit - gap, header_y),
        vec2(hit, hit),
    );

    let amb_tint = if m.ambience_playing {
        p.text
    } else {
        p.text_dim
    };
    if shortcut(
        ui,
        p,
        amb_rect,
        "ambience",
        if m.ambience_playing {
            Icon::Speaker
        } else {
            Icon::SpeakerMuted
        },
        amb_tint,
        if m.ambience_playing {
            "关闭环境音"
        } else {
            "开启环境音"
        },
    ) {
        actions.push(FloatingAction::ToggleAmbience);
    }
    if shortcut(ui, p, gear_rect, "gear", Icon::Gear, p.text_dim, "设置") {
        actions.push(FloatingAction::OpenSettings);
    }
    if shortcut(
        ui,
        p,
        close_rect,
        "quit",
        Icon::Close,
        p.text_dim,
        "退出 Ambient Pomodoro",
    ) {
        actions.push(FloatingAction::Quit);
    }

    // Countdown, the primary element.
    stable_text(
        ui.painter(),
        pos2(card.center().x, card.top() + 92.0),
        &m.time,
        font_light(56.0),
        p.text.gamma_multiply(alpha),
    );

    ui.painter().text(
        pos2(card.center().x, card.top() + 130.0),
        egui::Align2::CENTER_CENTER,
        m.status,
        font_medium(10.5),
        p.text_dim.gamma_multiply(alpha),
    );

    // A thin neutral progress line, quieter than the digits.
    let track = Rect::from_min_size(
        pos2(card.left() + 26.0, card.top() + 152.0),
        vec2(card.width() - 52.0, 3.0),
    );
    ui.painter()
        .rect_filled(track, 1.5, p.stroke_strong.gamma_multiply(alpha));
    let filled_w = (track.width() * m.progress.clamp(0.0, 1.0)).max(0.0);
    if filled_w > 0.5 {
        let fill = Rect::from_min_size(track.min, vec2(filled_w, track.height()));
        ui.painter().rect_filled(
            fill,
            1.5,
            p.text_dim
                .gamma_multiply(if m.running { 1.0 } else { 0.7 } * alpha),
        );
    }

    // Controls: one primary action, two quiet ones.
    let row_center_y = card.top() + 184.0;
    let play_size = 46.0;
    let side = 30.0;
    let gap = 22.0;
    let total = side + gap + play_size + gap + side;
    let left = card.center().x - total * 0.5;
    let reset_rect =
        Rect::from_center_size(pos2(left + side * 0.5, row_center_y), vec2(side, side));
    let play_rect = Rect::from_center_size(
        pos2(left + side + gap + play_size * 0.5, row_center_y),
        vec2(play_size, play_size),
    );
    let skip_rect = Rect::from_center_size(
        pos2(
            left + side + gap + play_size + gap + side * 0.5,
            row_center_y,
        ),
        vec2(side, side),
    );

    let play = ui
        .interact(play_rect, ui.id().with("play"), Sense::click())
        .on_hover_text(m.toggle_tip);
    {
        let hovered = play.hovered();
        let down = play.is_pointer_button_down_on();
        let fill = if down {
            p.text.gamma_multiply(0.82)
        } else if hovered {
            p.text.gamma_multiply(0.93)
        } else {
            p.text
        };
        ui.painter().circle_filled(
            play_rect.center(),
            play_size * 0.5,
            fill.gamma_multiply(alpha),
        );
        paint_icon(
            ui.painter(),
            if m.running { Icon::Pause } else { Icon::Play },
            play_rect.shrink(play_size * 0.30),
            p.bg.gamma_multiply(alpha),
        );
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    if play.clicked() {
        actions.push(FloatingAction::Toggle);
    }

    for (rect, icon, tip, action) in [
        (
            reset_rect,
            Icon::Reset,
            "重置当前计时",
            FloatingAction::Reset,
        ),
        (skip_rect, Icon::Skip, "跳到下一阶段", FloatingAction::Skip),
    ] {
        let resp = ui
            .interact(rect, ui.id().with(tip), Sense::click())
            .on_hover_text(tip);
        if resp.hovered() {
            ui.painter()
                .circle_filled(rect.center(), side * 0.5, p.surface_hi);
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        paint_icon(
            ui.painter(),
            icon,
            rect.shrink(7.0),
            if resp.hovered() { p.text } else { p.text_dim },
        );
        if resp.clicked() {
            actions.push(action);
        }
    }
}

// ---------------------------------------------------------------------------
// Compact / running capsule
// ---------------------------------------------------------------------------

fn capsule(ui: &mut egui::Ui, m: &FloatingModel, actions: &mut Vec<FloatingAction>) {
    let p = m.palette;
    // The capsule accent follows the active session: coral for focus, pastel
    // blue for short and long breaks. Pausing does not change it.
    let accent = p.accent(m.session);
    let alpha = m.opacity.clamp(0.0, 1.0);
    let full = ui.max_rect();
    let card = Rect::from_min_size(
        full.min + vec2(INSET, INSET),
        vec2(full.width() - INSET * 2.0, full.height() - INSET * 2.0),
    )
    .intersect(full);
    if card.width() < 40.0 || card.height() < 20.0 {
        return;
    }
    let radius = card.height() * 0.5;

    let surface = if p.dark {
        Color32::from_rgb(0x08, 0x09, 0x0A)
    } else {
        Color32::from_rgb(0xFF, 0xFF, 0xFD)
    };
    let border = if p.dark {
        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 26)
    } else {
        Color32::from_rgba_unmultiplied(0x28, 0x24, 0x1C, 30)
    };
    let button = if p.dark {
        Color32::from_rgb(0x17, 0x19, 0x1D)
    } else {
        Color32::from_rgb(0xF1, 0xEE, 0xE7)
    };
    let button_hi = if p.dark {
        Color32::from_rgb(0x21, 0x24, 0x29)
    } else {
        Color32::from_rgb(0xE7, 0xE3, 0xDA)
    };
    let ring_track = if p.dark {
        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 20)
    } else {
        Color32::from_rgba_unmultiplied(0x28, 0x24, 0x1C, 26)
    };
    let digits = if p.dark {
        Color32::from_rgb(0xFF, 0xFF, 0xFF)
    } else {
        Color32::from_rgb(0x17, 0x17, 0x1A)
    };

    // The whole capsule is one interaction: click to focus, drag to move,
    // right-click for the context menu.
    let resp = ui.interact(card, ui.id().with("capsule"), Sense::click_and_drag());
    if resp.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }

    super::theme::paint_shadow(ui.painter(), card, radius, (200.0 * alpha) as u8);
    let painter = ui.painter();
    painter.rect_filled(card, radius, surface.gamma_multiply(alpha));
    painter.rect_stroke(
        card,
        radius,
        Stroke::new(1.0_f32, border.gamma_multiply(alpha)),
    );

    // Element 1: pause / resume.
    let button_d = (card.height() - 18.0).clamp(28.0, 44.0);
    let button_center = pos2(card.left() + 10.0 + button_d * 0.5, card.center().y);
    let button_rect = Rect::from_center_size(button_center, vec2(button_d, button_d));
    let toggle = ui
        .interact(button_rect, ui.id().with("capsule-toggle"), Sense::click())
        .on_hover_text(m.toggle_tip);
    let hovered = toggle.hovered();
    let base = if hovered { button_hi } else { button };
    painter.circle_filled(
        button_center,
        button_d * 0.5,
        mix(base, accent, if hovered { 0.18 } else { 0.11 }).gamma_multiply(alpha),
    );
    paint_icon(
        painter,
        if m.running { Icon::Pause } else { Icon::Play },
        button_rect.shrink(button_d * 0.31),
        accent.gamma_multiply(alpha),
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if toggle.clicked() {
        actions.push(FloatingAction::Toggle);
    }

    // Element 3: progress ring, drawn before the digits so it stays secondary.
    let ring_d = button_d;
    let ring_center = pos2(card.right() - 10.0 - ring_d * 0.5, card.center().y);
    let ring_radius = ring_d * 0.5 - 2.0;
    paint_progress_ring(
        painter,
        ring_center,
        ring_radius,
        3.0,
        m.progress,
        ring_track.gamma_multiply(alpha),
        accent.gamma_multiply(alpha),
    );

    // Element 2: the countdown, centred in the space between the two controls.
    let left_edge = button_rect.right();
    let right_edge = ring_center.x - ring_radius - 1.0;
    let center = pos2((left_edge + right_edge) * 0.5, card.center().y);
    stable_text(painter, center, &m.time, font_medium(33.0), digits);

    if resp.secondary_clicked() {
        actions.push(FloatingAction::ContextMenu);
    }
}

/// Blend `tint` into `base` by `t` (0..1). Used for accent-tinted surfaces.
fn mix(base: Color32, tint: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color32::from_rgb(
        f(base.r(), tint.r()),
        f(base.g(), tint.g()),
        f(base.b(), tint.b()),
    )
}

/// Thin track plus a clockwise session-coloured arc with round caps.
fn paint_progress_ring(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    width: f32,
    progress: f32,
    track: Color32,
    arc: Color32,
) {
    painter.circle_stroke(center, radius, Stroke::new(width, track));
    let p = progress.clamp(0.0, 1.0);
    if p <= 0.002 {
        return;
    }
    if p >= 0.999 {
        painter.circle_stroke(center, radius, Stroke::new(width, arc));
        return;
    }
    let sweep = p * TAU;
    let segments = ((sweep / 0.10).ceil() as usize).max(3);
    let mut points = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let a = -FRAC_PI_2 + sweep * (i as f32 / segments as f32);
        points.push(center + vec2(a.cos(), a.sin()) * radius);
    }
    painter.add(egui::Shape::line(points.clone(), Stroke::new(width, arc)));
    painter.circle_filled(points[0], width * 0.5, arc);
    painter.circle_filled(*points.last().unwrap(), width * 0.5, arc);
}

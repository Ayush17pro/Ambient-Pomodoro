//! Small, hand-drawn controls: icons, sliders, toggles, steppers, segmented pickers.

use egui::{pos2, vec2, Color32, Response, Sense, Stroke, Ui};
use std::f32::consts::TAU;

use super::theme::{font_medium, font_regular, Palette};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    Reset,
    Skip,
    Gear,
    Speaker,
    SpeakerMuted,
    Close,
    Sun,
    CloudDrizzle,
    Leaf,
    AudioWaveform,
    Bell,
    Minus,
    Plus,
    Clock,
    Monitor,
    Info,
    Git,
}

pub fn paint_icon(painter: &egui::Painter, icon: Icon, rect: egui::Rect, color: Color32) {
    let w = rect.width();
    let stroke_w = (w * 0.085).clamp(1.1, 2.0);
    let stroke = Stroke::new(stroke_w, color);
    let p = |x: f32, y: f32| pos2(rect.min.x + x / 24.0 * w, rect.min.y + y / 24.0 * w);

    match icon {
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![p(8.5, 5.5), p(19.0, 12.0), p(8.5, 18.5)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Pause => {
            let r = w * 0.075;
            painter.rect_filled(
                egui::Rect::from_min_max(p(7.5, 5.5), p(10.6, 18.5)),
                r,
                color,
            );
            painter.rect_filled(
                egui::Rect::from_min_max(p(13.4, 5.5), p(16.5, 18.5)),
                r,
                color,
            );
        }
        Icon::Reset => {
            let c = p(12.0, 12.0);
            let r = w * 0.29;
            let start = (-40.0_f32).to_radians();
            let mut pts = Vec::new();
            for i in 0..=36 {
                let a = start + 300.0_f32.to_radians() * (i as f32 / 36.0);
                pts.push(pos2(c.x + r * a.cos(), c.y + r * a.sin()));
            }
            painter.add(egui::Shape::line(pts, stroke));
            // Arrow head at the start of the arc, pointing backwards along it.
            let a = start;
            let tip = pos2(c.x + r * a.cos(), c.y + r * a.sin());
            let tangent = egui::vec2(-a.sin(), a.cos());
            let inward = egui::vec2(-a.cos(), -a.sin());
            let size = w * 0.12;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    tip + tangent * size,
                    tip - tangent * size * 0.4 + inward * size,
                    tip - tangent * size * 0.4 - inward * size,
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Skip => {
            painter.add(egui::Shape::convex_polygon(
                vec![p(6.0, 6.0), p(15.5, 12.0), p(6.0, 18.0)],
                color,
                Stroke::NONE,
            ));
            painter.rect_filled(
                egui::Rect::from_min_max(p(16.6, 6.0), p(18.4, 18.0)),
                w * 0.03,
                color,
            );
        }
        Icon::Gear => {
            let c = p(12.0, 12.0);
            let r = w * 0.20;
            painter.circle_stroke(c, r, stroke);
            for i in 0..8 {
                let a = i as f32 / 8.0 * TAU;
                let (s, co) = a.sin_cos();
                painter.line_segment(
                    [
                        pos2(c.x + co * r * 1.30, c.y + s * r * 1.30),
                        pos2(c.x + co * r * 1.85, c.y + s * r * 1.85),
                    ],
                    Stroke::new(stroke_w * 1.3, color),
                );
            }
        }
        Icon::Speaker | Icon::SpeakerMuted => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    p(4.0, 9.5),
                    p(7.5, 9.5),
                    p(11.5, 5.5),
                    p(11.5, 18.5),
                    p(7.5, 14.5),
                    p(4.0, 14.5),
                ],
                color,
                Stroke::NONE,
            ));
            if icon == Icon::Speaker {
                for (i, rr) in [4.2_f32, 7.0].iter().enumerate() {
                    let r = w * rr / 24.0;
                    let c = p(11.0, 12.0);
                    let mut pts = Vec::new();
                    let spread = 48.0_f32.to_radians();
                    for k in 0..=16 {
                        let a = -spread + 2.0 * spread * (k as f32 / 16.0);
                        pts.push(pos2(c.x + r * a.cos(), c.y + r * a.sin()));
                    }
                    painter.add(egui::Shape::line(
                        pts,
                        Stroke::new(stroke_w * (1.0 - i as f32 * 0.15), color),
                    ));
                }
            } else {
                painter.line_segment([p(14.0, 8.5), p(19.0, 15.5)], stroke);
                painter.line_segment([p(19.0, 8.5), p(14.0, 15.5)], stroke);
            }
        }
        Icon::Close => {
            painter.line_segment([p(6.5, 6.5), p(17.5, 17.5)], stroke);
            painter.line_segment([p(17.5, 6.5), p(6.5, 17.5)], stroke);
        }
        Icon::Sun => {
            let c = p(12.0, 12.0);
            painter.circle_stroke(c, w * 0.19, stroke);
            for i in 0..8 {
                let a = i as f32 / 8.0 * TAU;
                let (s, co) = a.sin_cos();
                painter.line_segment(
                    [
                        pos2(c.x + co * w * 0.28, c.y + s * w * 0.28),
                        pos2(c.x + co * w * 0.38, c.y + s * w * 0.38),
                    ],
                    stroke,
                );
            }
        }
        Icon::CloudDrizzle => {
            // One cloud outline from three lobes, then three short drops.
            let mut pts = Vec::new();
            for i in 0..=12 {
                let a = (92.0 + 176.0 * i as f32 / 12.0).to_radians();
                pts.push(p(7.0 + 3.6 * a.cos(), 9.0 + 3.6 * a.sin()));
            }
            for i in 0..=14 {
                let a = (185.0 + 150.0 * i as f32 / 14.0).to_radians();
                pts.push(p(12.2 + 3.4 * a.cos(), 7.2 + 3.4 * a.sin()));
            }
            for i in 0..=12 {
                let a = (285.0 + 170.0 * i as f32 / 12.0).to_radians();
                pts.push(p(16.6 + 3.0 * a.cos(), 9.2 + 3.0 * a.sin()));
            }
            pts.push(p(6.87, 12.60));
            painter.add(egui::Shape::line(pts, stroke));
            for x in [8.0_f32, 12.0, 16.0] {
                let top = p(x, 15.0);
                let bottom = p(x - 1.2, 19.6);
                painter.line_segment([top, bottom], stroke);
                painter.circle_filled(bottom, stroke_w * 0.5, color);
            }
        }
        Icon::Leaf => {
            // A pointed leaf blade built from three curves, with a stem.
            let bez = |a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32), t: f32| {
                let u = 1.0 - t;
                (
                    u * u * u * a.0
                        + 3.0 * u * u * t * b.0
                        + 3.0 * u * t * t * c.0
                        + t * t * t * d.0,
                    u * u * u * a.1
                        + 3.0 * u * u * t * b.1
                        + 3.0 * u * t * t * c.1
                        + t * t * t * d.1,
                )
            };
            let tip = (19.0_f32, 2.6_f32);
            let right = (11.6_f32, 20.0_f32);
            let left = (9.6_f32, 6.2_f32);
            let mut pts = Vec::new();
            for i in 0..=12 {
                let (x, y) = bez(tip, (20.6, 12.0), (16.0, 19.4), right, i as f32 / 12.0);
                pts.push(p(x, y));
            }
            for i in 1..=12 {
                let (x, y) = bez(right, (5.2, 20.2), (4.0, 9.2), left, i as f32 / 12.0);
                pts.push(p(x, y));
            }
            for i in 1..=10 {
                let (x, y) = bez(left, (13.6, 4.4), (16.6, 4.0), tip, i as f32 / 10.0);
                pts.push(p(x, y));
            }
            painter.add(egui::Shape::line(pts, stroke));
            painter.line_segment(
                [p(2.6, 20.8), p(11.4, 12.6)],
                Stroke::new(stroke_w * 0.85, color),
            );
        }
        Icon::AudioWaveform => {
            // Four rounded bars of different heights read as a live waveform.
            for (x, h) in [(5.6_f32, 7.0_f32), (9.9, 18.0), (14.2, 12.0), (18.5, 6.0)] {
                let top = p(x, 12.0 - h * 0.5);
                let bottom = p(x, 12.0 + h * 0.5);
                painter.line_segment([top, bottom], stroke);
                painter.circle_filled(top, stroke_w * 0.5, color);
                painter.circle_filled(bottom, stroke_w * 0.5, color);
            }
        }
        Icon::Bell => {
            let mut pts = Vec::new();
            for i in 0..=16 {
                let a = (180.0_f32 + 180.0 * (i as f32 / 16.0)).to_radians();
                pts.push(p(12.0 + 5.0 * a.cos(), 14.0 + 5.0 * a.sin()));
            }
            painter.add(egui::Shape::line(pts, stroke));
            painter.line_segment([p(6.4, 14.0), p(6.4, 15.6)], stroke);
            painter.line_segment([p(17.6, 14.0), p(17.6, 15.6)], stroke);
            painter.line_segment([p(5.5, 17.0), p(18.5, 17.0)], stroke);
            painter.circle_filled(p(12.0, 19.2), w * 0.045, color);
        }
        Icon::Minus => {
            painter.line_segment([p(6.0, 12.0), p(18.0, 12.0)], stroke);
        }
        Icon::Plus => {
            painter.line_segment([p(6.0, 12.0), p(18.0, 12.0)], stroke);
            painter.line_segment([p(12.0, 6.0), p(12.0, 18.0)], stroke);
        }
        Icon::Clock => {
            let c = p(12.0, 12.0);
            painter.circle_stroke(c, w * 0.38, stroke);
            painter.line_segment([c, p(12.0, 7.0)], stroke);
            painter.line_segment([c, p(15.7, 13.4)], stroke);
        }
        Icon::Monitor => {
            let body = egui::Rect::from_min_max(p(3.5, 5.0), p(20.5, 16.5));
            painter.rect_stroke(body, w * 0.06, stroke);
            painter.line_segment([p(12.0, 16.5), p(12.0, 19.5)], stroke);
            painter.line_segment([p(8.5, 19.5), p(15.5, 19.5)], stroke);
        }
        Icon::Info => {
            let c = p(12.0, 12.0);
            painter.circle_stroke(c, w * 0.38, stroke);
            painter.line_segment([p(12.0, 11.0), p(12.0, 16.6)], stroke);
            painter.circle_filled(p(12.0, 8.0), stroke_w * 0.72, color);
        }
        Icon::Git => {
            // A small branch graph: one trunk, one fork, two commits.
            let radius = w * 0.085;
            let top = p(8.0, 6.0);
            let base = p(8.0, 18.0);
            painter.line_segment([top, base], stroke);
            let mut arm = Vec::new();
            for i in 0..=10 {
                let t = i as f32 / 10.0;
                let x = 8.0 + 8.0 * t;
                let y = 9.5 + 3.4 * (t * std::f32::consts::PI * 0.5).sin();
                arm.push(p(x, y));
            }
            painter.add(egui::Shape::line(arm, stroke));
            painter.circle_filled(top, radius, color);
            painter.circle_filled(p(16.0, 13.4), radius, color);
            painter.circle_stroke(base, radius, stroke);
        }
    }
}

/// A borderless icon button with a soft hover background.
pub fn icon_button(ui: &mut Ui, icon: Icon, size: f32, p: &Palette, tint: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let hovered = response.hovered();
    let bg = if response.is_pointer_button_down_on() {
        p.surface_low
    } else if hovered {
        p.surface_hi
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, size * 0.34, bg);
    }
    let inset = size * 0.24;
    paint_icon(ui.painter(), icon, rect.shrink(inset), tint);
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Horizontal slider with a filled track and a round thumb.
pub fn slider(ui: &mut Ui, value: &mut f32, width: f32, p: &Palette, accent: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 20.0), Sense::click_and_drag());
    let thumb_r = 6.5;
    let track = egui::Rect::from_min_max(
        pos2(rect.left() + thumb_r, rect.center().y - 2.0),
        pos2(rect.right() - thumb_r, rect.center().y + 2.0),
    );
    if let Some(pos) = response.interact_pointer_pos() {
        if response.dragged() || response.clicked() {
            let t = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
            if (*value - t).abs() > f32::EPSILON {
                *value = t;
            }
        }
    }
    let t = value.clamp(0.0, 1.0);
    let painter = ui.painter();
    painter.rect_filled(track, 2.0, p.surface_low);
    let filled = egui::Rect::from_min_max(
        track.min,
        pos2(track.left() + track.width() * t, track.bottom()),
    );
    painter.rect_filled(filled, 2.0, accent);
    let thumb_center = pos2(track.left() + track.width() * t, track.center().y);
    if response.hovered() || response.dragged() {
        painter.circle_filled(thumb_center, thumb_r + 3.0, accent.gamma_multiply(0.22));
    }
    painter.circle_filled(
        thumb_center,
        thumb_r,
        if p.dark { p.text } else { Color32::WHITE },
    );
    painter.circle_stroke(thumb_center, thumb_r, Stroke::new(1.0_f32, p.stroke_strong));
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// iOS-style switch.
pub fn toggle(ui: &mut Ui, on: &mut bool, p: &Palette, accent: Color32) -> Response {
    let size = vec2(38.0, 22.0);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(response.id, *on, 0.13);
    let bg = if *on {
        accent.gamma_multiply(0.85 + 0.15 * t)
    } else {
        p.surface_low
    };
    ui.painter().rect_filled(rect, size.y * 0.5, bg);
    if !*on {
        ui.painter()
            .rect_stroke(rect, size.y * 0.5, Stroke::new(1.0_f32, p.stroke));
    }
    let knob_r = size.y * 0.5 - 3.0;
    let x = egui::lerp(
        (rect.left() + 3.0 + knob_r)..=(rect.right() - 3.0 - knob_r),
        t,
    );
    ui.painter().circle_filled(
        pos2(x, rect.center().y),
        knob_r,
        if *on {
            // A dark knob on the light "on" track keeps the switch neutral.
            p.bg
        } else if p.dark {
            Color32::from_rgb(0xF5, 0xF5, 0xF7)
        } else {
            Color32::WHITE
        },
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// `−  25  +` control for whole numbers.
pub fn stepper(
    ui: &mut Ui,
    value: &mut u32,
    min: u32,
    max: u32,
    suffix: &str,
    p: &Palette,
) -> Response {
    let width = 118.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, 30.0), Sense::hover());
    ui.painter().rect_filled(rect, 9.0, p.surface_low);
    ui.painter()
        .rect_stroke(rect, 9.0, Stroke::new(1.0_f32, p.stroke));

    let btn = 26.0;
    let minus_rect = egui::Rect::from_min_size(
        pos2(rect.left() + 2.0, rect.center().y - btn * 0.5),
        vec2(btn, btn),
    );
    let plus_rect = egui::Rect::from_min_size(
        pos2(rect.right() - 2.0 - btn, rect.center().y - btn * 0.5),
        vec2(btn, btn),
    );

    let mut changed = false;
    for (id_shift, r, icon, delta) in [
        (0u8, minus_rect, Icon::Minus, -1i32),
        (1u8, plus_rect, Icon::Plus, 1i32),
    ] {
        let resp = ui.interact(r, ui.id().with(("step", id_shift, *value)), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, 7.0, p.surface_hi);
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        paint_icon(ui.painter(), icon, r.shrink(7.0), p.text_dim);
        if resp.clicked() {
            let next = (*value as i32 + delta).clamp(min as i32, max as i32) as u32;
            if next != *value {
                *value = next;
                changed = true;
            }
        }
    }

    let label = if suffix.is_empty() {
        format!("{value}")
    } else {
        format!("{value} {suffix}")
    };
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font_medium(13.0),
        p.text,
    );

    let mut response = ui.allocate_response(vec2(0.0, 0.0), Sense::hover());
    if changed {
        response.mark_changed();
    }
    response
}

/// Equal-width segmented control.
pub fn segmented(
    ui: &mut Ui,
    labels: &[&str],
    selected: &mut usize,
    width: f32,
    p: &Palette,
) -> Response {
    let height = 30.0;
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    ui.painter().rect_filled(rect, 9.0, p.surface_low);
    ui.painter()
        .rect_stroke(rect, 9.0, Stroke::new(1.0_f32, p.stroke));
    let seg_w = (width - 4.0) / labels.len().max(1) as f32;
    let mut changed = false;
    for (i, label) in labels.iter().enumerate() {
        let r = egui::Rect::from_min_size(
            pos2(rect.left() + 2.0 + seg_w * i as f32, rect.top() + 2.0),
            vec2(seg_w, height - 4.0),
        );
        let resp = ui.interact(r, ui.id().with(("seg", i)), Sense::click());
        if *selected == i {
            let bg = if p.dark { p.surface_hi } else { Color32::WHITE };
            ui.painter().rect_filled(r, 7.0, bg);
            ui.painter()
                .rect_stroke(r, 7.0, Stroke::new(1.0_f32, p.stroke));
        }
        let color = if *selected == i { p.text } else { p.text_dim };
        ui.painter().text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            *label,
            font_regular(12.5),
            color,
        );
        if resp.clicked() && *selected != i {
            *selected = i;
            changed = true;
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    if changed {
        response.mark_changed();
    }
    response
}

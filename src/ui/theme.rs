//! Colours, typography and the two hand-tuned themes.

use egui::{
    Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, Visuals,
};

use crate::config::ThemeMode;
use crate::timer::Session;

pub const FONT_LIGHT: &str = "inter-light";
pub const FONT_REGULAR: &str = "inter-regular";
pub const FONT_MEDIUM: &str = "inter-medium";
pub const FONT_SEMIBOLD: &str = "inter-semibold";

pub struct Palette {
    pub dark: bool,
    /// Window background behind the floating card.
    pub bg: Color32,
    /// Card / panel surface.
    pub surface: Color32,
    /// Raised surface (hover, inputs).
    pub surface_hi: Color32,
    /// Sunken surface (slider tracks, pills).
    pub surface_low: Color32,
    pub stroke: Color32,
    pub stroke_strong: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    /// Neutral fill for controls that are switched on (switches, sliders).
    pub control: Color32,
    pub work: Color32,
    pub short_break: Color32,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            dark: true,
            bg: Color32::from_rgb(0x0B, 0x0B, 0x0C),
            surface: Color32::from_rgb(0x14, 0x14, 0x16),
            surface_hi: Color32::from_rgb(0x1C, 0x1C, 0x1F),
            surface_low: Color32::from_rgb(0x0E, 0x0E, 0x10),
            stroke: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 18),
            stroke_strong: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 32),
            text: Color32::from_rgb(0xF5, 0xF5, 0xF7),
            text_dim: Color32::from_rgb(0x92, 0x92, 0x98),
            text_faint: Color32::from_rgb(0x55, 0x55, 0x5A),
            control: Color32::from_rgb(0xC9, 0xCC, 0xD3),
            // One accent per session family: coral for focus, pastel blue for
            // every break. Both are soft, so dark ink reads well on top.
            work: Color32::from_rgb(0xF0, 0x80, 0x68),
            short_break: Color32::from_rgb(0xA9, 0xC9, 0xF2),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            bg: Color32::from_rgb(0xF5, 0xF5, 0xF7),
            surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            surface_hi: Color32::from_rgb(0xEF, 0xEF, 0xF1),
            surface_low: Color32::from_rgb(0xE6, 0xE6, 0xEA),
            stroke: Color32::from_rgba_unmultiplied(0x00, 0x00, 0x00, 14),
            stroke_strong: Color32::from_rgba_unmultiplied(0x00, 0x00, 0x00, 30),
            text: Color32::from_rgb(0x17, 0x17, 0x19),
            text_dim: Color32::from_rgb(0x77, 0x77, 0x7E),
            text_faint: Color32::from_rgb(0xB0, 0xB0, 0xB5),
            control: Color32::from_rgb(0x3A, 0x3B, 0x40),
            // Same families, deepened so they stay legible on white.
            work: Color32::from_rgb(0xDE, 0x6A, 0x50),
            short_break: Color32::from_rgb(0x6C, 0x93, 0xCE),
        }
    }

    /// The single source of truth for a session's accent colour.
    pub fn accent(&self, session: Session) -> Color32 {
        match session {
            Session::Work => self.work,
            Session::ShortBreak | Session::LongBreak => self.short_break,
        }
    }

    /// Sidebar surface: a half step away from the window background.
    pub fn sidebar(&self) -> Color32 {
        if self.dark {
            Color32::from_rgb(0x0E, 0x0E, 0x10)
        } else {
            Color32::from_rgb(0xED, 0xED, 0xF0)
        }
    }
}

pub fn for_mode(mode: ThemeMode, system_is_light: bool) -> Palette {
    let light = match mode {
        ThemeMode::Dark => false,
        ThemeMode::Light => true,
        ThemeMode::System => system_is_light,
    };
    if light {
        Palette::light()
    } else {
        Palette::dark()
    }
}

pub fn family_light() -> FontFamily {
    FontFamily::Name("inter-light".into())
}

pub fn family_medium() -> FontFamily {
    FontFamily::Name("inter-medium".into())
}

pub fn family_semibold() -> FontFamily {
    FontFamily::Name("inter-semibold".into())
}

pub fn font_light(size: f32) -> FontId {
    FontId::new(size, family_light())
}

pub fn font_regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_medium(size: f32) -> FontId {
    FontId::new(size, family_medium())
}

pub fn font_semibold(size: f32) -> FontId {
    FontId::new(size, family_semibold())
}

pub fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        FONT_LIGHT.to_owned(),
        FontData::from_static(include_bytes!("../../assets/fonts/Inter-Light.ttf")),
    );
    fonts.font_data.insert(
        FONT_REGULAR.to_owned(),
        FontData::from_static(include_bytes!("../../assets/fonts/Inter-Regular.ttf")),
    );
    fonts.font_data.insert(
        FONT_MEDIUM.to_owned(),
        FontData::from_static(include_bytes!("../../assets/fonts/Inter-Medium.ttf")),
    );
    fonts.font_data.insert(
        FONT_SEMIBOLD.to_owned(),
        FontData::from_static(include_bytes!("../../assets/fonts/Inter-SemiBold.ttf")),
    );

    if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
        family.insert(0, FONT_REGULAR.to_owned());
        family.insert(1, FONT_MEDIUM.to_owned());
    }
    if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
        family.push(FONT_REGULAR.to_owned());
    }
    fonts.families.insert(
        FontFamily::Name("inter-light".into()),
        vec![FONT_LIGHT.to_owned(), FONT_REGULAR.to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name("inter-medium".into()),
        vec![FONT_MEDIUM.to_owned(), FONT_REGULAR.to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name("inter-semibold".into()),
        vec![FONT_SEMIBOLD.to_owned(), FONT_MEDIUM.to_owned()],
    );

    // The named Inter weights also have independent fallback chains.
    if let Some(data) = chinese_font() {
        let name = "windows-zh-cn";
        fonts.font_data.insert(name.into(), data);
        for family in fonts.families.values_mut() {
            family.push(name.into());
        }
    }

    ctx.set_fonts(fonts);
}

fn chinese_font() -> Option<FontData> {
    use ab_glyph::{Font, FontRef};

    let dir = std::path::PathBuf::from(
        std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into()),
    )
    .join("Fonts");

    for file in ["msyh.ttc", "msyh.ttf", "simhei.ttf", "simsun.ttc"] {
        let Ok(bytes) = std::fs::read(dir.join(file)) else {
            continue;
        };
        // Check face zero (also egui's default for TTC) before handing it to egui.
        if let Ok(font) = FontRef::try_from_slice(&bytes) {
            if font.glyph_id('中').0 != 0 {
                return Some(FontData::from_owned(bytes));
            }
        }
    }
    None
}

pub fn apply_style(ctx: &Context, p: &Palette) {
    let mut style = (*ctx.style()).clone();

    style.animation_time = 0.12;
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.slider_width = 180.0;
    style.spacing.interact_size.y = 24.0;
    // A thin scrollbar that appears only while scrolling.
    style.spacing.scroll.bar_width = 3.0;
    style.spacing.scroll.floating = true;
    style.spacing.scroll.bar_inner_margin = 4.0;
    style.spacing.scroll.bar_outer_margin = 0.0;

    style.text_styles = [
        (TextStyle::Heading, font_semibold(17.0)),
        (TextStyle::Body, font_regular(13.0)),
        (TextStyle::Button, font_medium(13.0)),
        (TextStyle::Small, font_regular(11.0)),
        (TextStyle::Monospace, font_regular(12.0)),
    ]
    .into();

    let mut visuals = if p.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = p.surface;
    visuals.extreme_bg_color = p.surface_low;
    visuals.faint_bg_color = p.surface_hi;
    visuals.override_text_color = Some(p.text);
    visuals.selection.bg_fill = p.surface_hi;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.stroke);
    visuals.widgets.inactive.weak_bg_fill = p.surface_hi;
    visuals.widgets.inactive.bg_fill = p.surface_hi;
    visuals.widgets.hovered.weak_bg_fill = p.surface_hi;
    visuals.widgets.hovered.bg_fill = p.surface_hi;
    visuals.widgets.active.bg_fill = p.surface_low;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 8.0),
        blur: 24.0,
        spread: 0.0,
        color: Color32::from_black_alpha(60),
    };
    visuals.popup_shadow = visuals.window_shadow;
    visuals.window_stroke = Stroke::new(1.0_f32, p.stroke);

    style.visuals = visuals;
    ctx.set_style(style);
}

/// Paint a soft multi-layer shadow behind a rounded rect.
pub fn paint_shadow(painter: &egui::Painter, rect: egui::Rect, radius: f32, strength: u8) {
    let layers = 8;
    for i in (1..=layers).rev() {
        let t = i as f32 / layers as f32;
        let grow = 1.0 + t * 7.0;
        let alpha = (strength as f32 * 0.055 * (1.0 - t)) as u8;
        painter.rect_filled(
            rect.expand(grow),
            radius + grow * 0.8,
            Color32::from_black_alpha(alpha),
        );
    }
}

/// Text with a fixed advance per glyph so the countdown never jitters.
pub fn stable_text(
    painter: &egui::Painter,
    center: egui::Pos2,
    text: &str,
    font: FontId,
    color: Color32,
) {
    let probe = painter.layout_no_wrap("0".to_owned(), font.clone(), color);
    let advance = probe.size().x;
    let colons = text.chars().filter(|c| *c == ':').count() as f32;
    let others = text.chars().count() as f32 - colons;
    let width = others * advance + colons * advance * 0.52;
    let mut x = center.x - width * 0.5;
    for ch in text.chars() {
        let glyph = painter.layout_no_wrap(ch.to_string(), font.clone(), color);
        let cell = if ch == ':' { advance * 0.52 } else { advance };
        painter.galley(
            egui::pos2(
                x + (cell - glyph.size().x) * 0.5,
                center.y - glyph.size().y * 0.5,
            ),
            glyph,
            color,
        );
        x += cell;
    }
}

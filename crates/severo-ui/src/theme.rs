//! Visual language for Severo: quiet neutrals, one teal accent, dense rows.

use std::sync::Arc;

use egui::{
    Color32, Context, CornerRadius, FontFamily, FontId, Margin, Stroke, Style, TextStyle, Ui,
    Visuals, vec2,
};

use crate::lab::{Accent, Settings, ThemeChoice};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Accent,
    Ok,
    Warn,
    Bad,
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub surface: Color32,

    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub line: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub on_accent: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub bad: Color32,
    pub bad_soft: Color32,
    pub on_bad: Color32,
    pub hover: Color32,
    pub input_bg: Color32,
    pub selection: Color32,
}

/// The accent for each theme: dark enough on light and light enough on dark to
/// carry white or near-black text (see the contrast test).
pub fn accent_color(accent: Accent, dark: bool) -> Color32 {
    let (light, night) = match accent {
        Accent::Teal => ((0x0b, 0x6b, 0x62), (0x62, 0xc9, 0xbb)),
        Accent::Blue => ((0x24, 0x57, 0xb8), (0x7f, 0xb0, 0xf5)),
        Accent::Violet => ((0x6d, 0x3f, 0xc0), (0xb4, 0x9a, 0xf0)),
        Accent::Rose => ((0xb0, 0x30, 0x5c), (0xf0, 0x8f, 0xb0)),
        Accent::Amber => ((0x96, 0x4f, 0x00), (0xf0, 0xa0, 0x60)),
        Accent::Graphite => ((0x3d, 0x45, 0x40), (0xb9, 0xc0, 0xbb)),
    };
    let (r, g, b) = if dark { night } else { light };
    Color32::from_rgb(r, g, b)
}

/// `base` with `amount` of `tint` mixed in.
fn tinted(base: Color32, tint: Color32, amount: f32) -> Color32 {
    base.lerp_to_gamma(tint, amount)
}

/// Text on the accent: whichever of white and near-black reads better.
fn on_accent_for(accent: Color32) -> Color32 {
    let (white, ink) = (Color32::WHITE, Color32::from_rgb(0x08, 0x14, 0x12));
    if contrast(white, accent) >= contrast(ink, accent) {
        white
    } else {
        ink
    }
}

fn luminance(c: Color32) -> f32 {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// WCAG contrast ratio, 1 to 21.
fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn palette_for(dark: bool, accent: Color32) -> Palette {
    let mut p = if dark {
        Palette {
            bg: Color32::from_rgb(0x10, 0x13, 0x12),
            panel: Color32::from_rgb(0x15, 0x19, 0x17),
            surface: Color32::from_rgb(0x1a, 0x1f, 0x1d),

            text: Color32::from_rgb(0xe8, 0xea, 0xe6),
            muted: Color32::from_rgb(0x9a, 0xa2, 0x9c),
            faint: Color32::from_rgb(0x1f, 0x24, 0x22),
            line: Color32::from_rgb(0x2c, 0x33, 0x2f),
            accent,
            accent_soft: Color32::PLACEHOLDER,
            on_accent: Color32::PLACEHOLDER,
            ok: Color32::from_rgb(0x7d, 0xcf, 0x9a),
            warn: Color32::from_rgb(0xe3, 0xb4, 0x5c),
            bad: Color32::from_rgb(0xef, 0x8b, 0x8b),
            bad_soft: Color32::from_rgb(0x32, 0x1d, 0x1d),
            on_bad: Color32::from_rgb(0x1a, 0x0d, 0x0d),
            hover: Color32::from_rgb(0x24, 0x2b, 0x27),
            input_bg: Color32::from_rgb(0x0d, 0x10, 0x0f),
            selection: Color32::PLACEHOLDER,
        }
    } else {
        Palette {
            bg: Color32::from_rgb(0xf3, 0xf3, 0xef),
            panel: Color32::from_rgb(0xf8, 0xf8, 0xf5),
            surface: Color32::from_rgb(0xff, 0xff, 0xfd),

            text: Color32::from_rgb(0x1b, 0x1e, 0x1c),
            muted: Color32::from_rgb(0x66, 0x6c, 0x67),
            faint: Color32::from_rgb(0xed, 0xee, 0xe9),
            line: Color32::from_rgb(0xdc, 0xde, 0xd7),
            accent,
            accent_soft: Color32::PLACEHOLDER,
            on_accent: Color32::PLACEHOLDER,
            ok: Color32::from_rgb(0x2c, 0x73, 0x4b),
            warn: Color32::from_rgb(0x8a, 0x5c, 0x00),
            bad: Color32::from_rgb(0xa3, 0x32, 0x32),
            bad_soft: Color32::from_rgb(0xf8, 0xe7, 0xe5),
            on_bad: Color32::from_rgb(0xff, 0xff, 0xff),
            hover: Color32::from_rgb(0xef, 0xf0, 0xeb),
            input_bg: Color32::from_rgb(0xff, 0xff, 0xff),
            selection: Color32::PLACEHOLDER,
        }
    };
    // The accent's tints follow it, so a new accent needs no new constants.
    let (soft, sel) = if dark { (0.10, 0.30) } else { (0.11, 0.25) };
    p.accent_soft = tinted(p.panel, accent, soft);
    p.selection = tinted(p.surface, accent, sel);
    p.on_accent = on_accent_for(accent);
    p
}

/// The accent travels in `selection.stroke`, which [`style_for`] sets from it.
pub fn palette(ui: &Ui) -> Palette {
    let visuals = ui.visuals();
    palette_for(visuals.dark_mode, visuals.selection.stroke.color)
}

pub fn tone_fg(p: &Palette, tone: Tone) -> Color32 {
    match tone {
        Tone::Neutral => p.muted,
        Tone::Accent => p.accent,
        Tone::Ok => p.ok,
        Tone::Warn => p.warn,
        Tone::Bad => p.bad,
    }
}

pub const SP_XS: f32 = 4.0;
pub const SP_SM: f32 = 8.0;
pub const SP_MD: f32 = 12.0;
pub const SP_LG: f32 = 16.0;
pub const SP_XL: f32 = 24.0;

/// Record or page title.
pub const T_TITLE: f32 = 20.0;
/// Group header, set in SemiBold.
pub const T_SECTION: f32 = 14.0;
pub const T_BODY: f32 = 14.0;
/// Labels, metadata, badges.
pub const T_LABEL: f32 = 12.0;
/// Timer and calculator readouts, monospace.
pub const T_READOUT: f32 = 26.0;

/// Widest a form gets.
pub const FORM_WIDTH: f32 = 720.0;
/// Width of a short numeric field.
pub const NUMBER_WIDTH: f32 = 140.0;
/// Below this window width the sidebar and lists take their compact widths.
pub const COMPACT_BELOW: f32 = 1000.0;
/// Below this pane width a form row or a record header stacks.
pub const NARROW: f32 = 520.0;

pub const RADIUS: CornerRadius = CornerRadius::same(4);

// Inter is bundled (assets/fonts, OFL) so the app looks the same on every machine.
const INTER_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");
const INTER_MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/Inter-Medium.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf");

/// Headings, the wordmark and record titles: Inter SemiBold.
pub const DISPLAY_FAMILY: &str = "Inter Display";

pub fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(DISPLAY_FAMILY.into()))
}

fn install_fonts(ctx: &Context) {
    let key = egui::Id::unique("severo/fonts");
    if ctx.data(|d| d.get_temp::<bool>(key).unwrap_or(false)) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(key, true));

    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in [
        ("inter-regular", INTER_REGULAR),
        ("inter-medium", INTER_MEDIUM),
        ("inter-semibold", INTER_SEMIBOLD),
    ] {
        fonts.font_data.insert(
            name.to_owned(),
            Arc::new(egui::FontData::from_static(bytes)),
        );
    }

    // Keep egui's own faces behind Inter so any glyph Inter lacks still draws.
    let fallbacks = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mut proportional = vec!["inter-regular".to_owned()];
    proportional.extend(fallbacks.iter().cloned());
    fonts
        .families
        .insert(FontFamily::Proportional, proportional);

    let mut display = vec![
        "inter-semibold".to_owned(),
        "inter-medium".to_owned(),
        "inter-regular".to_owned(),
    ];
    display.extend(fallbacks);
    fonts
        .families
        .insert(FontFamily::Name(DISPLAY_FAMILY.into()), display);

    ctx.set_fonts(fonts);
}

/// Applies the look the settings ask for: theme, accent, scale, motion.
pub fn apply(ctx: &Context, settings: &Settings) {
    install_fonts(ctx);
    ctx.set_zoom_factor(settings.scale());
    let (accent, reduce_motion) = (settings.accent, settings.reduce_motion);
    ctx.set_theme(match settings.theme {
        ThemeChoice::System => egui::ThemePreference::System,
        ThemeChoice::Light => egui::ThemePreference::Light,
        ThemeChoice::Dark => egui::ThemePreference::Dark,
    });
    for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
        ctx.style_mut_of(theme, |style| style_for(style, dark, accent, reduce_motion));
    }
}

/// Every transition in the app takes `style.animation_time`, so zero here is
/// the whole of "reduce motion".
fn style_for(style: &mut Style, dark: bool, accent: Accent, reduce_motion: bool) {
    let p = palette_for(dark, accent_color(accent, dark));
    style.visuals = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    let visuals = &mut style.visuals;
    visuals.override_text_color = Some(p.text);
    visuals.panel_fill = p.panel;
    visuals.window_fill = p.surface;
    visuals.extreme_bg_color = p.input_bg;
    visuals.faint_bg_color = p.faint;
    visuals.code_bg_color = p.faint;
    visuals.hyperlink_color = p.accent;
    visuals.warn_fg_color = p.warn;
    visuals.error_fg_color = p.bad;
    // A tint, not the accent: selected labels keep the body text colour.
    visuals.selection.bg_fill = p.selection;
    visuals.selection.stroke = Stroke::new(1.0, p.accent);
    visuals.window_stroke = Stroke::new(1.0, p.line);

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = p.panel;
    widgets.noninteractive.weak_bg_fill = p.panel;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
    widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.muted);

    widgets.inactive.bg_fill = p.surface;
    widgets.inactive.weak_bg_fill = p.surface;
    widgets.inactive.bg_stroke = Stroke::new(1.0, p.line);
    widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);

    widgets.hovered.bg_fill = p.hover;
    widgets.hovered.weak_bg_fill = p.hover;
    widgets.hovered.bg_stroke = Stroke::new(1.0, p.muted);
    widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);

    widgets.active.bg_fill = p.accent_soft;
    widgets.active.weak_bg_fill = p.accent_soft;
    widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
    widgets.active.fg_stroke = Stroke::new(1.0, p.text);

    for w in [
        &mut widgets.noninteractive,
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
    ] {
        w.corner_radius = RADIUS;
    }

    style.spacing.item_spacing = vec2(SP_SM, SP_SM);
    style.spacing.button_padding = vec2(10.0, 5.0);
    style.spacing.interact_size = vec2(40.0, 26.0);
    style.spacing.indent = 16.0;
    style.spacing.window_margin = Margin::same(SP_LG as i8);
    style.spacing.combo_width = 160.0;
    style.animation_time = if reduce_motion { 0.0 } else { 0.12 };

    style.text_styles = [
        (TextStyle::Heading, display(T_TITLE)),
        (
            TextStyle::Body,
            FontId::new(T_BODY, FontFamily::Proportional),
        ),
        (
            TextStyle::Button,
            FontId::new(T_BODY, FontFamily::Proportional),
        ),
        (
            TextStyle::Small,
            FontId::new(T_LABEL, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(T_LABEL, FontFamily::Monospace),
        ),
    ]
    .into();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_accent_is_legible_on_both_themes() {
        for dark in [false, true] {
            for accent in Accent::ALL {
                let p = palette_for(dark, accent_color(accent, dark));
                for ground in [p.bg, p.panel, p.surface] {
                    let ratio = contrast(p.accent, ground);
                    assert!(ratio >= 3.0, "{accent:?} dark={dark} on ground: {ratio:.2}");
                }
                let ratio = contrast(p.on_accent, p.accent);
                assert!(
                    ratio >= 4.5,
                    "{accent:?} dark={dark} text on accent: {ratio:.2}"
                );
            }
        }
    }
}

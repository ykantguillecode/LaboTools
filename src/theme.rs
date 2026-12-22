//! Visual language for LabTools: quiet neutrals, one teal accent, dense rows.

use std::sync::Arc;

use chrono::NaiveDate;
use egui::{
    Align2, Color32, Context, CornerRadius, FontFamily, FontId, Margin, RichText, Sense, Stroke,
    Style, TextStyle, Ui, Visuals, vec2,
};

use crate::lab::ThemeChoice;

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
}

pub fn palette_for(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: Color32::from_rgb(0x10, 0x13, 0x12),
            panel: Color32::from_rgb(0x15, 0x19, 0x17),
            surface: Color32::from_rgb(0x1a, 0x1f, 0x1d),

            text: Color32::from_rgb(0xe8, 0xea, 0xe6),
            muted: Color32::from_rgb(0x9a, 0xa2, 0x9c),
            faint: Color32::from_rgb(0x1f, 0x24, 0x22),
            line: Color32::from_rgb(0x2c, 0x33, 0x2f),
            accent: Color32::from_rgb(0x62, 0xc9, 0xbb),
            accent_soft: Color32::from_rgb(0x1c, 0x2f, 0x2b),
            on_accent: Color32::from_rgb(0x08, 0x14, 0x12),
            ok: Color32::from_rgb(0x7d, 0xcf, 0x9a),
            warn: Color32::from_rgb(0xe3, 0xb4, 0x5c),
            bad: Color32::from_rgb(0xef, 0x8b, 0x8b),
            bad_soft: Color32::from_rgb(0x32, 0x1d, 0x1d),
            on_bad: Color32::from_rgb(0x1a, 0x0d, 0x0d),
            hover: Color32::from_rgb(0x24, 0x2b, 0x27),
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
            accent: Color32::from_rgb(0x0b, 0x6b, 0x62),
            accent_soft: Color32::from_rgb(0xe3, 0xf1, 0xee),
            on_accent: Color32::from_rgb(0xff, 0xff, 0xff),
            ok: Color32::from_rgb(0x2c, 0x73, 0x4b),
            warn: Color32::from_rgb(0x8a, 0x5c, 0x00),
            bad: Color32::from_rgb(0xa3, 0x32, 0x32),
            bad_soft: Color32::from_rgb(0xf8, 0xe7, 0xe5),
            on_bad: Color32::from_rgb(0xff, 0xff, 0xff),
            hover: Color32::from_rgb(0xef, 0xf0, 0xeb),
        }
    }
}

pub fn palette(ui: &Ui) -> Palette {
    palette_for(ui.visuals().dark_mode)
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

pub const RADIUS: CornerRadius = CornerRadius::same(4);

/// Well group fills, pale in light and deep in dark so body text reads on both.
pub const WELL_COLOUR_NAMES: [&str; crate::plates::model::WELL_COLOURS as usize] = [
    "Blue", "Orange", "Green", "Yellow", "Purple", "Red", "Grey", "Indigo",
];

pub fn well_colour(dark: bool, index: u8) -> Color32 {
    const LIGHT: [u32; 8] = [
        0xa9d3f0, 0xf6c98a, 0x9fdcc4, 0xf0e487, 0xe3bfd6, 0xf3ad9a, 0xcbcfc6, 0xc1c0f0,
    ];
    const DARK: [u32; 8] = [
        0x1f5273, 0x754c14, 0x1d5e47, 0x5e5610, 0x66385a, 0x7a3425, 0x4b514b, 0x413e7d,
    ];
    let set = if dark { DARK } else { LIGHT };
    let [_, r, g, b] = set[usize::from(index) % set.len()].to_be_bytes();
    Color32::from_rgb(r, g, b)
}

// Inter is bundled (assets/fonts, OFL) so the app looks the same on every machine.
const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const INTER_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Inter-Medium.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");

/// Headings, the wordmark and record titles: Inter SemiBold.
pub const DISPLAY_FAMILY: &str = "Inter Display";

pub fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(DISPLAY_FAMILY.into()))
}

fn install_fonts(ctx: &Context) {
    let key = egui::Id::unique("labtools/fonts");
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

pub fn apply(ctx: &Context, choice: ThemeChoice) {
    install_fonts(ctx);
    ctx.set_theme(match choice {
        ThemeChoice::System => egui::ThemePreference::System,
        ThemeChoice::Light => egui::ThemePreference::Light,
        ThemeChoice::Dark => egui::ThemePreference::Dark,
    });
    ctx.style_mut_of(egui::Theme::Light, |style| dark_theme(style, false));
    ctx.style_mut_of(egui::Theme::Dark, |style| dark_theme(style, true));
}

fn dark_theme(style: &mut Style, dark: bool) {
    let p = palette_for(dark);
    style.visuals = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    let visuals = &mut style.visuals;
    visuals.override_text_color = Some(p.text);
    visuals.panel_fill = p.panel;
    visuals.window_fill = p.surface;
    visuals.extreme_bg_color = if dark {
        Color32::from_rgb(0x0d, 0x10, 0x0f)
    } else {
        Color32::from_rgb(0xff, 0xff, 0xff)
    };
    visuals.faint_bg_color = p.faint;
    visuals.code_bg_color = p.faint;
    visuals.hyperlink_color = p.accent;
    visuals.warn_fg_color = p.warn;
    visuals.error_fg_color = p.bad;
    // A tint, not the accent: selected labels keep the body text colour.
    visuals.selection.bg_fill = if dark {
        Color32::from_rgb(0x27, 0x55, 0x4d)
    } else {
        Color32::from_rgb(0xbf, 0xe3, 0xdc)
    };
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
    style.animation_time = 0.12;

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

// ---------------------------------------------------------------------------
// Layout helpers

/// How wide content may get: fill the pane, grow past the narrow measure as the
/// window widens, but stop short of stretching lines across an ultrawide monitor.
///
/// `Ui::set_max_width` *sets* the width, so this only ever narrows: a fixed cap
/// would also widen a small window and pin the layout against a resize.
pub fn cap_content(ui: &mut Ui, narrow: f32) {
    let available = ui.available_width();
    let grown = narrow + (available - narrow).max(0.0) * 0.75;
    let cap = grown.min(narrow * 1.75);
    ui.set_max_width(available.min(cap));
}

/// One row of a form: two equal columns, or one when the pane is narrow.
/// The left field goes to `cols[0]`, the right one to `cols[cols.len() - 1]`.
pub fn pair(ui: &mut Ui, add: impl FnOnce(&mut [Ui])) {
    let columns = if ui.available_width() < 520.0 { 1 } else { 2 };
    ui.columns(columns, add);
}

/// A full-width screen: scrolls vertically and never stretches past `width`.
pub fn page(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::NONE
                .inner_margin(Margin::symmetric(SP_XL as i8, SP_LG as i8))
                .show(ui, |ui| {
                    cap_content(ui, width);
                    add(ui);
                });
        });
}

/// The pane beside a list: background, scrolling and the form measure.
pub fn detail(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::NONE
        .fill(palette(ui).bg)
        .inner_margin(Margin::symmetric(SP_LG as i8, SP_MD as i8))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(ui.available_width().min(FORM_WIDTH));
                    add(ui);
                });
        });
}

/// A record's editable title with its actions. The title wraps instead of being
/// cut off, and in a narrow pane the actions move under it. `actions` is laid
/// out right to left. Returns whether the title changed.
pub fn record_header(
    ui: &mut Ui,
    title: &mut String,
    hint: &str,
    focus: bool,
    actions: impl FnOnce(&mut Ui),
) -> bool {
    let field = |ui: &mut Ui, title: &mut String| {
        let response = ui.add(
            egui::TextEdit::multiline(title)
                .font(display(T_TITLE))
                .frame(egui::Frame::NONE)
                .desired_rows(1)
                .desired_width(f32::INFINITY)
                .return_key(None)
                .hint_text(hint),
        );
        if focus {
            response.request_focus();
        }
        if response.changed() {
            // A pasted line break would otherwise end up in the name.
            *title = title.replace(['\r', '\n'], " ");
        }
        response.changed()
    };
    let right = egui::Layout::right_to_left(egui::Align::Min);
    if ui.available_width() < 520.0 {
        let changed = field(ui, title);
        ui.horizontal(|ui| ui.with_layout(right, actions));
        changed
    } else {
        ui.horizontal(|ui| {
            ui.with_layout(right, |ui| {
                actions(ui);
                ui.vertical(|ui| field(ui, title)).inner
            })
            .inner
        })
        .inner
    }
}

/// The quiet "More" menu of a record header; true when delete is chosen.
pub fn more_menu(ui: &mut Ui, delete: &str) -> bool {
    let mut chosen = false;
    ui.menu_button("More", |ui| {
        if ui.button(delete).clicked() {
            chosen = true;
            ui.close();
        }
    });
    chosen
}

/// Facts about a record on one line, coloured only when they mean something.
pub fn meta(ui: &mut Ui, items: &[(String, Tone)]) {
    let p = palette(ui);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = SP_MD;
        for (text, tone) in items {
            ui.label(RichText::new(text).size(T_LABEL).color(tone_fg(&p, *tone)));
        }
    });
}

pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str, right: impl FnOnce(&mut Ui)) {
    let p = palette(ui);
    egui::Sides::new().show(
        ui,
        |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(title).font(display(T_TITLE)).color(p.text));
                if !subtitle.is_empty() {
                    ui.label(RichText::new(subtitle).size(T_LABEL).color(p.muted));
                }
            });
        },
        right,
    );
    ui.add_space(SP_MD);
}

pub fn caption(ui: &mut Ui, text: &str) {
    let p = palette(ui);
    ui.label(RichText::new(text).size(T_LABEL).color(p.muted));
}

/// A group header over a hairline: how forms and lists are grouped, not frames.
pub fn section(ui: &mut Ui, title: &str) {
    let p = palette(ui);
    ui.add_space(SP_XL);
    ui.label(RichText::new(title).font(display(T_SECTION)).color(p.text));
    ui.separator();
    ui.add_space(SP_XS);
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = palette(ui);
    egui::Frame::NONE
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.line))
        .corner_radius(RADIUS)
        .inner_margin(Margin::same(14))
        .show(ui, add)
        .inner
}

pub fn field(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    let p = palette(ui);
    ui.label(RichText::new(label).size(T_LABEL).color(p.muted));
    add(ui);
    ui.add_space(SP_SM);
}

pub fn text(ui: &mut Ui, label: &str, value: &mut String) -> bool {
    let mut changed = false;
    field(ui, label, |ui| {
        changed = ui
            .add(
                egui::TextEdit::singleline(value)
                    .desired_width(f32::INFINITY)
                    .hint_text("—"),
            )
            .changed();
    });
    changed
}

pub fn multiline(ui: &mut Ui, label: &str, value: &mut String, rows: usize) -> bool {
    let mut changed = false;
    field(ui, label, |ui| {
        changed = ui
            .add(
                egui::TextEdit::multiline(value)
                    .desired_width(f32::INFINITY)
                    .desired_rows(rows),
            )
            .changed();
    });
    changed
}

pub fn search(ui: &mut Ui, value: &mut String, hint: &str) -> egui::Response {
    ui.add(
        egui::TextEdit::singleline(value)
            .desired_width(f32::INFINITY)
            .hint_text(hint),
    )
}

pub fn combo<T: PartialEq + Copy>(
    ui: &mut Ui,
    label: &str,
    salt: impl std::hash::Hash + std::fmt::Debug,
    current: &mut T,
    options: &[(T, &str)],
) -> bool {
    let mut changed = false;
    field(ui, label, |ui| {
        let selected = options
            .iter()
            .find(|(value, _)| *value == *current)
            .map(|(_, label)| *label)
            .unwrap_or("—");
        egui::ComboBox::from_id_salt(salt)
            .selected_text(selected)
            .width(ui.available_width().max(120.0))
            .show_ui(ui, |ui| {
                for (value, label) in options {
                    if ui.selectable_value(current, *value, *label).changed() {
                        changed = true;
                    }
                }
            });
    });
    changed
}

pub fn date_input(
    ui: &mut Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    value: &mut Option<NaiveDate>,
) -> bool {
    let p = palette(ui);
    let id = ui.make_persistent_id(("date-input", salt));
    let mut buf = ui
        .data_mut(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| {
            value
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_default()
        });

    let mut changed = false;
    ui.label(RichText::new(label).size(T_LABEL).color(p.muted));
    let mut row_changed = false;
    let mut focused = false;
    ui.horizontal(|ui| {
        let response = ui.add(
            egui::TextEdit::singleline(&mut buf)
                .hint_text("YYYY-MM-DD")
                .desired_width(110.0),
        );
        focused = response.has_focus();
        if response.changed() {
            row_changed = true;
        }
        if ui.button("Today").clicked() {
            *value = Some(crate::format::today());
            buf = crate::format::today().format("%Y-%m-%d").to_string();
            row_changed = true;
        }
    });

    let trimmed = buf.trim();
    let parsed = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d").ok();
    if row_changed {
        if trimmed.is_empty() {
            *value = None;
            changed = true;
        } else if let Some(date) = parsed {
            *value = Some(date);
            changed = true;
        }
    }
    if !trimmed.is_empty() && parsed.is_none() {
        ui.label(
            RichText::new("Use the format YYYY-MM-DD.")
                .size(T_LABEL)
                .color(p.bad),
        );
    } else if !focused && !row_changed {
        buf = value
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_default();
    }
    ui.add_space(SP_SM);
    ui.data_mut(|d| d.insert_temp(id, buf));
    changed
}

pub fn date_required(
    ui: &mut Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    value: &mut NaiveDate,
) -> bool {
    let mut opt = Some(*value);
    let changed = date_input(ui, salt, label, &mut opt);
    if let Some(date) = opt {
        *value = date;
    }
    changed
}

/// Whether the field drawn by [`date_input`] with this salt holds a date.
pub fn date_is_valid(ui: &Ui, salt: impl std::hash::Hash + std::fmt::Debug) -> bool {
    let id = ui.make_persistent_id(("date-input", salt));
    ui.data_mut(|d| d.get_temp::<String>(id))
        .is_some_and(|buf| NaiveDate::parse_from_str(buf.trim(), "%Y-%m-%d").is_ok())
}

/// An optional percentage: empty means not measured, which is not zero.
pub fn percent_input(
    ui: &mut Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    value: &mut Option<f32>,
) -> bool {
    let id = ui.make_persistent_id(("percent-input", salt));
    let shown = value.map(|v| v.to_string()).unwrap_or_default();
    let mut buf = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or(shown);
    let mut changed = false;
    let mut focused = false;
    field(ui, label, |ui| {
        let response = ui.add(
            egui::TextEdit::singleline(&mut buf)
                .hint_text("Not measured")
                .desired_width(NUMBER_WIDTH),
        );
        focused = response.has_focus();
        let text = buf.trim();
        let parsed = text
            .parse::<f32>()
            .ok()
            .filter(|v| (0.0..=100.0).contains(v));
        if response.changed() && (text.is_empty() || parsed.is_some()) {
            *value = parsed;
            changed = true;
        }
        if !text.is_empty() && parsed.is_none() {
            ui.label(
                RichText::new("Enter a number from 0 to 100.")
                    .size(T_LABEL)
                    .color(palette(ui).bad),
            );
        } else if !focused {
            buf = value.map(|v| v.to_string()).unwrap_or_default();
        }
    });
    ui.data_mut(|d| d.insert_temp(id, buf));
    changed
}

// ---------------------------------------------------------------------------
// Actions and status

/// The one filled button of a screen.
pub fn primary(ui: &Ui, label: &str) -> egui::Button<'static> {
    let p = palette(ui);
    egui::Button::new(RichText::new(label.to_owned()).color(p.on_accent))
        .fill(p.accent)
        .min_size(vec2(0.0, 28.0))
}

pub fn primary_button(ui: &mut Ui, label: &str) -> egui::Response {
    let button = primary(ui, label);
    ui.add(button)
}

pub fn danger_button(ui: &mut Ui, label: &str) -> egui::Response {
    let p = palette(ui);
    ui.add(
        egui::Button::new(RichText::new(label).color(p.bad))
            .fill(p.bad_soft)
            .stroke(Stroke::new(1.0, p.bad))
            .min_size(vec2(0.0, 26.0)),
    )
}

pub fn empty_state(ui: &mut Ui, title: &str, body: &str, action: &str) -> bool {
    let p = palette(ui);
    let mut clicked = false;
    ui.vertical(|ui| {
        ui.label(RichText::new(title).font(display(T_SECTION)).color(p.text));
        ui.label(RichText::new(body).size(T_LABEL).color(p.muted));
        ui.add_space(SP_SM);
        clicked = ui.button(action).clicked();
    });
    clicked
}

pub fn confirm(
    ctx: &Context,
    id: &str,
    open: &mut bool,
    title: &str,
    body: &str,
    action: &str,
) -> bool {
    if !*open {
        return false;
    }
    let p = palette_for(ctx.style_of(ctx.theme()).visuals.dark_mode);
    let mut confirmed = false;
    let modal = egui::Modal::new(egui::Id::unique(("confirm", id))).show(ctx, |ui| {
        ui.set_max_width(380.0);
        ui.label(RichText::new(title).font(display(T_SECTION)).color(p.text));
        ui.add_space(SP_XS);
        ui.label(RichText::new(body).color(p.muted));
        ui.add_space(SP_LG);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let action_button = egui::Button::new(RichText::new(action).color(p.on_bad))
                .fill(p.bad)
                .min_size(vec2(0.0, 28.0));
            if ui.add(action_button).clicked() {
                confirmed = true;
            }
            if ui.button("Cancel").clicked() {
                *open = false;
            }
        });
    });
    if modal.should_close() {
        *open = false;
    }
    if confirmed {
        *open = false;
    }
    confirmed
}

// ---------------------------------------------------------------------------
// Lists and navigation

pub fn list_frame(ui: &Ui) -> egui::Frame {
    let p = palette(ui);
    egui::Frame::NONE
        .fill(p.panel)
        .inner_margin(Margin::symmetric(12, 12))
}

/// The list column of a list-detail screen.
pub fn list_panel(ui: &Ui, id: &'static str) -> egui::Panel {
    let panel = egui::Panel::left(id).frame(list_frame(ui));
    if ui.ctx().content_rect().width() < COMPACT_BELOW {
        panel.resizable(false).exact_size(240.0)
    } else {
        panel
            .resizable(true)
            .default_size(300.0)
            .size_range(250.0..=400.0)
    }
}

/// A list's title and its "New" button; `filled` when no detail action owns the
/// primary. Returns whether "New" was clicked.
pub fn list_header(ui: &mut Ui, title: &str, filled: bool) -> bool {
    let p = palette(ui);
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).font(display(T_TITLE)).color(p.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            clicked = if filled {
                primary_button(ui, "New").clicked()
            } else {
                ui.button("New").clicked()
            };
        });
    });
    ui.add_space(SP_SM);
    clicked
}

pub fn list_item(
    ui: &mut Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    title: &str,
    meta: &str,
    right: Option<(&str, Color32)>,
    selected: bool,
) -> egui::Response {
    let p = palette(ui);
    let width = ui.available_width().max(120.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 47.0), Sense::hover());
    let response = ui
        .interact(rect, ui.scope_id().with(("item", salt)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, title));

    let bg = if selected {
        p.accent_soft
    } else if response.hovered() {
        p.hover
    } else {
        Color32::TRANSPARENT
    };
    let painter = ui.painter();
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, RADIUS, bg);
    }
    if selected {
        let bar = egui::Rect::from_min_size(
            rect.left_top() + vec2(0.0, 9.0),
            vec2(2.0, rect.height() - 18.0),
        );
        painter.rect_filled(bar, CornerRadius::same(1), p.accent);
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect.shrink(1.0),
            RADIUS,
            Stroke::new(1.0, p.accent),
            egui::StrokeKind::Inside,
        );
    }

    let text_right = rect.right() - 10.0;
    let title_font = FontId::proportional(T_BODY);
    let meta_font = FontId::proportional(T_LABEL);
    // The right-hand text takes what it needs; title and meta get the rest.
    let reserved = right.map_or(0.0, |(text, _)| {
        ui.painter()
            .layout_no_wrap(text.to_owned(), meta_font.clone(), p.text)
            .size()
            .x
            + SP_SM
    });
    let title_width = text_right - reserved - (rect.left() + 10.0);
    let title = elide(ui, title, &title_font, title_width);
    let meta = elide(ui, meta, &meta_font, title_width);
    ui.painter().text(
        rect.left_top() + vec2(10.0, 6.0),
        Align2::LEFT_TOP,
        &title,
        title_font,
        p.text,
    );
    ui.painter().text(
        rect.left_top() + vec2(10.0, 25.0),
        Align2::LEFT_TOP,
        &meta,
        meta_font,
        p.muted,
    );
    if let Some((right_text, color)) = right {
        painter.text(
            egui::pos2(text_right, rect.center().y),
            Align2::RIGHT_CENTER,
            right_text,
            FontId::proportional(T_LABEL),
            color,
        );
    }

    response
}

pub fn elide(ui: &Ui, text: &str, font: &FontId, max_width: f32) -> String {
    if max_width <= 0.0 {
        return String::new();
    }
    let width = |candidate: &str| {
        ui.painter()
            .layout_no_wrap(candidate.to_owned(), font.clone(), Color32::WHITE)
            .size()
            .x
    };
    if width(text) <= max_width {
        return text.to_owned();
    }
    // A prefix only gets wider as it grows, so bisect instead of laying the text
    // out once per dropped character: this runs for every list row, every frame.
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let candidate = format!("{}…", chars[..mid].iter().collect::<String>());
        if width(&candidate) <= max_width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo == 0 {
        "…".to_owned()
    } else {
        format!("{}…", chars[..lo].iter().collect::<String>())
    }
}

pub fn nav_item(ui: &mut Ui, label: &str, alerts: usize, selected: bool) -> egui::Response {
    let p = palette(ui);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 29.0), Sense::hover());
    let response = ui
        .interact(rect, ui.scope_id().with(("nav", label)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);

    if selected {
        ui.painter().rect_filled(rect, RADIUS, p.accent_soft);
        let bar = egui::Rect::from_min_size(
            rect.left_top() + vec2(0.0, 7.0),
            vec2(2.0, rect.height() - 14.0),
        );
        ui.painter()
            .rect_filled(bar, CornerRadius::same(1), p.accent);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, RADIUS, p.hover);
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(1.0),
            RADIUS,
            Stroke::new(1.0, p.accent),
            egui::StrokeKind::Inside,
        );
    }

    let color = if selected { p.text } else { p.muted };
    ui.painter().text(
        rect.left_center() + vec2(12.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(T_BODY),
        color,
    );
    if alerts > 0 {
        ui.painter().text(
            rect.right_center() + vec2(-SP_SM, 0.0),
            Align2::RIGHT_CENTER,
            alerts,
            FontId::proportional(T_LABEL),
            p.warn,
        );
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
    response
}

/// A segmented control: the current choice is tinted, the rest are bare text.
/// Wraps onto more rows. Never filled: that is the primary action's look.
pub fn tabs<T: Copy + PartialEq>(ui: &mut Ui, current: &mut T, items: &[(T, &str)]) -> bool {
    let p = palette(ui);
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(SP_XS, SP_XS);
        for (value, label) in items {
            let selected = *current == *value;
            let color = if selected { p.text } else { p.muted };
            let response = ui.add(
                egui::Button::new(RichText::new(*label).color(color))
                    .fill(if selected {
                        p.accent_soft
                    } else {
                        Color32::TRANSPARENT
                    })
                    .stroke(Stroke::NONE)
                    .selected(selected),
            );
            if response.clicked() && !selected {
                *current = *value;
                changed = true;
            }
        }
    });
    changed
}

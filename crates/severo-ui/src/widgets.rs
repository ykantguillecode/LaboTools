//! Drawing helpers built on the theme.

use crate::format::{iso_date, parse_iso_date};
use chrono::NaiveDate;
use egui::{
    Align2, Color32, Context, CornerRadius, FontId, Margin, RichText, Sense, Stroke, Ui, vec2,
};

use crate::format::today;
use crate::lab::Id;
use crate::motion;
use crate::theme::{
    COMPACT_BELOW, FORM_WIDTH, NARROW, NUMBER_WIDTH, RADIUS, SP_LG, SP_MD, SP_SM, SP_XL, SP_XS,
    T_BODY, T_LABEL, T_SECTION, T_TITLE, Tone, display, palette, tone_fg,
};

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
/// Returns whether either side changed.
pub fn pair(
    ui: &mut Ui,
    left: impl FnOnce(&mut Ui) -> bool,
    right: impl FnOnce(&mut Ui) -> bool,
) -> bool {
    let columns = if ui.available_width() < NARROW { 1 } else { 2 };
    ui.columns(columns, |cols| {
        let changed = left(&mut cols[0]);
        right(&mut cols[columns - 1]) || changed
    })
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
    pane(ui, |ui| {
        ui.set_max_width(ui.available_width().min(FORM_WIDTH));
        add(ui);
    });
}

/// [`detail`] without the form measure.
pub fn pane(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::NONE
        .fill(palette(ui).bg)
        .inner_margin(Margin::symmetric(SP_LG as i8, SP_MD as i8))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, add);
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
    if ui.available_width() < NARROW {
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
            small(ui, text, tone_fg(&p, *tone));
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
                    small(ui, subtitle, p.muted);
                }
            });
        },
        right,
    );
    ui.add_space(SP_MD);
}

/// Text at label size.
pub fn small(ui: &mut Ui, text: impl Into<String>, color: Color32) -> egui::Response {
    ui.label(RichText::new(text).size(T_LABEL).color(color))
}

pub fn caption(ui: &mut Ui, text: &str) {
    let p = palette(ui);
    small(ui, text, p.muted);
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
    caption(ui, label);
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

pub struct DateEdit {
    pub changed: bool,
    /// Whether the field holds a date.
    pub valid: bool,
}

pub fn date_input(
    ui: &mut Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    value: &mut Option<NaiveDate>,
) -> bool {
    date_input_state(ui, salt, label, value).changed
}

pub fn date_input_state(
    ui: &mut Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    value: &mut Option<NaiveDate>,
) -> DateEdit {
    let p = palette(ui);
    let id = ui.make_persistent_id(("date-input", salt));
    let mut buf = ui
        .data_mut(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| value.map(iso_date).unwrap_or_default());

    let mut changed = false;
    small(ui, label, p.muted);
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
            *value = Some(today());
            buf = iso_date(today());
            row_changed = true;
        }
    });

    let trimmed = buf.trim();
    let parsed = parse_iso_date(trimmed);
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
        small(ui, "Use the format YYYY-MM-DD.", p.bad);
    } else if !focused && !row_changed {
        buf = value.map(iso_date).unwrap_or_default();
    }
    ui.add_space(SP_SM);
    let valid = parse_iso_date(buf.trim()).is_some();
    ui.data_mut(|d| d.insert_temp(id, buf));
    DateEdit { changed, valid }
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
            small(ui, "Enter a number from 0 to 100.", palette(ui).bad);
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
        small(ui, body, p.muted);
        ui.add_space(SP_SM);
        clicked = ui.button(action).clicked();
    });
    clicked
}

/// A destructive-action dialog. `None` while it stays open, `Some(true)` when
/// confirmed, `Some(false)` when dismissed.
pub fn confirm(ctx: &Context, id: &str, title: &str, body: &str, action: &str) -> Option<bool> {
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique(("confirm", id))).show(ctx, |ui| {
        let p = palette(ui);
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
                answer = Some(true);
            }
            if ui.button("Cancel").clicked() {
                answer = answer.or(Some(false));
            }
        });
    });
    if modal.should_close() {
        answer = answer.or(Some(false));
    }
    answer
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

    row_background(ui, rect, &response, selected, 9.0);
    let painter = ui.painter();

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

/// The fill, selection bar and focus ring of a list or navigation row. Hover and
/// selection fade in and out; returns how selected the row looks, 0 to 1.
fn row_background(
    ui: &Ui,
    rect: egui::Rect,
    response: &egui::Response,
    selected: bool,
    inset: f32,
) -> f32 {
    let p = palette(ui);
    let painter = ui.painter();
    let hover = motion::strength(
        ui.ctx(),
        response.id.with("hover"),
        response.hovered() && !selected,
    );
    let sel = motion::strength(ui.ctx(), response.id.with("selected"), selected);
    if hover > 0.0 {
        painter.rect_filled(rect, RADIUS, p.hover.gamma_multiply(hover));
    }
    if sel > 0.0 {
        painter.rect_filled(rect, RADIUS, p.accent_soft.gamma_multiply(sel));
        let bar = egui::Rect::from_min_size(
            rect.left_top() + vec2(0.0, inset),
            vec2(2.0, rect.height() - 2.0 * inset),
        );
        painter.rect_filled(bar, CornerRadius::same(1), p.accent.gamma_multiply(sel));
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect.shrink(1.0),
            RADIUS,
            Stroke::new(1.0, p.accent),
            egui::StrokeKind::Inside,
        );
    }
    sel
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

    let sel = row_background(ui, rect, &response, selected, 7.0);

    let color = p.muted.lerp_to_gamma(p.text, sel);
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

/// A thin bar that fills to `fraction` (0 to 1), easing when it changes.
/// `salt` tells apart bars that share a screen.
pub fn progress(ui: &mut Ui, salt: impl std::hash::Hash + std::fmt::Debug, fraction: f32) {
    let p = palette(ui);
    let height = 6.0;
    let (track, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let id = ui.scope_id().with(("progress", salt));
    let shown = motion::value(ui.ctx(), id, fraction.clamp(0.0, 1.0));
    if ui.is_rect_visible(track) {
        let radius = CornerRadius::same(3);
        ui.painter().rect_filled(track, radius, p.accent_soft);
        if shown > 0.0 {
            let width = (track.width() * shown).max(height);
            let bar = egui::Rect::from_min_size(track.min, vec2(width, height));
            ui.painter().rect_filled(bar, radius, p.accent);
        }
    }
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

/// Keeps a list's selection on a record that exists, or picks the default one.
pub fn ensure_selected(
    selected: &mut Option<Id>,
    exists: impl Fn(Id) -> bool,
    default: impl FnOnce() -> Option<Id>,
) {
    if selected.is_none_or(|id| !exists(id)) {
        *selected = default();
    }
}

/// What a list's search box asks for.
pub struct Needle(String);

impl Needle {
    pub fn new(search: &str) -> Self {
        Self(search.trim().to_lowercase())
    }

    /// An empty search matches everything.
    pub fn matches(&self, texts: &[&str]) -> bool {
        self.0.is_empty() || texts.iter().any(|t| t.to_lowercase().contains(&self.0))
    }
}

/// A full-width "All …" combo over a list.
pub fn filter_combo<T: Copy + PartialEq>(
    ui: &mut Ui,
    salt: &str,
    all_label: &str,
    filter: &mut Option<T>,
    options: &[(T, &str)],
) {
    let current = options
        .iter()
        .find(|(value, _)| Some(*value) == *filter)
        .map_or(all_label, |(_, label)| *label);
    egui::ComboBox::from_id_salt(salt)
        .selected_text(current)
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            if ui.selectable_label(filter.is_none(), all_label).clicked() {
                *filter = None;
            }
            for (value, label) in options {
                if ui
                    .selectable_label(*filter == Some(*value), *label)
                    .clicked()
                {
                    *filter = Some(*value);
                }
            }
        });
}

#[derive(Clone, Copy)]
pub enum RowAction {
    Open,
    Delete,
}

/// The items of a list row's context menu; copying the name is done here.
pub fn record_menu(
    ui: &mut Ui,
    open_label: &str,
    copy_label: &str,
    name: &str,
    delete_label: &str,
) -> Option<RowAction> {
    let mut action = None;
    if ui.button(open_label).clicked() {
        action = Some(RowAction::Open);
        ui.close();
    }
    if ui.button(copy_label).clicked() {
        ui.ctx().copy_text(name.to_owned());
        ui.close();
    }
    ui.separator();
    if ui.button(delete_label).clicked() {
        action = Some(RowAction::Delete);
        ui.close();
    }
    action
}

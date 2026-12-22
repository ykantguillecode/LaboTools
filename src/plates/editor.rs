//! The well grid, the inspector beside it and the legend.

use std::collections::BTreeSet;

use egui::{
    Align2, Color32, EventFilter, FontId, Id, Key, Modifiers, Rect, RichText, Sense, Stroke,
    StrokeKind, Ui, pos2, vec2,
};

use super::model::{Plate, Pos, WELL_COLOURS, Well, WellEdit, rectangle, row_name, well_name};
use crate::app::UiState;
use crate::theme::{self, SP_MD, SP_SM, SP_XS, T_BODY, T_LABEL};

pub(super) const HEADER: f32 = 24.0;
/// Below this a well cannot hold readable text.
const LABEL_FROM: f32 = 30.0;

/// Selection and inspector contents. Never saved.
#[derive(Default)]
pub struct PlateUi {
    pub(super) plate: Option<u64>,
    pub selected: BTreeSet<Pos>,
    anchor: Pos,
    cursor: Pos,
    draft: Draft,
    /// The selection `draft` was filled from; `None` forces a refill.
    drafted: Option<BTreeSet<Pos>>,
    /// Unapplied input was carried over from an earlier selection.
    carried: bool,
    pub confirm_clear: bool,
}

#[derive(Default)]
struct Draft {
    sample: Field,
    condition: Field,
    replicate: Field,
    colour: Option<u8>,
    number: bool,
}

#[derive(Default)]
struct Field {
    text: String,
    mixed: bool,
    edited: bool,
}

impl Field {
    fn from(mut values: impl Iterator<Item = String>) -> Self {
        let first = values.next().unwrap_or_default();
        let mixed = values.any(|v| v != first);
        Self {
            text: if mixed { String::new() } else { first },
            mixed,
            edited: false,
        }
    }

    /// Emptying a "Mixed" field again means "leave each well as it is".
    fn changed(&mut self) {
        self.edited = !self.mixed || !self.text.is_empty();
    }

    /// Takes over what was typed for an earlier selection.
    fn keep(&mut self, old: Field) {
        if old.edited {
            self.text = old.text;
            self.changed();
        }
    }
}

impl PlateUi {
    pub(super) fn reset(&mut self, plate: u64) {
        *self = Self {
            plate: Some(plate),
            ..Self::default()
        };
    }

    fn select_one(&mut self, pos: Pos) {
        self.anchor = pos;
        self.cursor = pos;
        self.selected = BTreeSet::from([pos]);
    }

    fn extend_to(&mut self, pos: Pos) {
        self.cursor = pos;
        self.selected = rectangle(self.anchor, pos);
    }

    fn toggle(&mut self, pos: Pos) {
        self.anchor = pos;
        self.cursor = pos;
        if !self.selected.remove(&pos) {
            self.selected.insert(pos);
        }
    }

    /// Refills the inspector when the selection has changed.
    fn sync(&mut self, plate: &Plate) {
        if self.drafted.as_ref() == Some(&self.selected) {
            return;
        }
        let wells = || {
            self.selected
                .iter()
                .map(|&pos| plate.well(pos).cloned().unwrap_or_default())
        };
        let mut draft = Draft {
            sample: Field::from(wells().map(|w: Well| w.sample)),
            condition: Field::from(wells().map(|w| w.condition)),
            replicate: Field::from(
                wells().map(|w| w.replicate.map(|n| n.to_string()).unwrap_or_default()),
            ),
            colour: None,
            number: false,
        };
        // Typed but unapplied labels survive a new selection; nothing is
        // written until Apply.
        let old = std::mem::take(&mut self.draft);
        draft.colour = old.colour;
        draft.number = old.number;
        draft.sample.keep(old.sample);
        draft.condition.keep(old.condition);
        draft.replicate.keep(old.replicate);
        self.draft = draft;
        self.carried = self.pending();
        self.drafted = Some(self.selected.clone());
    }

    fn pending(&self) -> bool {
        let d = &self.draft;
        d.sample.edited
            || d.condition.edited
            || d.replicate.edited
            || d.colour.is_some()
            || d.number
    }

    /// Drops the draft and refills it from the wells.
    pub(super) fn refill(&mut self) {
        self.draft = Draft::default();
        self.drafted = None;
        self.carried = false;
    }

    /// The pending edit, or why it cannot be applied. `Ok(None)`: nothing to do.
    fn edit(&self) -> Result<Option<WellEdit>, &'static str> {
        let d = &self.draft;
        let replicate = match (d.replicate.edited && !d.number, d.replicate.text.trim()) {
            (false, _) => None,
            (true, "") => Some(None),
            (true, text) => Some(Some(
                text.parse()
                    .map_err(|_| "Replicate must be a whole number.")?,
            )),
        };
        let edit = WellEdit {
            sample: d.sample.edited.then(|| d.sample.text.clone()),
            condition: d.condition.edited.then(|| d.condition.text.clone()),
            replicate,
            colour: d.colour,
            number: d.number,
        };
        let pending = edit.sample.is_some()
            || edit.condition.is_some()
            || edit.replicate.is_some()
            || edit.colour.is_some()
            || edit.number;
        Ok((pending && !self.selected.is_empty()).then_some(edit))
    }
}

pub(super) fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

pub(super) fn grid(ui: &mut Ui, plate: &mut Plate, st: &mut UiState, dirty: &mut bool) {
    let p = theme::palette(ui);
    let dark = ui.visuals().dark_mode;
    let (rows, cols) = plate.format.size();
    let max = if cols >= 12 { 44.0 } else { 72.0 };
    let cell = ((ui.available_width() - HEADER) / f32::from(cols))
        .floor()
        .clamp(22.0, max);
    let size = vec2(
        HEADER + cell * f32::from(cols),
        HEADER + cell * f32::from(rows),
    );
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    // One tab stop for the whole grid; the wells themselves cannot take focus.
    let grid_id = Id::unique(("plate-grid", plate.id));
    let grid = ui.interact(area, grid_id, Sense::focusable_noninteractive());
    grid.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Grid, true, "Plate map"));
    let focused = grid.has_focus();
    if focused {
        keyboard(ui, grid_id, plate, st, dirty);
    }

    let origin = area.min + vec2(HEADER, HEADER);
    let well_rect = |(r, c): Pos| {
        Rect::from_min_size(
            origin + vec2(f32::from(c) * cell, f32::from(r) * cell),
            vec2(cell, cell),
        )
    };
    let modifiers = ui.input(|i| i.modifiers);
    let ui_state = &mut st.plate;
    let mut take_focus = false;

    let header = |ui: &mut Ui, rect: Rect, text: String, name: String| {
        let response = ui.interact(rect, grid_id.with(&name), Sense::CLICK);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        if response.hovered() {
            ui.painter().rect_filled(rect, theme::RADIUS, p.hover);
        }
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(T_LABEL),
            p.muted,
        );
        response.clicked()
    };
    let mut picked = None;
    let corner = Rect::from_min_size(area.min, vec2(HEADER, HEADER));
    if header(ui, corner, "All".to_owned(), "Select all wells".to_owned()) {
        picked = Some(((0, 0), (rows - 1, cols - 1)));
    }
    for c in 0..cols {
        let rect = Rect::from_min_size(
            pos2(origin.x + f32::from(c) * cell, area.top()),
            vec2(cell, HEADER),
        );
        let text = (c + 1).to_string();
        let name = format!("Column {text}");
        if header(ui, rect, text, name) {
            picked = Some(((0, c), (rows - 1, c)));
        }
    }
    for r in 0..rows {
        let rect = Rect::from_min_size(
            pos2(area.left(), origin.y + f32::from(r) * cell),
            vec2(HEADER, cell),
        );
        let text = row_name(r).to_string();
        let name = format!("Row {text}");
        if header(ui, rect, text, name) {
            picked = Some(((r, 0), (r, cols - 1)));
        }
    }
    if let Some((from, to)) = picked {
        let add = rectangle(from, to);
        if modifiers.command {
            ui_state.selected.extend(add);
        } else {
            ui_state.selected = add;
        }
        ui_state.anchor = from;
        ui_state.cursor = from;
        take_focus = true;
    }

    for pos in plate.format.positions() {
        let rect = well_rect(pos);
        let response = ui.interact(rect, grid_id.with(pos), Sense::CLICK | Sense::DRAG);
        if response.clicked() {
            if modifiers.shift {
                ui_state.extend_to(pos);
            } else if modifiers.command {
                ui_state.toggle(pos);
            } else {
                ui_state.select_one(pos);
            }
            take_focus = true;
        }
        if response.drag_started() {
            ui_state.select_one(pos);
            take_focus = true;
        }
        if response.dragged()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let at = (pointer - origin) / cell;
            let over = (
                at.y.floor().clamp(0.0, f32::from(rows - 1)) as u8,
                at.x.floor().clamp(0.0, f32::from(cols - 1)) as u8,
            );
            ui_state.extend_to(over);
        }

        let well = plate.well(pos);
        let selected = ui_state.selected.contains(&pos);
        let name = format!(
            "Well {}, {}",
            well_name(pos),
            well.map_or_else(|| "empty".to_owned(), Well::describe)
        );
        response
            .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &name));

        let centre = rect.center();
        let radius = cell / 2.0 - 2.0;
        let painter = ui.painter();
        match well {
            Some(well) => {
                painter.circle_filled(centre, radius, theme::well_colour(dark, well.colour));
                if cell >= LABEL_FROM {
                    let text = match well.replicate {
                        Some(n) => n.to_string(),
                        None => well.sample.chars().take(3).collect(),
                    };
                    painter.text(
                        centre,
                        Align2::CENTER_CENTER,
                        text,
                        FontId::proportional(T_LABEL),
                        p.text,
                    );
                }
            }
            None => {
                painter.circle_stroke(centre, radius, Stroke::new(1.0, p.line));
            }
        }
        if selected {
            painter.circle_stroke(centre, radius, Stroke::new(2.0, p.text));
        }
        if focused && ui_state.cursor == pos {
            painter.rect_stroke(
                rect,
                theme::RADIUS,
                Stroke::new(2.0, p.accent),
                StrokeKind::Inside,
            );
        }
        response.on_hover_text(name);
    }

    if take_focus {
        ui.memory_mut(|m| m.request_focus(grid_id));
    }
}

fn keyboard(ui: &mut Ui, grid_id: Id, plate: &mut Plate, st: &mut UiState, dirty: &mut bool) {
    let has_selection = !st.plate.selected.is_empty();
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            grid_id,
            EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                // With nothing to deselect, Esc leaves the grid as usual.
                escape: has_selection,
                ..EventFilter::default()
            },
        );
    });
    let (rows, cols) = plate.format.size();
    let state = &mut st.plate;
    let (r, c) = state.cursor;
    let moves = [
        (Key::ArrowUp, (r.saturating_sub(1), c)),
        (Key::ArrowDown, ((r + 1).min(rows - 1), c)),
        (Key::ArrowLeft, (r, c.saturating_sub(1))),
        (Key::ArrowRight, (r, (c + 1).min(cols - 1))),
        (Key::Home, (r, 0)),
        (Key::End, (r, cols - 1)),
    ];
    let mut label = false;
    let mut clear = false;
    ui.input_mut(|i| {
        for (key, to) in moves {
            // Shift first: a plain pattern also matches the shifted key.
            if i.consume_key(Modifiers::SHIFT, key) {
                state.extend_to(to);
            } else if i.consume_key(Modifiers::NONE, key) {
                state.select_one(to);
            }
        }
        if i.consume_key(Modifiers::COMMAND, Key::A) {
            state.selected = plate.format.positions().collect();
        }
        if i.consume_key(Modifiers::NONE, Key::Space) {
            state.toggle(state.cursor);
        }
        if i.consume_key(Modifiers::NONE, Key::Escape) {
            state.selected.clear();
        }
        label = i.consume_key(Modifiers::NONE, Key::Enter);
        clear = i.consume_key(Modifiers::NONE, Key::Delete)
            || i.consume_key(Modifiers::NONE, Key::Backspace);
    });
    if label {
        if state.selected.is_empty() {
            state.select_one(state.cursor);
        }
        ui.memory_mut(|m| m.request_focus(sample_id()));
    }
    if clear {
        request_clear(plate, state, dirty);
    }
}

fn sample_id() -> Id {
    Id::unique("plate-sample")
}

/// Clears at once for one well; asks first for more, as there is no undo.
fn request_clear(plate: &mut Plate, state: &mut PlateUi, dirty: &mut bool) {
    let assigned = state
        .selected
        .iter()
        .filter(|&&pos| plate.well(pos).is_some())
        .count();
    if assigned > 1 {
        state.confirm_clear = true;
    } else if assigned == 1 {
        plate.clear(&state.selected);
        state.refill();
        *dirty = true;
    }
}

pub(super) fn inspector(ui: &mut Ui, plate: &mut Plate, st: &mut UiState, dirty: &mut bool) {
    let p = theme::palette(ui);
    let state = &mut st.plate;
    state.sync(plate);

    let n = state.selected.len();
    let range = match (state.selected.first(), state.selected.last()) {
        (Some(&a), Some(&b)) if a != b => format!(": {} to {}", well_name(a), well_name(b)),
        (Some(&a), _) => format!(": {}", well_name(a)),
        _ => String::new(),
    };
    ui.label(
        RichText::new(format!("{}{range}", count(n, "well")))
            .font(theme::display(T_BODY))
            .color(p.text),
    );
    if n == 0 {
        theme::caption(ui, "Click or drag over wells to label them.");
    }
    ui.add_space(SP_XS);

    let mut submit = false;
    ui.add_enabled_ui(n > 0, |ui| {
        let number = state.draft.number;
        let draft = &mut state.draft;
        for (label, field, id, enabled) in [
            ("Sample", &mut draft.sample, sample_id(), true),
            (
                "Condition",
                &mut draft.condition,
                Id::unique("plate-condition"),
                true,
            ),
            (
                "Replicate",
                &mut draft.replicate,
                Id::unique("plate-replicate"),
                !number,
            ),
        ] {
            let caption = ui.label(
                RichText::new(label)
                    .size(T_LABEL)
                    .color(theme::palette(ui).muted),
            );
            let response = ui
                .add_enabled(
                    enabled,
                    egui::TextEdit::singleline(&mut field.text)
                        .id(id)
                        .desired_width(f32::INFINITY)
                        .hint_text(if field.mixed { "Mixed" } else { "" }),
                )
                .labelled_by(caption.id);
            if response.changed() {
                field.changed();
            }
            submit |= response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            ui.add_space(SP_XS);
        }
        ui.checkbox(&mut draft.number, "Number replicates 1 to n");
        ui.add_space(SP_SM);

        ui.label(RichText::new("Colour").size(T_LABEL).color(p.muted));
        swatches(ui, &mut draft.colour);
    });
    ui.add_space(SP_MD);

    let edit = state.edit();
    if let Err(problem) = &edit {
        ui.label(RichText::new(*problem).size(T_LABEL).color(p.bad));
    }
    let edit = edit.ok().flatten();
    let apply = ui.add_enabled_ui(edit.is_some(), |ui| {
        theme::primary_button(ui, &format!("Apply to {}", count(n, "well")))
    });
    if let Some(edit) = edit
        && (submit || apply.inner.clicked())
    {
        plate.assign(&state.selected, &edit);
        state.refill();
        *dirty = true;
        if submit {
            let grid = Id::unique(("plate-grid", plate.id));
            ui.memory_mut(|m| m.request_focus(grid));
        }
    }

    if state.carried && state.pending() {
        ui.label(
            RichText::new("Typed labels are not applied yet.")
                .size(T_LABEL)
                .color(p.warn),
        );
        if ui.button("Discard").clicked() {
            state.refill();
        }
    }

    let any = state.selected.iter().any(|&pos| plate.well(pos).is_some());
    if ui
        .add_enabled(any, egui::Button::new("Clear wells"))
        .clicked()
    {
        request_clear(plate, state, dirty);
    }
}

/// "Auto" keeps a known group's colour and gives a new one the next free colour.
fn swatches(ui: &mut Ui, chosen: &mut Option<u8>) {
    let p = theme::palette(ui);
    let dark = ui.visuals().dark_mode;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(SP_XS, SP_XS);
        if ui.selectable_label(chosen.is_none(), "Auto").clicked() {
            *chosen = None;
        }
        for index in 0..WELL_COLOURS {
            let name = theme::WELL_COLOUR_NAMES[usize::from(index)];
            let selected = *chosen == Some(index);
            let (rect, response) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, name)
            });
            ui.painter()
                .circle_filled(rect.center(), 9.0, theme::well_colour(dark, index));
            let ring = if selected {
                Stroke::new(2.0, p.text)
            } else if response.has_focus() || response.hovered() {
                Stroke::new(1.0, p.accent)
            } else {
                Stroke::new(1.0, Color32::TRANSPARENT)
            };
            ui.painter().circle_stroke(rect.center(), 11.0, ring);
            if response.on_hover_text(name).clicked() {
                *chosen = Some(index);
            }
        }
    });
}

pub(super) fn legend(ui: &mut Ui, plate: &Plate, state: &mut PlateUi) {
    let groups = plate.legend();
    if groups.is_empty() {
        return;
    }
    let p = theme::palette(ui);
    let dark = ui.visuals().dark_mode;
    theme::section(ui, "Legend");
    ui.spacing_mut().item_spacing.y = 0.0;
    for group in groups {
        let parts: Vec<&str> = [group.sample, group.condition]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
        let name = if parts.is_empty() {
            "Unlabelled".to_owned()
        } else {
            parts.join(", ")
        };
        let text = format!("{name} ({})", group.wells.len());
        let width = ui.available_width();
        let (rect, response) = ui.allocate_exact_size(vec2(width, 26.0), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &text));
        if response.hovered() || response.has_focus() {
            ui.painter().rect_filled(rect, theme::RADIUS, p.hover);
        }
        let dot = rect.left_center() + vec2(SP_SM + 2.0, 0.0);
        ui.painter()
            .circle_filled(dot, 7.0, theme::well_colour(dark, group.colour));
        let font = FontId::proportional(T_BODY);
        let shown = theme::elide(ui, &text, &font, width - 32.0);
        ui.painter().text(
            rect.left_center() + vec2(28.0, 0.0),
            Align2::LEFT_CENTER,
            shown,
            font,
            p.text,
        );
        if response.clicked() {
            state.selected = group.wells.iter().copied().collect();
            state.anchor = group.wells[0];
            state.cursor = group.wells[0];
        }
    }
    ui.spacing_mut().item_spacing.y = SP_SM;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_then_erasing_a_mixed_field_changes_nothing() {
        let mut field = Field::from(["a".to_owned(), "b".to_owned()].into_iter());
        field.text = "x".to_owned();
        field.changed();
        assert!(field.edited);
        field.text.clear();
        field.changed();
        assert!(!field.edited);
    }
}

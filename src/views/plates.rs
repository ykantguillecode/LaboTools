//! Plate maps: what is in each well, grouped by colour and exportable as a table.

use std::collections::BTreeSet;

use egui::{
    Align2, Color32, EventFilter, FontId, Id, Key, Layout, Margin, Modifiers, Rect, RichText,
    Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};

use crate::actions;
use crate::app::{UiState, View};
use crate::model::{
    Lab, Plate, PlateFormat, Pos, WELL_COLOURS, Well, WellEdit, rectangle, row_name, short_date,
    well_name,
};
use crate::theme::{self, SP_LG, SP_MD, SP_SM, SP_XS, T_BODY, T_LABEL, T_TITLE};

const INSPECTOR_WIDTH: f32 = 220.0;
const HEADER: f32 = 24.0;
/// Below this a well cannot hold readable text.
const LABEL_FROM: f32 = 30.0;

/// Selection and inspector contents. Never saved.
#[derive(Default)]
pub struct PlateUi {
    plate: Option<u64>,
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
    fn reset(&mut self, plate: u64) {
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
    fn refill(&mut self) {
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

fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

pub fn show(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    if st
        .selected_plate
        .is_none_or(|id| lab.plates.iter().all(|p| p.id != id))
    {
        st.selected_plate = lab
            .plates
            .iter()
            .max_by_key(|p| (p.date, p.id))
            .map(|p| p.id);
    }

    list(ui, lab, st, dirty);

    let Some(index) = st
        .selected_plate
        .and_then(|id| lab.plates.iter().position(|p| p.id == id))
    else {
        egui::Frame::NONE
            .inner_margin(Margin::same(SP_LG as i8))
            .show(ui, |ui| {
                if theme::empty_state(
                    ui,
                    "No plates yet",
                    "Lay out samples and conditions well by well, then copy the map as a table.",
                    "New plate",
                ) {
                    actions::new_plate(lab, st);
                    *dirty = true;
                }
            });
        return;
    };

    let id = lab.plates[index].id;
    if st.plate.plate != Some(id) {
        st.plate.reset(id);
    }

    egui::Frame::NONE
        .fill(theme::palette(ui).bg)
        .inner_margin(Margin::symmetric(SP_LG as i8, SP_MD as i8))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| detail(ui, lab, index, st, dirty));
        });

    confirmations(ui, lab, st, dirty);
}

fn list(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let mut new_clicked = false;
    theme::list_panel(ui, "plate-list").show(ui, |ui| {
        let p = theme::palette(ui);
        new_clicked = theme::list_header(ui, "Plates", false);
        theme::search(ui, &mut st.search, "Search plates, samples");
        ui.add_space(SP_SM);

        let needle = st.search.trim().to_lowercase();
        let has = |text: &str| text.to_lowercase().contains(&needle);
        let mut plates: Vec<&Plate> = lab
            .plates
            .iter()
            .filter(|plate| {
                needle.is_empty()
                    || has(&plate.name)
                    || plate
                        .wells
                        .iter()
                        .any(|w| has(&w.sample) || has(&w.condition))
            })
            .collect();
        plates.sort_by_key(|p| std::cmp::Reverse((p.date, p.id)));

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if plates.is_empty() && !lab.plates.is_empty() {
                    theme::caption(ui, "No plate matches this search.");
                }
                for plate in plates {
                    let meta = format!("{} · {}", plate.format.label(), short_date(plate.date));
                    let used = plate.wells.len().to_string();
                    if theme::list_item(
                        ui,
                        ("plate", plate.id),
                        plate.display_name(),
                        &meta,
                        Some((&used, p.muted)),
                        st.selected_plate == Some(plate.id),
                    )
                    .clicked()
                    {
                        st.selected_plate = Some(plate.id);
                    }
                }
            });
    });
    if new_clicked {
        actions::new_plate(lab, st);
        *dirty = true;
    }
}

fn detail(ui: &mut Ui, lab: &mut Lab, index: usize, st: &mut UiState, dirty: &mut bool) {
    header(ui, lab, index, st, dirty);
    properties(ui, lab, index, st, dirty);
    ui.separator();
    ui.add_space(SP_SM);

    let (_, cols) = lab.plates[index].format.size();
    let side = ui.available_width() >= HEADER + f32::from(cols) * 32.0 + SP_LG + INSPECTOR_WIDTH;
    if side {
        ui.horizontal_top(|ui| {
            // SP_SM keeps the floating scroll bar off the inspector.
            let width = ui.available_width() - INSPECTOR_WIDTH - SP_LG - SP_SM;
            ui.vertical(|ui| {
                ui.set_width(width);
                map(ui, lab, index, st, dirty);
            });
            ui.add_space(SP_LG - ui.spacing().item_spacing.x);
            ui.vertical(|ui| {
                ui.set_width(INSPECTOR_WIDTH);
                inspector(ui, &mut lab.plates[index], st, dirty);
            });
        });
    } else {
        map(ui, lab, index, st, dirty);
        ui.add_space(SP_LG);
        ui.set_max_width(ui.available_width().min(360.0));
        inspector(ui, &mut lab.plates[index], st, dirty);
    }
}

fn header(ui: &mut Ui, lab: &mut Lab, index: usize, st: &mut UiState, dirty: &mut bool) {
    let id = lab.plates[index].id;
    let mut duplicate = false;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            ui.menu_button("More", |ui| {
                if ui.button("Delete plate").clicked() {
                    st.confirm_plate = Some(id);
                    ui.close();
                }
            });
            duplicate = ui.button("Duplicate").clicked();
            ui.menu_button("Copy", |ui| {
                let plate = &lab.plates[index];
                let wells = plate.format.positions().count();
                for (label, kind) in [("Copy as TSV", "TSV"), ("Copy as CSV", "CSV")] {
                    if ui.button(label).clicked() {
                        ui.ctx().copy_text(if kind == "TSV" {
                            plate.to_tsv()
                        } else {
                            plate.to_csv()
                        });
                        st.notify(format!("{wells} wells copied as {kind}"));
                        ui.close();
                    }
                }
            });
            let title = ui.add(
                egui::TextEdit::singleline(&mut lab.plates[index].name)
                    .font(theme::display(T_TITLE))
                    .frame(egui::Frame::NONE)
                    .desired_width(ui.available_width())
                    .hint_text("Plate name"),
            );
            if title.changed() {
                *dirty = true;
            }
            if st.focus_title == Some(id) {
                title.request_focus();
                st.focus_title = None;
            }
        });
    });
    if duplicate {
        let new_id = lab.new_id();
        let copy = lab.plates[index].duplicate(new_id);
        lab.plates.push(copy);
        st.selected_plate = Some(new_id);
        st.search.clear();
        *dirty = true;
    }
    ui.add_space(SP_XS);
}

fn properties(ui: &mut Ui, lab: &mut Lab, index: usize, st: &mut UiState, dirty: &mut bool) {
    let notes: Vec<(u64, String)> = {
        let mut notes: Vec<_> = lab.notebook.iter().collect();
        notes.sort_by_key(|n| std::cmp::Reverse((n.date, n.created)));
        notes
            .iter()
            .map(|n| (n.id, n.display_title().to_owned()))
            .collect()
    };
    let plate = &mut lab.plates[index];
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(96.0);
            theme::field(ui, "Format", |ui| {
                let mut chosen = plate.format;
                egui::ComboBox::from_id_salt(("plate-format", plate.id))
                    .selected_text(plate.format.label())
                    .width(96.0)
                    .show_ui(ui, |ui| {
                        for format in PlateFormat::ALL {
                            let choice =
                                egui::Button::selectable(format == plate.format, format.label());
                            if ui
                                .add_enabled(plate.fits(format), choice)
                                .on_disabled_hover_text("Clear wells outside the new format first")
                                .clicked()
                            {
                                chosen = format;
                            }
                        }
                    });
                if chosen != plate.format {
                    plate.format = chosen;
                    st.plate.reset(plate.id);
                    *dirty = true;
                }
            });
        });
        ui.vertical(|ui| {
            ui.set_width(180.0);
            if theme::date_required(ui, ("plate-date", plate.id), "Date", &mut plate.date) {
                *dirty = true;
            }
        });
        ui.vertical(|ui| {
            let width = ui.available_width().min(260.0);
            ui.set_width(width);
            theme::field(ui, "Notebook entry", |ui| {
                let current = plate
                    .note_id
                    .and_then(|id| notes.iter().find(|n| n.0 == id))
                    .map_or("None", |n| n.1.as_str());
                let before = plate.note_id;
                egui::ComboBox::from_id_salt(("plate-note", plate.id))
                    .selected_text(current)
                    .width(width)
                    .truncate()
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut plate.note_id, None, "None");
                        for (id, title) in &notes {
                            ui.selectable_value(&mut plate.note_id, Some(*id), title);
                        }
                    });
                if before != plate.note_id {
                    *dirty = true;
                }
                if plate.note_id.is_some() && ui.link("Open entry").clicked() {
                    st.view = View::Notebook;
                    st.selected_note = plate.note_id;
                    st.search.clear();
                    st.note_status = None;
                }
            });
        });
    });
}

/// The well grid and, under it, the legend and the plate's notes.
fn map(ui: &mut Ui, lab: &mut Lab, index: usize, st: &mut UiState, dirty: &mut bool) {
    let plate = &mut lab.plates[index];
    grid(ui, plate, st, dirty);
    legend(ui, plate, &mut st.plate);
    ui.add_space(SP_MD);
    if theme::multiline(ui, "Plate notes", &mut plate.notes, 2) {
        *dirty = true;
    }
}

fn grid(ui: &mut Ui, plate: &mut Plate, st: &mut UiState, dirty: &mut bool) {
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

fn inspector(ui: &mut Ui, plate: &mut Plate, st: &mut UiState, dirty: &mut bool) {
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

fn legend(ui: &mut Ui, plate: &Plate, state: &mut PlateUi) {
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

fn confirmations(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    if let Some(id) = st.confirm_plate {
        let mut open = true;
        if theme::confirm(
            ui.ctx(),
            "delete-plate",
            &mut open,
            "Delete this plate?",
            "The plate map and its notes will be removed. This cannot be undone.",
            "Delete plate",
        ) {
            lab.plates.retain(|p| p.id != id);
            st.selected_plate = None;
            *dirty = true;
        }
        if !open {
            st.confirm_plate = None;
        }
    }
    if st.plate.confirm_clear {
        let mut open = true;
        let wells = st.plate.selected.len();
        if theme::confirm(
            ui.ctx(),
            "clear-wells",
            &mut open,
            "Clear these wells?",
            &format!(
                "The labels in {} will be removed. This cannot be undone.",
                count(wells, "selected well")
            ),
            "Clear wells",
        ) && let Some(plate) = lab
            .plates
            .iter_mut()
            .find(|p| Some(p.id) == st.selected_plate)
        {
            plate.clear(&st.plate.selected);
            st.plate.refill();
            *dirty = true;
        }
        st.plate.confirm_clear = open;
    }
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

//! The blot's setup: links, gel and loading parameters, and lanes.

use egui::{Response, RichText, Ui};

use super::State;
use super::calc;
use super::model::{Blot, Lane};
use crate::lab::Id;
use crate::theme::{self, SP_SM, SP_XS};
use crate::ui_state::UiState;
use crate::widgets;

/// A label for a control that has no caption of its own (a cell in a table).
/// Spans no space; it only names the control for assistive tools and tests.
pub(super) fn tag(ui: &mut Ui, name: &str) -> egui::Id {
    let rect = egui::Rect::from_min_size(ui.cursor().min, egui::Vec2::ZERO);
    let response = ui.interact(
        rect,
        ui.scope_id().with(("tag", name)),
        egui::Sense::hover(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, name));
    response.id
}

/// A control under a caption that names it. True when it changed.
pub(super) fn field(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> Response) -> bool {
    let caption = widgets::small(ui, label, theme::palette(ui).muted);
    let changed = add(ui).labelled_by(caption.id).changed();
    ui.add_space(SP_SM);
    changed
}

pub(super) fn text_field(ui: &mut Ui, label: &str, value: &mut String) -> bool {
    field(ui, label, |ui| {
        ui.add(
            egui::TextEdit::singleline(value)
                .desired_width(f32::INFINITY)
                .hint_text("—"),
        )
    })
}

pub(super) fn number(
    ui: &mut Ui,
    label: &str,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    suffix: &str,
) -> bool {
    field(ui, label, |ui| {
        ui.add(
            egui::DragValue::new(value)
                .range(range)
                .speed(0.5)
                .max_decimals(2)
                .suffix(suffix.to_owned()),
        )
    })
}

/// "12.5 µL" below a millilitre, "1.25 mL" above.
pub(super) fn volume(ml: f64) -> String {
    if ml < 1.0 {
        format!("{:.1} µL", ml * 1000.0)
    } else {
        format!("{ml:.2} mL")
    }
}

pub(super) fn notices(ui: &mut Ui, messages: &[String]) {
    let p = theme::palette(ui);
    for message in messages {
        ui.label(RichText::new(message).color(p.warn));
    }
}

pub(super) fn links(
    ui: &mut Ui,
    blot: &mut Blot,
    notes: &[(Id, String)],
    st: &mut UiState,
    dirty: &mut bool,
) {
    ui.add_space(SP_SM);
    *dirty |= widgets::pair(
        ui,
        |ui| widgets::date_required(ui, ("blot-date", blot.id), "Date", &mut blot.date),
        |ui| {
            let mut changed = false;
            widgets::field(ui, "Notebook entry", |ui| {
                let current = blot
                    .note_id
                    .and_then(|id| notes.iter().find(|n| n.0 == id))
                    .map_or("None", |n| n.1.as_str());
                egui::ComboBox::from_id_salt(("blot-note", blot.id))
                    .selected_text(current)
                    .width(ui.available_width().max(120.0))
                    .truncate()
                    .show_ui(ui, |ui| {
                        changed |= ui
                            .selectable_value(&mut blot.note_id, None, "None")
                            .changed();
                        for (id, title) in notes {
                            changed |= ui
                                .selectable_value(&mut blot.note_id, Some(*id), title)
                                .changed();
                        }
                    });
                if let Some(note) = blot.note_id
                    && ui.link("Open entry").clicked()
                {
                    super::open_note(st, note);
                }
            });
            changed
        },
    );
}

pub(super) fn parameters(ui: &mut Ui, blot: &mut Blot, st: &mut State, dirty: &mut bool) {
    widgets::section(ui, "Gel and loading");
    *dirty |= widgets::pair(
        ui,
        |ui| number(ui, "Gel", &mut blot.gel_percent, 1.0..=30.0, " %"),
        |ui| {
            number(
                ui,
                "Protein per lane",
                &mut blot.load_ug,
                0.0..=1000.0,
                " µg",
            )
        },
    );
    *dirty |= widgets::pair(
        ui,
        |ui| number(ui, "Well volume", &mut blot.well_ul, 0.0..=1000.0, " µL"),
        |ui| number(ui, "Loading buffer", &mut blot.buffer_x, 0.0..=20.0, " ×"),
    );
    *dirty |= text_field(ui, "Control sample", &mut blot.control);

    let smallest = blot
        .probes
        .iter()
        .map(|p| p.kda)
        .filter(|k| *k > 0.0)
        .fold(f64::INFINITY, f64::min);
    if smallest.is_finite() {
        let suggested = calc::suggested_gel_percent(smallest);
        ui.horizontal(|ui| {
            widgets::caption(
                ui,
                &format!("Suggested for the smallest target ({smallest} kDa): {suggested} %"),
            );
            if (blot.gel_percent - suggested).abs() > f64::EPSILON && ui.button("Use it").clicked()
            {
                blot.gel_percent = suggested;
                *dirty = true;
            }
        });
    }

    ui.add_space(SP_SM);
    egui::CollapsingHeader::new("Gel recipe")
        .id_salt(("gel-recipe", blot.id))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                number(ui, "Resolving", &mut st.resolving_ml, 0.5..=100.0, " mL");
                number(ui, "Stacking", &mut st.stacking_ml, 0.5..=50.0, " mL");
            });
            match calc::gel_recipe(blot.gel_percent, st.resolving_ml, st.stacking_ml) {
                Ok(recipe) => {
                    for (title, parts) in [
                        (format!("Resolving {} %", recipe.percent), &recipe.resolving),
                        ("Stacking 5 %".to_owned(), &recipe.stacking),
                    ] {
                        widgets::caption(ui, &title);
                        egui::Grid::new(("recipe", blot.id, title.clone()))
                            .num_columns(2)
                            .show(ui, |ui| {
                                for (name, ml) in parts {
                                    ui.label(*name);
                                    ui.label(volume(*ml));
                                    ui.end_row();
                                }
                            });
                        ui.add_space(SP_XS);
                    }
                }
                Err(e) => {
                    ui.colored_label(theme::palette(ui).bad, e);
                }
            }
        });
}

pub(super) fn lanes(ui: &mut Ui, blot: &mut Blot, dirty: &mut bool) {
    widgets::section(ui, "Lanes");
    if blot.lanes.is_empty() {
        widgets::caption(ui, "Add a lane for each sample, and one for the ladder.");
    }
    let loads = calc::blot_loads(blot);
    let p = theme::palette(ui);
    let mut remove = None;
    for (i, (lane, load)) in blot.lanes.iter_mut().zip(&loads).enumerate() {
        let n = i + 1;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{n}")).color(p.muted));
            let tag_id = tag(ui, &format!("Lane {n} sample"));
            *dirty |= ui
                .add(
                    egui::TextEdit::singleline(&mut lane.sample)
                        .desired_width(110.0)
                        .hint_text(if lane.ladder { "Ladder" } else { "Sample" }),
                )
                .labelled_by(tag_id)
                .changed();
            if !lane.ladder {
                let tag_id = tag(ui, &format!("Lane {n} condition"));
                *dirty |= ui
                    .add(
                        egui::TextEdit::singleline(&mut lane.condition)
                            .desired_width(110.0)
                            .hint_text("Condition"),
                    )
                    .labelled_by(tag_id)
                    .changed();
                let tag_id = tag(ui, &format!("Lane {n} concentration"));
                *dirty |= ui
                    .add(
                        egui::DragValue::new(&mut lane.ug_per_ul)
                            .range(0.0..=1000.0)
                            .speed(0.1)
                            .max_decimals(2)
                            .suffix(" µg/µL"),
                    )
                    .labelled_by(tag_id)
                    .changed();
            }
            *dirty |= ui.checkbox(&mut lane.ladder, "Ladder").changed();
            if ui.button("Remove lane").clicked() {
                remove = Some(i);
            }
        });
        match load {
            Some(Ok(l)) => widgets::caption(
                ui,
                &format!(
                    "Lane {n}: sample {:.1} µL, buffer {:.1} µL, water {:.1} µL",
                    l.sample_ul, l.buffer_ul, l.water_ul
                ),
            ),
            Some(Err(e)) => {
                ui.label(RichText::new(format!("Lane {n}: {e}")).color(p.bad));
            }
            None => {}
        }
        ui.add_space(SP_XS);
    }
    if let Some(i) = remove {
        blot.lanes.remove(i);
        *dirty = true;
    }
    ui.horizontal(|ui| {
        if ui.button("Add lane").clicked() {
            let ug_per_ul = blot
                .lanes
                .iter()
                .rev()
                .find(|l| !l.ladder)
                .map_or(2.0, |l| l.ug_per_ul);
            blot.lanes.push(Lane {
                ug_per_ul,
                ..Lane::default()
            });
            *dirty = true;
        }
        if ui.button("Add ladder").clicked() {
            blot.lanes.push(Lane {
                sample: "Ladder".to_owned(),
                ladder: true,
                ..Lane::default()
            });
            *dirty = true;
        }
    });
}

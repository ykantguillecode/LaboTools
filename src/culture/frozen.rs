//! Frozen vials: list rows, detail and the thaw dialog.

use egui::{RichText, Ui};

use super::ThawDraft;
use super::model::{FreezeBatch, Thaw};
use crate::actions;
use crate::app::{CultureTab, UiState};
use crate::format::today;
use crate::lab::Lab;
use crate::theme::{self, SP_LG, SP_SM, SP_XS, T_SECTION, Tone};

fn line_name(batch: &FreezeBatch) -> &str {
    if batch.line.trim().is_empty() {
        "Unnamed line"
    } else {
        &batch.line
    }
}

fn left_of(batch: &FreezeBatch) -> String {
    format!("{} of {} left", batch.remaining(), batch.vials)
}

pub(super) fn batch_rows(ui: &mut Ui, lab: &Lab, st: &mut UiState) {
    let needle = st.search.trim().to_lowercase();
    let mut batches: Vec<&FreezeBatch> = lab
        .freezes
        .iter()
        .filter(|b| {
            needle.is_empty()
                || b.line.to_lowercase().contains(&needle)
                || b.location.to_lowercase().contains(&needle)
        })
        .collect();
    batches.sort_by_key(|b| std::cmp::Reverse((b.frozen, b.id)));

    if batches.is_empty() {
        theme::caption(
            ui,
            if lab.freezes.is_empty() {
                "No vials logged yet."
            } else {
                "No batch matches this search."
            },
        );
    }
    for batch in batches {
        let p = theme::palette(ui);
        let meta = format!("P{} · {}", batch.passage, batch.location);
        let tone = if batch.remaining() == 0 {
            Tone::Warn
        } else {
            Tone::Neutral
        };
        if theme::list_item(
            ui,
            ("freeze", batch.id),
            line_name(batch),
            &meta,
            Some((&left_of(batch), theme::tone_fg(&p, tone))),
            st.selected_freeze == Some(batch.id),
        )
        .clicked()
        {
            st.selected_freeze = Some(batch.id);
        }
    }
}

pub(super) fn batch(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let Some(index) = st
        .selected_freeze
        .and_then(|id| lab.freezes.iter().position(|b| b.id == id))
    else {
        theme::detail(ui, |ui| {
            if theme::empty_state(
                ui,
                "No frozen vials yet",
                "Log each batch you freeze, then record every vial you thaw.",
                "Log frozen vials",
            ) {
                actions::new_freeze(lab, st, None);
                *dirty = true;
            }
        });
        return;
    };

    let source = lab.freezes[index]
        .culture_id
        .and_then(|id| lab.cultures.iter().find(|c| c.id == id))
        .map(|c| (c.id, c.display_name().to_owned()));
    theme::detail(ui, |ui| {
        let batch = &mut lab.freezes[index];
        let focus = st.focus_title == Some(batch.id);
        if focus {
            st.focus_title = None;
        }

        let mut line = std::mem::take(&mut batch.line);
        *dirty |= theme::record_header(ui, &mut line, "Cell line", focus, |ui| {
            if theme::more_menu(ui, "Delete batch") {
                st.confirm_freeze = Some(batch.id);
            }
            let thaw = theme::primary(ui, "Thaw");
            if ui
                .add_enabled(batch.remaining() > 0, thaw)
                .on_disabled_hover_text("No vials left")
                .clicked()
            {
                st.thaw = Some(ThawDraft {
                    batch: batch.id,
                    date: today(),
                    vials: 1,
                    viability: None,
                    note: String::new(),
                });
            }
        });
        batch.line = line;

        theme::meta(
            ui,
            &[(
                left_of(batch),
                if batch.remaining() == 0 {
                    Tone::Warn
                } else {
                    Tone::Neutral
                },
            )],
        );
        if let Some((id, name)) = &source
            && ui.link(format!("From culture {name}")).clicked()
        {
            st.selected_culture = Some(*id);
            st.culture_tab = CultureTab::Growing;
            st.search.clear();
        }

        theme::section(ui, "Batch");
        theme::pair(ui, |cols| {
            let last = cols.len() - 1;
            theme::field(&mut cols[0], "Passage", |ui| {
                *dirty |= ui.add(egui::DragValue::new(&mut batch.passage)).changed();
            });
            *dirty |= theme::date_required(
                &mut cols[last],
                ("freeze-date", batch.id),
                "Frozen on",
                &mut batch.frozen,
            );
        });
        theme::pair(ui, |cols| {
            let last = cols.len() - 1;
            theme::field(&mut cols[0], "Vials frozen", |ui| {
                let mut vials = batch.vials;
                let range = batch.thawed()..=u32::MAX;
                if ui
                    .add(egui::DragValue::new(&mut vials).range(range).speed(0.1))
                    .changed()
                {
                    batch.set_vials(vials);
                    *dirty = true;
                }
            });
            *dirty |= theme::text(&mut cols[last], "Location", &mut batch.location);
        });
        *dirty |= theme::percent_input(
            ui,
            ("freeze-viability", batch.id),
            "Viability at freezing, %",
            &mut batch.viability,
        );

        theme::section(ui, "Thaws");
        if batch.thaws.is_empty() {
            theme::caption(ui, "No vial has been thawed from this batch.");
        }
        for (i, thaw) in batch.thaws.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = SP_LG;
                ui.monospace(thaw.date.format("%Y-%m-%d").to_string());
                ui.label(format!(
                    "{} vial{}",
                    thaw.vials,
                    if thaw.vials == 1 { "" } else { "s" }
                ));
                if let Some(v) = thaw.viability {
                    ui.label(format!("{v}% viable"));
                }
                if !thaw.note.is_empty() {
                    theme::caption(ui, &thaw.note);
                }
                if ui.button("Remove thaw").clicked() {
                    st.confirm_thaw = Some((batch.id, i));
                }
            });
        }
        theme::section(ui, "Notes");
        *dirty |= theme::multiline(ui, "Freezing medium, observations", &mut batch.notes, 4);
    });
}

pub(super) fn thaw_modal(
    ui: &mut Ui,
    lab: &mut Lab,
    st: &mut UiState,
    dirty: &mut bool,
    mut draft: ThawDraft,
) {
    let Some(batch) = lab.freezes.iter_mut().find(|b| b.id == draft.batch) else {
        st.thaw = None;
        return;
    };
    let mut confirmed = false;
    let mut cancelled = false;
    let modal = egui::Modal::new(egui::Id::unique("thaw-modal")).show(ui.ctx(), |ui| {
        ui.set_width(320.0);
        ui.label(RichText::new("Thaw vials").font(theme::display(T_SECTION)));
        theme::caption(ui, &format!("{}: {}", line_name(batch), left_of(batch)));
        ui.add_space(SP_SM);
        let salt = ("thaw-date", batch.id, batch.thaws.len());
        theme::date_required(ui, salt, "Date", &mut draft.date);
        let dated = theme::date_is_valid(ui, salt);
        theme::field(ui, "Vials", |ui| {
            ui.add(
                egui::DragValue::new(&mut draft.vials)
                    .range(1..=batch.remaining())
                    .speed(0.1),
            );
        });
        theme::percent_input(
            ui,
            ("thaw-viability", batch.id, batch.thaws.len()),
            "Viability, %",
            &mut draft.viability,
        );
        theme::text(ui, "Note", &mut draft.note);
        ui.add_space(SP_XS);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let record = theme::primary(ui, "Record thaw");
            confirmed = ui.add_enabled(dated, record).clicked();
            cancelled = ui.button("Cancel").clicked();
        });
    });

    if confirmed {
        let thawed = batch.thaw(Thaw {
            date: draft.date,
            vials: draft.vials,
            viability: draft.viability,
            note: draft.note.trim().to_owned(),
        });
        if thawed {
            st.notify(format!("{}: {}", line_name(batch), left_of(batch)));
            *dirty = true;
        }
        st.thaw = None;
    } else if cancelled || modal.should_close() {
        st.thaw = None;
    } else {
        st.thaw = Some(draft);
    }
}

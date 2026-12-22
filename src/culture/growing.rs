//! Lines in culture: list rows, detail and the passage dialog.

use chrono::Local;
use egui::{RichText, Ui};

use super::PassageDraft;
use super::model::{Culture, CultureStatus};
use crate::actions;
use crate::app::UiState;
use crate::format::today;
use crate::lab::Lab;
use crate::notebook::model::{Note, NoteStatus};
use crate::theme::{self, SP_SM, SP_XS, T_LABEL, T_SECTION, Tone};

fn status_tone(status: CultureStatus) -> Tone {
    match status {
        CultureStatus::Growing => Tone::Ok,
        CultureStatus::ReadyToSplit => Tone::Warn,
        CultureStatus::Starved => Tone::Warn,
        CultureStatus::Frozen => Tone::Neutral,
        CultureStatus::Contaminated => Tone::Bad,
    }
}

/// The lines in culture. True when the empty state asks for a new one.
pub(super) fn culture_rows(ui: &mut Ui, lab: &Lab, st: &mut UiState) -> bool {
    let needle = st.search.trim().to_lowercase();
    let mut cultures: Vec<&Culture> = lab
        .cultures
        .iter()
        .filter(|c| {
            needle.is_empty()
                || c.line.to_lowercase().contains(&needle)
                || c.medium.to_lowercase().contains(&needle)
                || c.vessel.to_lowercase().contains(&needle)
        })
        .collect();
    cultures.sort_by_key(|c| c.line.to_lowercase());

    if cultures.is_empty() {
        if lab.cultures.is_empty() {
            return theme::empty_state(
                ui,
                "No cell lines yet",
                "Track passage number, confluency, medium and the last feed for each line.",
                "Add a cell line",
            );
        }
        theme::caption(ui, "No line matches this search.");
        return false;
    }
    for culture in cultures {
        let p = theme::palette(ui);
        let tone = if culture.needs_passage() {
            Tone::Warn
        } else {
            status_tone(culture.status)
        };
        let confluency = format!("{}%", culture.confluency);
        let meta = format!("{} · P{}", culture.vessel, culture.passage);
        let response = theme::list_item(
            ui,
            ("culture", culture.id),
            culture.display_name(),
            &meta,
            Some((&confluency, theme::tone_fg(&p, tone))),
            st.selected_culture == Some(culture.id),
        );
        if response.clicked() {
            st.selected_culture = Some(culture.id);
        }
        response.context_menu(|ui| {
            ui.set_min_width(190.0);
            if ui.button("Open line").clicked() {
                st.selected_culture = Some(culture.id);
                ui.close();
            }
            if ui.button("Record passage").clicked() {
                st.passage = Some(passage_draft(culture));
                ui.close();
            }
            if ui.button("Copy line name").clicked() {
                ui.ctx().copy_text(culture.display_name().to_owned());
                ui.close();
            }
            ui.separator();
            if ui.button("Remove line").clicked() {
                st.confirm_culture = Some(culture.id);
                ui.close();
            }
        });
    }
    false
}

fn passage_draft(culture: &Culture) -> PassageDraft {
    PassageDraft {
        culture: culture.id,
        ratio: 4,
        vessel: culture.vessel.clone(),
        note: String::new(),
    }
}

pub(super) fn culture(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let Some(index) = st
        .selected_culture
        .and_then(|id| lab.cultures.iter().position(|c| c.id == id))
    else {
        theme::detail(ui, |ui| {
            if theme::empty_state(
                ui,
                "No cell line selected",
                "Choose a line from the list, or add the one you keep in culture.",
                "Add a cell line",
            ) {
                actions::new_culture(lab, st);
                *dirty = true;
            }
        });
        return;
    };

    let mut freeze = false;
    theme::detail(ui, |ui| {
        let culture = &mut lab.cultures[index];
        let focus = st.focus_title == Some(culture.id);
        if focus {
            st.focus_title = None;
        }

        let mut line = std::mem::take(&mut culture.line);
        *dirty |= theme::record_header(ui, &mut line, "Cell line", focus, |ui| {
            if theme::more_menu(ui, "Remove line") {
                st.confirm_culture = Some(culture.id);
            }
            freeze = ui.button("Freeze vials").clicked();
            if theme::primary_button(ui, "Record passage").clicked() {
                st.passage = Some(passage_draft(culture));
            }
        });
        culture.line = line;

        let mut facts = vec![
            (
                culture.status.label().to_owned(),
                status_tone(culture.status),
            ),
            (format!("Passage {}", culture.passage), Tone::Neutral),
        ];
        if culture.needs_passage() {
            facts.push(("Passage due".to_owned(), Tone::Warn));
        }
        if let Some(date) = culture.mycoplasma {
            let days = (today() - date).num_days().max(0);
            facts.push((
                format!("Mycoplasma {days} d ago"),
                if days > 60 { Tone::Warn } else { Tone::Neutral },
            ));
        }
        theme::meta(ui, &facts);

        theme::section(ui, "Conditions");
        theme::pair(ui, |cols| {
            let last = cols.len() - 1;
            *dirty |= theme::text(&mut cols[0], "Medium", &mut culture.medium);
            *dirty |= theme::text(&mut cols[last], "Supplements", &mut culture.supplement);
        });
        theme::pair(ui, |cols| {
            let last = cols.len() - 1;
            *dirty |= theme::text(&mut cols[0], "Vessel", &mut culture.vessel);
            *dirty |= theme::text(&mut cols[last], "Incubator", &mut culture.incubator);
        });
        theme::pair(ui, |cols| {
            let last = cols.len() - 1;
            *dirty |= theme::text(&mut cols[0], "Origin", &mut culture.origin);
            *dirty |= theme::combo(
                &mut cols[last],
                "Status",
                ("culture-status", culture.id),
                &mut culture.status,
                &CultureStatus::ALL.map(|s| (s, s.label())),
            );
        });

        theme::section(ui, "Schedule and checks");
        theme::field(ui, "Confluency (passage is flagged from 85%)", |ui| {
            let line = theme::palette(ui).line;
            ui.scope(|ui| {
                ui.spacing_mut().slider_width = 240.0_f32.min(ui.available_width() - 60.0);
                ui.visuals_mut().widgets.inactive.bg_fill = line;
                *dirty |= ui
                    .add(egui::Slider::new(&mut culture.confluency, 0..=100).suffix("%"))
                    .changed();
            });
        });
        theme::pair(ui, |cols| {
            let last = cols.len() - 1;
            *dirty |= theme::date_required(
                &mut cols[0],
                ("culture-split", culture.id),
                "Last passage",
                &mut culture.last_split,
            );
            *dirty |= theme::date_required(
                &mut cols[last],
                ("culture-feed", culture.id),
                "Last fed",
                &mut culture.last_feed,
            );
        });
        theme::pair(ui, |cols| {
            *dirty |= theme::date_input(
                &mut cols[0],
                ("culture-mycoplasma", culture.id),
                "Mycoplasma test",
                &mut culture.mycoplasma,
            );
        });

        theme::section(ui, "Notes");
        *dirty |= theme::multiline(
            ui,
            "Passages are also written to the notebook",
            &mut culture.notes,
            5,
        );
    });
    if freeze {
        actions::new_freeze(lab, st, st.selected_culture);
        *dirty = true;
    }
}

pub(super) fn passage_modal(
    ui: &mut egui::Ui,
    lab: &mut Lab,
    st: &mut UiState,
    dirty: &mut bool,
    mut draft: PassageDraft,
) {
    let p = theme::palette(ui);
    let mut confirmed = false;
    let mut cancelled = false;

    let modal = egui::Modal::new(egui::Id::unique("passage-modal")).show(ui.ctx(), |ui| {
        ui.set_max_width(420.0);
        ui.label(RichText::new("Record a passage").font(theme::display(T_SECTION)));
        ui.add_space(SP_XS);
        let line = lab
            .cultures
            .iter()
            .find(|c| c.id == draft.culture)
            .map(|c| c.display_name().to_owned())
            .unwrap_or_else(|| "Cell line".to_owned());
        ui.label(
            RichText::new(format!(
                "{} moves to the next passage and a matching entry is added to the notebook.",
                line
            ))
            .size(T_LABEL)
            .color(p.muted),
        );
        ui.add_space(SP_SM);

        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(160.0);
                let ratios: Vec<(u32, String)> = [2u32, 3, 4, 5, 10]
                    .into_iter()
                    .map(|n| (n, format!("1:{n}")))
                    .collect();
                let options: Vec<(u32, &str)> = ratios
                    .iter()
                    .map(|(n, label)| (*n, label.as_str()))
                    .collect();
                theme::combo(
                    ui,
                    "Split ratio",
                    "passage-ratio",
                    &mut draft.ratio,
                    &options,
                );
            });
            ui.add_space(SP_SM);
            ui.vertical(|ui| {
                ui.set_width(200.0);
                theme::text(ui, "New vessel", &mut draft.vessel);
            });
        });
        theme::multiline(ui, "Observation", &mut draft.note, 3);

        ui.add_space(SP_SM);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            confirmed = theme::primary_button(ui, "Record passage").clicked();
            cancelled = ui.button("Cancel").clicked();
        });
    });
    if modal.should_close() {
        cancelled = true;
    }

    if confirmed {
        let note_id = lab.new_id();
        let passage_protocol = lab
            .protocols
            .iter()
            .find(|p| p.name.to_lowercase().contains("passage"))
            .map(|p| p.id);
        let mut line_name = String::new();
        let mut new_passage = 0;

        if let Some(culture) = lab.cultures.iter_mut().find(|c| c.id == draft.culture) {
            culture.passage = culture.passage.saturating_add(1);
            culture.last_split = today();
            culture.confluency = 25;
            culture.status = CultureStatus::Growing;
            if !draft.vessel.trim().is_empty() {
                culture.vessel = draft.vessel.trim().to_owned();
            }
            line_name = culture.line.clone();
            new_passage = culture.passage;
        }

        let body = format!(
            "Split 1:{} into {}.{}",
            draft.ratio,
            if draft.vessel.trim().is_empty() {
                "the same vessel"
            } else {
                draft.vessel.as_str()
            },
            if draft.note.trim().is_empty() {
                String::new()
            } else {
                format!("\n\n{}", draft.note.trim())
            }
        );
        lab.notebook.push(Note {
            id: note_id,
            created: Local::now(),
            date: today(),
            title: format!("Passaged {} — P{}", line_name, new_passage),
            body,
            tags: "cell culture".to_owned(),
            status: NoteStatus::Completed,
            experiment: String::new(),
            protocol_id: passage_protocol,
        });

        st.passage = None;
        st.notify(format!("Passage P{new_passage} recorded in the notebook"));
        *dirty = true;
    } else if cancelled {
        st.passage = None;
    }
}

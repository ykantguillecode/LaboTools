//! Cell culture: passage, confluency, feeding and the frozen vial log.

use chrono::{Local, NaiveDate};
use egui::{RichText, Ui};

use crate::actions;
use crate::app::{CultureTab, UiState};
use crate::model::{Culture, CultureStatus, FreezeBatch, Lab, Note, NoteStatus, Thaw, today};
use crate::theme::{self, SP_LG, SP_SM, SP_XS, T_LABEL, T_SECTION, Tone};

#[derive(Clone, Debug)]
pub struct PassageDraft {
    pub culture: u64,
    pub ratio: u32,
    pub vessel: String,
    pub note: String,
}

#[derive(Clone, Debug)]
pub struct ThawDraft {
    pub batch: u64,
    pub date: NaiveDate,
    pub vials: u32,
    pub viability: Option<f32>,
    pub note: String,
}

fn status_tone(status: CultureStatus) -> Tone {
    match status {
        CultureStatus::Growing => Tone::Ok,
        CultureStatus::ReadyToSplit => Tone::Warn,
        CultureStatus::Starved => Tone::Warn,
        CultureStatus::Frozen => Tone::Neutral,
        CultureStatus::Contaminated => Tone::Bad,
    }
}

pub fn show(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    if st
        .selected_culture
        .is_none_or(|id| lab.cultures.iter().all(|c| c.id != id))
    {
        st.selected_culture = lab.cultures.first().map(|c| c.id);
    }
    if st
        .selected_freeze
        .is_none_or(|id| lab.freezes.iter().all(|b| b.id != id))
    {
        st.selected_freeze = lab.freezes.iter().max_by_key(|b| b.frozen).map(|b| b.id);
    }

    list(ui, lab, st, dirty);
    match st.culture_tab {
        CultureTab::Growing => culture(ui, lab, st, dirty),
        CultureTab::Frozen => batch(ui, lab, st, dirty),
    }
    dialogs(ui, lab, st, dirty);
}

fn list(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let mut new_clicked = false;
    theme::list_panel(ui, "culture-list").show(ui, |ui| {
        new_clicked = theme::list_header(ui, "Cell culture", false);
        theme::tabs(
            ui,
            &mut st.culture_tab,
            &[
                (CultureTab::Growing, "In culture"),
                (CultureTab::Frozen, "Frozen vials"),
            ],
        );
        ui.add_space(SP_SM);
        theme::search(
            ui,
            &mut st.search,
            match st.culture_tab {
                CultureTab::Growing => "Search lines, media",
                CultureTab::Frozen => "Search lines, locations",
            },
        );
        ui.add_space(SP_SM);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| match st.culture_tab {
                CultureTab::Growing => new_clicked |= culture_rows(ui, lab, st),
                CultureTab::Frozen => batch_rows(ui, lab, st),
            });
    });
    if new_clicked {
        match st.culture_tab {
            CultureTab::Growing => actions::new_culture(lab, st),
            CultureTab::Frozen => actions::new_freeze(lab, st, None),
        }
        *dirty = true;
    }
}

/// The lines in culture. True when the empty state asks for a new one.
fn culture_rows(ui: &mut Ui, lab: &Lab, st: &mut UiState) -> bool {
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

fn batch_rows(ui: &mut Ui, lab: &Lab, st: &mut UiState) {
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

fn passage_draft(culture: &Culture) -> PassageDraft {
    PassageDraft {
        culture: culture.id,
        ratio: 4,
        vessel: culture.vessel.clone(),
        note: String::new(),
    }
}

fn culture(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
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

fn batch(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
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

fn dialogs(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    if let Some(draft) = st.passage.clone() {
        passage_modal(ui, lab, st, dirty, draft);
    }
    if let Some(draft) = st.thaw.clone() {
        thaw_modal(ui, lab, st, dirty, draft);
    }
    if let Some(culture_id) = st.confirm_culture {
        let mut open = true;
        if theme::confirm(
            ui.ctx(),
            "delete-culture",
            &mut open,
            "Remove this cell line?",
            "Its passage history and frozen vials stay, but the culture record is removed.",
            "Remove line",
        ) {
            lab.delete_culture(culture_id);
            st.selected_culture = None;
            *dirty = true;
        }
        if !open {
            st.confirm_culture = None;
        }
    }
    if let Some((batch_id, index)) = st.confirm_thaw {
        let mut open = true;
        if theme::confirm(
            ui.ctx(),
            "remove-thaw",
            &mut open,
            "Remove this thaw?",
            "Its date, viability and note are deleted and the vials count as frozen again.",
            "Remove",
        ) && let Some(batch) = lab.freezes.iter_mut().find(|b| b.id == batch_id)
            && index < batch.thaws.len()
        {
            batch.thaws.remove(index);
            *dirty = true;
        }
        if !open {
            st.confirm_thaw = None;
        }
    }
    if let Some(batch_id) = st.confirm_freeze {
        let mut open = true;
        if theme::confirm(
            ui.ctx(),
            "delete-freeze",
            &mut open,
            "Delete this batch?",
            "Its vial count and thaw history will be removed. This cannot be undone.",
            "Delete batch",
        ) {
            lab.freezes.retain(|b| b.id != batch_id);
            st.selected_freeze = None;
            *dirty = true;
        }
        if !open {
            st.confirm_freeze = None;
        }
    }
}

fn thaw_modal(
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

fn passage_modal(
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

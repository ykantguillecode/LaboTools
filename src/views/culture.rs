//! Cell culture: passage, confluency and feeding.

use chrono::Local;
use egui::{RichText, vec2};

use crate::actions;
use crate::app::UiState;
use crate::model::{Culture, CultureStatus, Lab, Note, NoteStatus, today};
use crate::theme::{self, Tone};

#[derive(Clone, Debug)]
pub struct PassageDraft {
    pub culture: u64,
    pub ratio: u32,
    pub vessel: String,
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

pub fn show(ui: &mut egui::Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    if st
        .selected_culture
        .is_some_and(|id| lab.cultures.iter().all(|c| c.id != id))
    {
        st.selected_culture = None;
    }
    if st.selected_culture.is_none() {
        st.selected_culture = lab.cultures.first().map(|c| c.id);
    }

    let mut wanted = st.selected_culture;
    let mut search = st.search.clone();
    let mut new_clicked = false;
    let mut row_delete = None;
    let mut row_passage = None;

    egui::Panel::left("culture-list")
        .resizable(true)
        .default_size(300.0)
        .size_range(250.0..=400.0)
        .frame(theme::list_frame(ui))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Cell culture").size(19.0).color(theme::palette(ui).text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::primary_button(ui, "New").clicked() {
                        new_clicked = true;
                    }
                });
            });
            ui.add_space(6.0);
            theme::search(ui, &mut search, "Search lines, media");
            ui.add_space(6.0);

            let needle = search.trim().to_lowercase();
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

            theme::caption(ui, &format!("{} lines in culture", cultures.len()));
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if cultures.is_empty() {
                        ui.add_space(10.0);
                        if lab.cultures.is_empty() {
                            if theme::empty_state(
                                ui,
                                "No cell lines yet",
                                "Track passage number, confluency, medium and the last feed for each line.",
                                "Add a cell line",
                            ) {
                                new_clicked = true;
                            }
                        } else {
                            ui.label(
                                RichText::new("No line matches this search.")
                                    .size(12.0)
                                    .color(theme::palette(ui).muted),
                            );
                        }
                        return;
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
                            wanted == Some(culture.id),
                        );
                        if response.clicked() {
                            wanted = Some(culture.id);
                        }
                        let line = culture.display_name().to_owned();
                        let vessel = culture.vessel.clone();
                        response.context_menu(|ui| {
                            ui.set_min_width(190.0);
                            if ui.button("Open line").clicked() {
                                wanted = Some(culture.id);
                                ui.close();
                            }
                            if ui.button("Record passage").clicked() {
                                row_passage = Some((culture.id, vessel.clone()));
                                ui.close();
                            }
                            if ui.button("Copy line name").clicked() {
                                ui.ctx().copy_text(line.clone());
                                ui.close();
                            }
                            ui.separator();
                            if ui.button("Remove line").clicked() {
                                row_delete = Some(culture.id);
                                ui.close();
                            }
                        });
                    }
                });
        });

    st.search = search;
    st.selected_culture = wanted;
    if new_clicked {
        actions::new_culture(lab, st);
        *dirty = true;
    }

    let Some(id) = st.selected_culture else {
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(28, 24))
            .show(ui, |ui| {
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

    let mut open_passage = false;
    let mut passage_vessel = String::new();
    let mut delete_requested = false;
    let mut request_focus = st.focus_title == Some(id);

    egui::Frame::NONE
        .fill(theme::palette(ui).bg)
        .inner_margin(egui::Margin::symmetric(28, 20))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    theme::cap_content(ui, 820.0);
                    let p = theme::palette(ui);
                    let Some(index) = lab.cultures.iter().position(|c| c.id == id) else {
                        return;
                    };
                    let culture = &mut lab.cultures[index];

                    // Button first, so the title and badges wrap in what is left.
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                            if theme::primary_button(ui, "Record passage").clicked() {
                                open_passage = true;
                                passage_vessel = culture.vessel.clone();
                            }
                        ui.vertical(|ui| {
                            let response = ui.add(
                                egui::TextEdit::singleline(&mut culture.line)
                                    .font(theme::display(22.0))
                                    .frame(egui::Frame::NONE)
                                    .desired_width(f32::INFINITY)
                                    .hint_text("Cell line"),
                            );
                            if response.changed() {
                                *dirty = true;
                            }
                            if request_focus {
                                response.request_focus();
                                request_focus = false;
                            }
                        });
                        });
                    });

                            ui.horizontal_wrapped(|ui| {
                                theme::badge(
                                    ui,
                                    culture.status.label(),
                                    status_tone(culture.status),
                                );
                                theme::badge(
                                    ui,
                                    &format!("P{}", culture.passage),
                                    Tone::Neutral,
                                );
                                if culture.needs_passage() {
                                    theme::badge(ui, "Passage due", Tone::Warn);
                                }
                                if let Some(date) = culture.mycoplasma {
                                    let days = (today() - date).num_days();
                                    theme::badge(
                                        ui,
                                        &format!("Mycoplasma {} d ago", days.max(0)),
                                        if days > 60 { Tone::Warn } else { Tone::Neutral },
                                    );
                                }
                            });
                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(10.0);

                    theme::card(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Culture conditions").size(13.0).color(p.text));
                        ui.add_space(6.0);
                        theme::field_row(ui, &[300.0, 300.0], 12.0, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(300.0);
                                if theme::text(ui, "Medium", &mut culture.medium) {
                                    *dirty = true;
                                }
                            });
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.set_width(300.0);
                                if theme::text(ui, "Supplements", &mut culture.supplement) {
                                    *dirty = true;
                                }
                            });
                        });
                        theme::field_row(ui, &[200.0, 220.0], 12.0, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(200.0);
                                if theme::text(ui, "Vessel", &mut culture.vessel) {
                                    *dirty = true;
                                }
                            });
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.set_width(220.0);
                                if theme::text(ui, "Incubator", &mut culture.incubator) {
                                    *dirty = true;
                                }
                            });
                        });
                        theme::field_row(ui, &[280.0, 160.0], 12.0, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(280.0);
                                if theme::text(ui, "Origin", &mut culture.origin) {
                                    *dirty = true;
                                }
                            });
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.set_width(160.0);
                                if theme::combo(
                                    ui,
                                    "Status",
                                    ("culture-status", culture.id),
                                    &mut culture.status,
                                    &CultureStatus::ALL.map(|s| (s, s.label())),
                                ) {
                                    *dirty = true;
                                }
                            });
                        });
                    });

                    ui.add_space(12.0);

                    theme::card(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Schedule and checks").size(13.0).color(p.text));
                        ui.add_space(6.0);

                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Confluency").size(11.0).color(p.muted));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format!("{}%", culture.confluency))
                                            .size(12.0)
                                            .monospace()
                                            .color(if culture.needs_passage() {
                                                p.warn
                                            } else {
                                                p.text
                                            }),
                                    );
                                },
                            );
                        });
                        ui.spacing_mut().slider_width = (ui.available_width() - 12.0).max(120.0);
                        let changed = ui
                            .scope(|ui| {
                                ui.visuals_mut().widgets.inactive.bg_fill = p.line;
                                ui.visuals_mut().widgets.hovered.bg_fill = p.muted;
                                ui.add(
                                    egui::Slider::new(&mut culture.confluency, 0..=100)
                                        .show_value(false),
                                )
                                .changed()
                            })
                            .inner;
                        if changed {
                            *dirty = true;
                        }
                        theme::caption(ui, "Passage is flagged from 85%. Adjust it here as the flask changes.");
                        ui.add_space(6.0);

                        theme::field_row(ui, &[190.0, 190.0, 210.0], 12.0, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(190.0);
                                if theme::date_required(
                                    ui,
                                    ("culture-split", culture.id),
                                    "Last passage",
                                    &mut culture.last_split,
                                ) {
                                    *dirty = true;
                                }
                            });
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.set_width(190.0);
                                if theme::date_required(
                                    ui,
                                    ("culture-feed", culture.id),
                                    "Last fed",
                                    &mut culture.last_feed,
                                ) {
                                    *dirty = true;
                                }
                            });
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.set_width(210.0);
                                if theme::date_input(
                                    ui,
                                    ("culture-mycoplasma", culture.id),
                                    "Mycoplasma test",
                                    &mut culture.mycoplasma,
                                ) {
                                    *dirty = true;
                                }
                            });
                        });

                        ui.add_space(4.0);
                        if culture.needs_passage() {
                            ui.label(
                                RichText::new(
                                    "At this confluency the line should be passaged before it starts to detach or drift.",
                                )
                                .size(11.0)
                                .color(p.warn),
                            );
                        }
                    });

                    ui.add_space(12.0);
                    if theme::multiline(ui, "Notes", &mut culture.notes, 5) {
                        *dirty = true;
                    }

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        theme::caption(ui, "Passage records are also written to the notebook.");
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if theme::danger_button(ui, "Remove line").clicked() {
                                    delete_requested = true;
                                }
                            },
                        );
                    });
                });
        });

    if st.focus_title == Some(id) {
        st.focus_title = None;
    }
    if open_passage {
        st.passage = Some(PassageDraft {
            culture: id,
            ratio: 4,
            vessel: passage_vessel,
            note: String::new(),
        });
    }
    if let Some((culture_id, vessel)) = row_passage {
        st.passage = Some(PassageDraft {
            culture: culture_id,
            ratio: 4,
            vessel,
            note: String::new(),
        });
    }
    if let Some(culture_id) = row_delete {
        st.confirm_culture = Some(culture_id);
    }
    if delete_requested {
        st.confirm_culture = Some(id);
    }

    if let Some(draft) = st.passage.clone() {
        passage_modal(ui, lab, st, dirty, draft);
    }

    if let Some(culture_id) = st.confirm_culture {
        let mut open = true;
        if theme::confirm(
            ui.ctx(),
            "delete-culture",
            &mut open,
            "Remove this cell line?",
            "Its passage history in the notebook stays, but the culture record is removed.",
            "Remove line",
        ) {
            lab.delete_culture(culture_id);
            st.selected_culture = None;
            st.confirm_culture = None;
            *dirty = true;
        } else if !open {
            st.confirm_culture = None;
        }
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
        ui.label(RichText::new("Record a passage").size(16.0).color(p.text));
        ui.add_space(3.0);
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
            .size(12.0)
            .color(p.muted),
        );
        ui.add_space(10.0);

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
                if theme::combo(
                    ui,
                    "Split ratio",
                    "passage-ratio",
                    &mut draft.ratio,
                    &options,
                ) {
                    // local draft only
                }
            });
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.set_width(200.0);
                theme::text(ui, "New vessel", &mut draft.vessel);
            });
        });
        theme::multiline(ui, "Observation", &mut draft.note, 3);

        ui.add_space(8.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Record passage")
                            .size(12.5)
                            .color(p.on_accent),
                    )
                    .fill(p.accent)
                    .min_size(vec2(0.0, 28.0)),
                )
                .clicked()
            {
                confirmed = true;
            }
            if ui.button("Cancel").clicked() {
                cancelled = true;
            }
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

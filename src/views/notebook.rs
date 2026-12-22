//! Lab notebook: dated entries with status, tags and an optional protocol link.

use egui::{Margin, RichText};

use crate::actions;
use crate::app::UiState;
use crate::model::{Lab, Note, NoteStatus, short_date};
use crate::theme::{self, Tone};

fn status_tone(status: NoteStatus) -> Tone {
    match status {
        NoteStatus::Planned => Tone::Neutral,
        NoteStatus::Running => Tone::Accent,
        NoteStatus::Completed => Tone::Ok,
        NoteStatus::Abandoned => Tone::Bad,
    }
}

pub fn show(ui: &mut egui::Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    if st
        .selected_note
        .is_some_and(|id| lab.notebook.iter().all(|n| n.id != id))
    {
        st.selected_note = None;
    }
    if st.selected_note.is_none() {
        st.selected_note = lab
            .notebook
            .iter()
            .max_by_key(|n| (n.date, n.created))
            .map(|n| n.id);
    }

    let mut wanted = st.selected_note;
    let mut search = st.search.clone();
    let mut filter = st.note_status;
    let mut new_clicked = false;
    let mut row_delete = None;

    egui::Panel::left("notebook-list")
        .resizable(true)
        .default_size(306.0)
        .size_range(250.0..=420.0)
        .frame(theme::list_frame(ui))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Notebook").size(19.0).color(theme::palette(ui).text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::primary_button(ui, "New").clicked() {
                        new_clicked = true;
                    }
                });
            });
            ui.add_space(6.0);
            theme::search(ui, &mut search, "Search entries, tags, experiments");
            ui.add_space(6.0);

            let current = filter.map(NoteStatus::label).unwrap_or("All statuses");
            egui::ComboBox::from_id_salt("notebook-status-filter")
                .selected_text(RichText::new(current).size(11.5))
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    if ui.selectable_label(filter.is_none(), "All statuses").clicked() {
                        filter = None;
                    }
                    for status in NoteStatus::ALL {
                        if ui
                            .selectable_label(filter == Some(status), status.label())
                            .clicked()
                        {
                            filter = Some(status);
                        }
                    }
                });
            ui.add_space(8.0);

            let needle = search.trim().to_lowercase();
            let mut notes: Vec<&Note> = lab
                .notebook
                .iter()
                .filter(|note| filter.is_none_or(|status| note.status == status))
                .filter(|note| {
                    needle.is_empty()
                        || note.title.to_lowercase().contains(&needle)
                        || note.body.to_lowercase().contains(&needle)
                        || note.tags.to_lowercase().contains(&needle)
                        || note.experiment.to_lowercase().contains(&needle)
                })
                .collect();
            notes.sort_by(|a, b| b.date.cmp(&a.date).then(b.created.cmp(&a.created)));

            theme::caption(ui, &format!("{} of {} entries", notes.len(), lab.notebook.len()));
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if notes.is_empty() {
                        ui.add_space(10.0);
                        if lab.notebook.is_empty() {
                            if theme::empty_state(
                                ui,
                                "No entries yet",
                                "Write down what you did, what you used, and what happened. Entries save as you type.",
                                "Write the first entry",
                            ) {
                                new_clicked = true;
                            }
                        } else {
                            ui.label(
                                RichText::new("No entries match this filter.")
                                    .size(12.0)
                                    .color(theme::palette(ui).muted),
                            );
                            if ui.small_button("Clear filters").clicked() {
                                search.clear();
                                filter = None;
                            }
                        }
                        return;
                    }
                    for note in notes {
                        let tone = status_tone(note.status);
                        let p = theme::palette(ui);
                        let meta = if note.tags.trim().is_empty() {
                            short_date(note.date)
                        } else {
                            format!("{} · {}", short_date(note.date), note.tags)
                        };
                        let response = theme::list_item(
                            ui,
                            ("note", note.id),
                            note.display_title(),
                            &meta,
                            Some((note.status.label(), theme::tone_fg(&p, tone))),
                            wanted == Some(note.id),
                        );
                        if response.clicked() {
                            wanted = Some(note.id);
                        }
                        response.context_menu(|ui| {
                            ui.set_min_width(170.0);
                            if ui.button("Open entry").clicked() {
                                wanted = Some(note.id);
                                ui.close();
                            }
                            if ui.button("Copy title").clicked() {
                                ui.ctx().copy_text(note.display_title().to_owned());
                                ui.close();
                            }
                            ui.separator();
                            if ui.button("Delete entry").clicked() {
                                row_delete = Some(note.id);
                                ui.close();
                            }
                        });
                    }
                });
        });

    st.search = search;
    st.note_status = filter;
    st.selected_note = wanted;
    if let Some(id) = row_delete {
        st.confirm_note = Some(id);
    }
    if new_clicked {
        actions::new_note(lab, st);
        *dirty = true;
    }

    if st.selected_note.is_none() {
        egui::Frame::NONE
            .inner_margin(Margin::symmetric(28, 24))
            .show(ui, |ui| {
                if theme::empty_state(
                    ui,
                    "No entry selected",
                    "Choose an entry from the list, or start a new one.",
                    "New entry",
                ) {
                    actions::new_note(lab, st);
                    *dirty = true;
                }
            });
        return;
    }

    let id = st.selected_note.unwrap();
    let protocols: Vec<(Option<u64>, String)> = lab
        .protocols
        .iter()
        .map(|p| (Some(p.id), p.display_name().to_owned()))
        .collect();
    let protocol_title = lab
        .notebook
        .iter()
        .find(|n| n.id == id)
        .and_then(|n| n.protocol_id)
        .and_then(|pid| lab.protocol_name(pid))
        .map(str::to_owned);

    let plates: Vec<(u64, String)> = lab
        .plates
        .iter()
        .filter(|p| p.note_id == Some(id))
        .map(|p| (p.id, p.display_name().to_owned()))
        .collect();
    let mut open_plate = None;

    let mut request_focus = st.focus_title == Some(id);
    let mut delete_requested = false;

    egui::Frame::NONE
        .fill(theme::palette(ui).bg)
        .inner_margin(Margin::symmetric(28, 20))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    theme::cap_content(ui, 780.0);
                    let p = theme::palette(ui);

                    let Some(index) = lab.notebook.iter().position(|n| n.id == id) else {
                        return;
                    };
                    let note = &mut lab.notebook[index];

                    let title_response = ui.add(
                        egui::TextEdit::singleline(&mut note.title)
                            .font(theme::display(22.0))
                            .frame(egui::Frame::NONE)
                            .desired_width(f32::INFINITY)
                            .hint_text("Entry title"),
                    );
                    if title_response.changed() {
                        *dirty = true;
                    }
                    if request_focus {
                        title_response.request_focus();
                        request_focus = false;
                    }
                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(10.0);

                    theme::field_row(ui, &[142.0, 230.0, 210.0], 10.0, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(142.0);
                            if theme::combo(
                                ui,
                                "Status",
                                ("note-status", note.id),
                                &mut note.status,
                                &NoteStatus::ALL.map(|s| (s, s.label())),
                            ) {
                                *dirty = true;
                            }
                        });
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.set_width(230.0);
                            if theme::date_required(
                                ui,
                                ("note-date", note.id),
                                "Date",
                                &mut note.date,
                            ) {
                                *dirty = true;
                            }
                        });
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.set_width(210.0);
                            if theme::text(ui, "Experiment", &mut note.experiment) {
                                *dirty = true;
                            }
                        });
                    });

                    theme::field_row(ui, &[300.0, 320.0], 10.0, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(300.0);
                            let mut protocol_choice = note.protocol_id;
                            let options: Vec<(Option<u64>, &str)> = std::iter::once((None, "None"))
                                .chain(protocols.iter().map(|(id, name)| (*id, name.as_str())))
                                .collect();
                            if theme::combo(
                                ui,
                                "Protocol",
                                ("note-protocol", note.id),
                                &mut protocol_choice,
                                &options,
                            ) {
                                note.protocol_id = protocol_choice;
                                *dirty = true;
                            }
                        });
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.set_width(320.0);
                            if theme::text(ui, "Tags, comma separated", &mut note.tags) {
                                *dirty = true;
                            }
                        });
                    });

                    if !note.tags.trim().is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            for tag in note
                                .tags
                                .split(',')
                                .map(str::trim)
                                .filter(|t| !t.is_empty())
                            {
                                theme::badge(ui, tag, Tone::Neutral);
                            }
                        });
                        ui.add_space(6.0);
                    }

                    if let Some(title) = &protocol_title {
                        ui.horizontal(|ui| {
                            theme::caption(ui, "Following protocol");
                            ui.label(RichText::new(title).size(11.0).color(p.accent));
                        });
                        ui.add_space(6.0);
                    }

                    if !plates.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            theme::caption(ui, "Plates:");
                            for (plate, name) in &plates {
                                if ui.link(name).clicked() {
                                    open_plate = Some(*plate);
                                }
                            }
                        });
                        ui.add_space(theme::SP_SM);
                    }

                    ui.label(RichText::new("Notes").size(theme::T_LABEL).color(p.muted));
                    ui.add_space(2.0);
                    if ui
                        .add(
                            egui::TextEdit::multiline(&mut note.body)
                                .desired_width(f32::INFINITY)
                                .desired_rows(20)
                                .hint_text(
                                    "Conditions, observations, numbers, what you will do next…",
                                ),
                        )
                        .changed()
                    {
                        *dirty = true;
                    }

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        theme::caption(
                            ui,
                            &format!(
                                "Created {} · {}",
                                note.created.format("%d %b %Y"),
                                note.created.format("%H:%M")
                            ),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::danger_button(ui, "Delete entry").clicked() {
                                delete_requested = true;
                            }
                        });
                    });
                });
        });

    if st.focus_title == Some(id) {
        st.focus_title = None;
    }
    if let Some(plate) = open_plate {
        st.view = crate::app::View::Plates;
        st.selected_plate = Some(plate);
    }
    if delete_requested {
        st.confirm_note = Some(id);
    }

    if let Some(delete_id) = st.confirm_note {
        let mut open = true;
        if theme::confirm(
            ui.ctx(),
            "delete-note",
            &mut open,
            "Delete this entry?",
            "The entry and its text will be removed. This cannot be undone.",
            "Delete entry",
        ) {
            lab.delete_note(delete_id);
            if st.selected_note == Some(delete_id) {
                st.selected_note = lab
                    .notebook
                    .iter()
                    .max_by_key(|n| (n.date, n.created))
                    .map(|n| n.id);
            }
            st.confirm_note = None;
            *dirty = true;
        } else if !open {
            st.confirm_note = None;
        }
    }
}

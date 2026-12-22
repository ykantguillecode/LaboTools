//! Lab notebook: dated entries with status, tags and an optional protocol link.

pub mod model;

use crate::actions;
use crate::app::UiState;
use crate::format::short_date;
use crate::lab::Lab;
use crate::notebook::model::{Note, NoteStatus};
use crate::theme::{self, SP_SM, Tone};
use crate::widgets;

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

    widgets::list_panel(ui, "notebook-list").show(ui, |ui| {
            new_clicked = widgets::list_header(ui, "Notebook", true);
            widgets::search(ui, &mut search, "Search entries, tags, experiments");
            ui.add_space(SP_SM);

            let current = filter.map(NoteStatus::label).unwrap_or("All statuses");
            egui::ComboBox::from_id_salt("notebook-status-filter")
                .selected_text(current)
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
            ui.add_space(SP_SM);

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

            widgets::caption(ui, &format!("{} of {} entries", notes.len(), lab.notebook.len()));
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if notes.is_empty() {
                        if lab.notebook.is_empty() {
                            if widgets::empty_state(
                                ui,
                                "No entries yet",
                                "Write down what you did, what you used, and what happened. Entries save as you type.",
                                "Write the first entry",
                            ) {
                                new_clicked = true;
                            }
                        } else {
                            widgets::caption(ui, "No entries match this filter.");
                            if ui.button("Clear filters").clicked() {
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
                        let response = widgets::list_item(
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
        widgets::detail(ui, |ui| {
            if widgets::empty_state(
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

    let plates: Vec<(u64, String)> = lab
        .plates
        .iter()
        .filter(|p| p.note_id == Some(id))
        .map(|p| (p.id, p.display_name().to_owned()))
        .collect();
    let mut open_plate = None;

    let focus = st.focus_title == Some(id);
    let mut delete_requested = false;

    widgets::detail(ui, |ui| {
        let Some(note) = lab.notebook.iter_mut().find(|n| n.id == id) else {
            return;
        };

        *dirty |= widgets::record_header(ui, &mut note.title, "Entry title", focus, |ui| {
            delete_requested = widgets::more_menu(ui, "Delete entry");
        });
        widgets::caption(
            ui,
            &format!("Created {}", note.created.format("%d %b %Y, %H:%M")),
        );
        ui.add_space(SP_SM);

        *dirty |= widgets::pair(
            ui,
            |ui| {
                widgets::combo(
                    ui,
                    "Status",
                    ("note-status", note.id),
                    &mut note.status,
                    &NoteStatus::ALL.map(|s| (s, s.label())),
                )
            },
            |ui| widgets::date_required(ui, ("note-date", note.id), "Date", &mut note.date),
        );
        let options: Vec<(Option<u64>, &str)> = std::iter::once((None, "None"))
            .chain(protocols.iter().map(|(id, name)| (*id, name.as_str())))
            .collect();
        *dirty |= widgets::pair(
            ui,
            |ui| widgets::text(ui, "Experiment", &mut note.experiment),
            |ui| {
                widgets::combo(
                    ui,
                    "Protocol",
                    ("note-protocol", note.id),
                    &mut note.protocol_id,
                    &options,
                )
            },
        );
        *dirty |= widgets::text(ui, "Tags, comma separated", &mut note.tags);

        if !plates.is_empty() {
            ui.horizontal_wrapped(|ui| {
                widgets::caption(ui, "Plates:");
                for (plate, name) in &plates {
                    if ui.link(name).clicked() {
                        open_plate = Some(*plate);
                    }
                }
            });
            ui.add_space(SP_SM);
        }

        widgets::small(ui, "Notes", theme::palette(ui).muted);
        *dirty |= ui
            .add(
                egui::TextEdit::multiline(&mut note.body)
                    .desired_width(f32::INFINITY)
                    .desired_rows(20)
                    .hint_text("Conditions, observations, numbers, what you will do next…"),
            )
            .changed();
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

    if let Some(delete_id) = st.confirm_note
        && let Some(confirmed) = widgets::confirm(
            ui.ctx(),
            "delete-note",
            "Delete this entry?",
            "The entry and its text will be removed. This cannot be undone.",
            "Delete entry",
        )
    {
        if confirmed {
            lab.delete_note(delete_id);
            if st.selected_note == Some(delete_id) {
                st.selected_note = lab
                    .notebook
                    .iter()
                    .max_by_key(|n| (n.date, n.created))
                    .map(|n| n.id);
            }
            *dirty = true;
        }
        st.confirm_note = None;
    }
}

//! Lab notebook: dated entries with status, tags and an optional protocol link.

pub use severo_core::notebook::model;

mod attach;

use std::path::Path;

use crate::format::short_date;
use crate::lab::{Id, Lab};
use crate::notebook::model::{Note, NoteStatus};
use crate::theme::{self, SP_SM, Tone};
use crate::ui_state::{UiState, View};
use crate::widgets;
use crate::widgets::{Needle, RowAction};
use crate::{blots, plates};

fn status_tone(status: NoteStatus) -> Tone {
    match status {
        NoteStatus::Planned => Tone::Neutral,
        NoteStatus::Running => Tone::Accent,
        NoteStatus::Completed => Tone::Ok,
        NoteStatus::Abandoned => Tone::Bad,
    }
}

/// Never saved.
#[derive(Default)]
pub struct State {
    selected: Option<Id>,
    status: Option<NoteStatus>,
    confirm_delete: Option<Id>,
    attach: attach::State,
}

impl State {
    pub fn modal_open(&self) -> bool {
        self.confirm_delete.is_some() || self.attach.modal_open()
    }

    pub fn clear_selection(&mut self) {
        self.selected = None;
        self.confirm_delete = None;
    }
}

pub fn open(st: &mut UiState, id: Id) {
    st.view = View::Notebook;
    st.notebook.selected = Some(id);
}

/// Opens `id` with no search or status filter hiding it from the list.
pub fn open_unfiltered(st: &mut UiState, id: Id) {
    open(st, id);
    st.search.clear();
    st.notebook.status = None;
}

pub fn create(lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let id = lab.new_id();
    lab.notebook.push(Note {
        id,
        ..Note::default()
    });
    open(st, id);
    st.created(id);
    *dirty = true;
}

/// A record an entry can start, already linked to it.
#[derive(Clone, Copy)]
pub enum Record {
    Plate,
    QpcrPlate,
    Blot,
}

impl Record {
    fn label(self) -> &'static str {
        match self {
            Self::Plate => "New plate",
            Self::QpcrPlate => "New qPCR plate",
            Self::Blot => "New blot",
        }
    }

    pub fn create(self, lab: &mut Lab, st: &mut UiState, dirty: &mut bool, note: Id) {
        match self {
            Self::Plate => plates::add(lab, st, dirty, None),
            Self::QpcrPlate => plates::add(lab, st, dirty, Some(Default::default())),
            Self::Blot => blots::create(lab, st, dirty),
        }
        match self {
            Self::Plate | Self::QpcrPlate => {
                if let Some(p) = lab.plates.last_mut() {
                    p.note_id = Some(note);
                }
            }
            Self::Blot => {
                if let Some(b) = lab.blots.last_mut() {
                    b.note_id = Some(note);
                }
            }
        }
    }
}

pub fn show(
    ui: &mut egui::Ui,
    lab: &mut Lab,
    st: &mut UiState,
    dirty: &mut bool,
    store: Option<&Path>,
) {
    attach::collect(lab, st, store, dirty);
    widgets::ensure_selected(
        &mut st.notebook.selected,
        |id| lab.notebook.iter().any(|n| n.id == id),
        || {
            lab.notebook
                .iter()
                .max_by_key(|n| (n.date, n.created))
                .map(|n| n.id)
        },
    );

    let mut new_clicked = false;

    widgets::list_panel(ui, "notebook-list").show(ui, |ui| {
            new_clicked = widgets::list_header(ui, "Notebook", true);
            widgets::search(ui, &mut st.search, "Search entries, tags, experiments");
            ui.add_space(SP_SM);

            widgets::filter_combo(
                ui,
                "notebook-status-filter",
                "All statuses",
                &mut st.notebook.status,
                &NoteStatus::ALL.map(|s| (s, s.label())),
            );
            ui.add_space(SP_SM);

            let needle = Needle::new(&st.search);
            let mut notes = lab.notes_newest_first();
            notes.retain(|note| {
                st.notebook.status.is_none_or(|status| note.status == status)
                    && needle.matches(&[&note.title, &note.body, &note.tags, &note.experiment])
            });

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
                                st.search.clear();
                                st.notebook.status = None;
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
                            st.notebook.selected == Some(note.id),
                        );
                        let mut action = None;
                        if response.clicked() {
                            action = Some(RowAction::Open);
                        }
                        response.context_menu(|ui| {
                            ui.set_min_width(170.0);
                            action = widgets::record_menu(
                                ui,
                                "Open entry",
                                "Copy title",
                                note.display_title(),
                                "Delete entry",
                            )
                            .or(action);
                        });
                        match action {
                            Some(RowAction::Open) => st.notebook.selected = Some(note.id),
                            Some(RowAction::Delete) => st.notebook.confirm_delete = Some(note.id),
                            None => {}
                        }
                    }
                });
        });

    if new_clicked {
        create(lab, st, dirty);
    }

    let Some(id) = st.notebook.selected else {
        widgets::detail(ui, |ui| {
            if widgets::empty_state(
                ui,
                "No entry selected",
                "Choose an entry from the list, or start a new one.",
                "New entry",
            ) {
                create(lab, st, dirty);
            }
        });
        return;
    };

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
    let blots: Vec<(u64, String)> = lab
        .blots
        .iter()
        .filter(|b| b.note_id == Some(id))
        .map(|b| (b.id, b.display_name().to_owned()))
        .collect();
    let mut open_plate = None;
    let mut open_blot = None;
    let mut new_record = None;

    let focus = st.take_focus(id);

    widgets::detail(ui, |ui| {
        let Some(note) = lab.notebook.iter_mut().find(|n| n.id == id) else {
            return;
        };

        *dirty |= widgets::record_header(ui, &mut note.title, "Entry title", focus, |ui| {
            if widgets::more_menu(ui, "Delete entry") {
                st.notebook.confirm_delete = Some(id);
            }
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

        if !plates.is_empty() || !blots.is_empty() {
            ui.horizontal_wrapped(|ui| {
                widgets::caption(ui, "Linked:");
                for (plate, name) in &plates {
                    if ui.link(name).clicked() {
                        open_plate = Some(*plate);
                    }
                }
                for (blot, name) in &blots {
                    if ui.link(name).clicked() {
                        open_blot = Some(*blot);
                    }
                }
            });
            ui.add_space(SP_SM);
        }
        ui.horizontal_wrapped(|ui| {
            for kind in [Record::Plate, Record::QpcrPlate, Record::Blot] {
                if ui
                    .add(egui::Button::new(kind.label()).min_size(egui::vec2(0.0, 28.0)))
                    .clicked()
                {
                    new_record = Some(kind);
                }
            }
        });
        ui.add_space(SP_SM);

        widgets::small(ui, "Notes", theme::palette(ui).muted);
        *dirty |= ui
            .add(
                egui::TextEdit::multiline(&mut note.body)
                    .desired_width(f32::INFINITY)
                    .desired_rows(20)
                    .hint_text("Conditions, observations, numbers, what you will do next…"),
            )
            .changed();
        *dirty |= attach::section(ui, note, st, store);
    });

    if let Some(plate) = open_plate {
        plates::open(st, plate);
    }
    if let Some(blot) = open_blot {
        blots::open(st, blot);
    }
    if let Some(kind) = new_record {
        kind.create(lab, st, dirty, id);
    }

    if let Some(delete_id) = st.notebook.confirm_delete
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
            if st.notebook.selected == Some(delete_id) {
                st.notebook.selected = None;
            }
            *dirty = true;
        }
        st.notebook.confirm_delete = None;
    }
}

#[cfg(test)]
mod tests {
    use crate::test_window::{click, exists, keys, open, scratch, type_into};
    use egui::Key;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn list_rows_carry_a_context_menu() {
        let path = scratch("menu");
        let mut h = open(path);
        keys(&mut h, Key::Num2);
        click(&mut h, "Write the first entry", 0);
        type_into(&mut h, 1, "Context menu entry");

        {
            let row = h.get_by_label("Context menu entry");
            row.click_secondary();
        }
        h.run_steps(4);
        assert!(exists(&h, "Copy title"), "right-click should offer copy");
        assert!(
            exists(&h, "Delete entry"),
            "right-click should offer delete"
        );

        {
            let item = h.get_by_label("Copy title");
            item.click();
        }
        let mut copied = None;
        for _ in 0..4 {
            h.step();
            if let Some(text) = h
                .output()
                .platform_output
                .commands
                .iter()
                .find_map(|command| match command {
                    egui::OutputCommand::CopyText(text) => Some(text.clone()),
                    _ => None,
                })
            {
                copied = Some(text);
            }
        }
        assert_eq!(
            copied.as_deref(),
            Some("Context menu entry"),
            "the menu item should copy the entry title"
        );

        {
            let row = h.get_by_label("Context menu entry");
            row.click_secondary();
        }
        h.run_steps(4);
        click(&mut h, "Delete entry", 0);
        h.run_steps(2);
        assert!(
            exists(&h, "Delete this entry?"),
            "deleting from the menu should ask for confirmation"
        );
    }
}

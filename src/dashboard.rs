//! Overview: what the bench needs today.

use crate::culture::model::Culture;
use crate::inventory::model::Reagent;
use chrono::{Datelike, Duration, Local, NaiveDate};
use egui::Ui;

use crate::culture::model::CultureStatus;
use crate::format::{
    count, format_date, format_duration, format_quantity, relative_days, short_date, today,
    weekday_name,
};
use crate::lab::Lab;
use crate::notebook::model::{Note, NoteStatus};
use crate::theme::{self, SP_MD, SP_SM, SP_XL, Tone};
use crate::ui_state::{AppDialog, UiState, View};
use crate::widgets;
use crate::{blots, culture, inventory, notebook, plates, protocols};

/// Which day is shown, and the entry being typed. Never saved.
#[derive(Default)]
pub struct State {
    day: Option<NaiveDate>,
    draft: String,
}

impl State {
    pub fn day(&self) -> NaiveDate {
        self.day.unwrap_or_else(today)
    }
}

#[derive(Clone, Copy)]
enum Target {
    Note(u64),
    Protocol(u64),
    Culture(u64),
    Reagent(u64),
}

struct Alert {
    tone: Tone,
    title: String,
    detail: String,
    target: Target,
}

fn tone_rank(tone: Tone) -> u8 {
    match tone {
        Tone::Bad => 0,
        Tone::Warn => 1,
        Tone::Accent => 2,
        Tone::Neutral => 3,
        Tone::Ok => 4,
    }
}

fn collect_alerts(lab: &Lab) -> Vec<Alert> {
    let mut alerts = Vec::new();

    for culture in &lab.cultures {
        let mut issues = Vec::new();
        let mut tone = Tone::Warn;
        if culture.status == CultureStatus::Contaminated {
            tone = Tone::Bad;
            issues.push("marked contaminated".to_owned());
        }
        if culture.needs_passage() {
            issues.push(format!("{}% confluent — passage now", culture.confluency));
        }
        if culture.status == CultureStatus::Starved {
            issues.push("medium exhausted".to_owned());
        }
        if culture.feed_age_days() >= 5 && culture.status != CultureStatus::Frozen {
            issues.push(format!("last fed {}", relative_days(culture.last_feed)));
        }
        if !issues.is_empty() {
            alerts.push(Alert {
                tone,
                title: format!("{} · P{}", culture.display_name(), culture.passage),
                detail: issues.join(" · "),
                target: Target::Culture(culture.id),
            });
        }
    }

    for reagent in &lab.reagents {
        let mut issues = Vec::new();
        let mut tone = Tone::Warn;
        if reagent.is_expired() {
            tone = Tone::Bad;
            let days = reagent.days_to_expiry().unwrap_or(0).abs();
            issues.push(format!("expired {} days ago", days));
        } else if reagent.expires_soon()
            && let Some(days) = reagent.days_to_expiry()
        {
            issues.push(format!("expires in {} days", days.max(0)));
        }
        if reagent.is_low() {
            issues.push(format!(
                "low stock — {} {} left",
                format_quantity(reagent.quantity),
                reagent.unit
            ));
        }
        if !issues.is_empty() {
            alerts.push(Alert {
                tone,
                title: reagent.display_name().to_owned(),
                detail: issues.join(" · "),
                target: Target::Reagent(reagent.id),
            });
        }
    }

    for note in &lab.notebook {
        if note.status == NoteStatus::Planned && note.date <= today() {
            alerts.push(Alert {
                tone: Tone::Neutral,
                title: note.display_title().to_owned(),
                detail: format!("Planned for {}", relative_days(note.date)),
                target: Target::Note(note.id),
            });
        }
    }

    alerts.sort_by_key(|a| tone_rank(a.tone));
    alerts
}

fn kind(target: Target) -> &'static str {
    match target {
        Target::Note(_) => "Entry",
        Target::Protocol(_) => "Protocol",
        Target::Culture(_) => "Culture",
        Target::Reagent(_) => "Reagent",
    }
}

fn open(st: &mut UiState, target: Target) {
    st.search.clear();
    match target {
        Target::Note(id) => notebook::open(st, id),
        Target::Protocol(id) => protocols::open(st, id),
        Target::Culture(id) => culture::open(st, id),
        Target::Reagent(id) => inventory::open(st, id),
    }
}

pub fn show(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    widgets::page(ui, 1120.0, |ui| {
        let alerts = collect_alerts(lab);
        let day = st.today.day();
        let subtitle = format!("{} · {}", weekday_name(day), format_date(day));
        widgets::page_header(ui, "Today", &subtitle, |ui| {
            if widgets::primary_button(ui, "New entry").clicked() {
                notebook::create(lab, st, dirty);
            }
        });

        if lab.is_empty() {
            onboarding(ui, lab, st, dirty);
            return;
        }

        week_strip(ui, lab, st);
        new_entry(ui, lab, st, dirty);

        if ui.available_width() < 820.0 {
            day_view(ui, lab, st);
            attention(ui, &alerts, st);
            bench(ui, lab, st);
        } else {
            ui.columns(2, |cols| {
                day_view(&mut cols[0], lab, st);
                attention(&mut cols[1], &alerts, st);
                bench(&mut cols[1], lab, st);
            });
        }

        if lab.cultures.is_empty() || lab.protocols.is_empty() || lab.reagents.is_empty() {
            gaps(ui, lab, st, dirty);
        }
    });
}

fn attention(ui: &mut Ui, alerts: &[Alert], st: &mut UiState) {
    widgets::section(ui, "Needs attention");
    if alerts.is_empty() {
        widgets::caption(
            ui,
            &format!(
                "Nothing: no line is above {}% confluency, and no reagent expires in the next {} days.",
                Culture::PASSAGE_FROM,
                Reagent::EXPIRY_WARNING_DAYS
            ),
        );
    }
    let p = theme::palette(ui);
    for (index, alert) in alerts.iter().take(7).enumerate() {
        let color = theme::tone_fg(&p, alert.tone);
        if widgets::list_item(
            ui,
            ("alert", index),
            &alert.title,
            &alert.detail,
            Some((kind(alert.target), color)),
            false,
        )
        .clicked()
        {
            open(st, alert.target);
        }
    }
    if alerts.len() > 7 {
        widgets::caption(ui, &format!("{} more not shown", alerts.len() - 7));
    }
}

fn bench(ui: &mut Ui, lab: &Lab, st: &mut UiState) {
    widgets::section(ui, "On the bench");
    let p = theme::palette(ui);
    let now = Local::now();
    let mut any = false;

    for timer in &lab.timers {
        let finished = timer.unseen();
        if !timer.is_running() && !finished {
            continue;
        }
        any = true;
        let (state, right, color) = if finished {
            ("Timer finished", "Done".to_owned(), p.warn)
        } else {
            (
                "Timer running",
                format_duration(timer.remaining_secs(now)),
                p.text,
            )
        };
        if widgets::list_item(
            ui,
            ("bench-timer", timer.id),
            timer.display_label(),
            state,
            Some((&right, color)),
            false,
        )
        .clicked()
        {
            st.view = View::Timers;
        }
    }

    for protocol in &lab.protocols {
        let Some(run) = &protocol.run else { continue };
        any = true;
        let step = format!(
            "Protocol running, step {} of {}",
            run.step + 1,
            protocol.steps.len().max(1)
        );
        if widgets::list_item(
            ui,
            ("bench-protocol", protocol.id),
            protocol.display_name(),
            &step,
            Some((&format_duration(protocol.elapsed_secs(now)), p.accent)),
            false,
        )
        .clicked()
        {
            open(st, Target::Protocol(protocol.id));
        }
    }

    if !any {
        widgets::caption(ui, "No timer or protocol run is active.");
    }
}

fn week_strip(ui: &mut Ui, lab: &Lab, st: &mut UiState) {
    let sel = st.today.day();
    let monday = sel - Duration::days(i64::from(sel.weekday().num_days_from_monday()));
    let size = egui::vec2(52.0, 52.0);
    ui.horizontal(|ui| {
        if ui
            .add(egui::Button::new("‹").min_size(egui::vec2(28.0, 52.0)))
            .on_hover_text("Previous week")
            .clicked()
        {
            st.today.day = Some(sel - Duration::days(7));
        }
        for i in 0..7 {
            let d = monday + Duration::days(i);
            let dot = if lab.has_activity(d) { "•" } else { " " };
            let text = format!("{}\n{}\n{dot}", d.format("%a"), d.day());
            if ui
                .add(egui::Button::new(text).selected(d == sel).min_size(size))
                .clicked()
            {
                st.today.day = Some(d);
            }
        }
        if ui
            .add(egui::Button::new("›").min_size(egui::vec2(28.0, 52.0)))
            .on_hover_text("Next week")
            .clicked()
        {
            st.today.day = Some(sel + Duration::days(7));
        }
        if sel != today()
            && ui
                .add(egui::Button::new("Back to today").min_size(egui::vec2(0.0, 28.0)))
                .clicked()
        {
            st.today.day = None;
        }
    });
}

/// One line that becomes an entry on the chosen day.
fn new_entry(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let day = st.today.day();
    ui.add_space(SP_MD);
    let label = widgets::small(
        ui,
        if day == today() {
            "What did you do today?".to_owned()
        } else {
            format!("What did you do on {}?", short_date(day))
        },
        theme::palette(ui).muted,
    );
    let mut submit = false;
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 90.0).max(120.0);
        let input = ui
            .add(
                egui::TextEdit::singleline(&mut st.today.draft)
                    .desired_width(width)
                    .hint_text("Press Enter to add it to the notebook"),
            )
            .labelled_by(label.id);
        submit = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if submit {
            input.request_focus();
        }
        submit |= ui
            .add(egui::Button::new("Add").min_size(egui::vec2(0.0, 28.0)))
            .clicked();
    });
    let text = st.today.draft.trim().to_owned();
    if submit && !text.is_empty() {
        let id = lab.new_id();
        lab.notebook.push(Note {
            id,
            date: day,
            title: text,
            ..Note::default()
        });
        st.today.draft.clear();
        *dirty = true;
    }
}

fn day_view(ui: &mut Ui, lab: &Lab, st: &mut UiState) {
    let day = lab.day(st.today.day());
    widgets::section(
        ui,
        &format!("{} {}", weekday_name(day.date), short_date(day.date)),
    );
    if day.is_empty() {
        widgets::caption(ui, "Nothing recorded on this day.");
    }
    for note in &day.notes {
        let meta = if note.tags.trim().is_empty() {
            note.status.label().to_owned()
        } else {
            format!("{} · {}", note.status.label(), note.tags)
        };
        if widgets::list_item(
            ui,
            ("day-note", note.id),
            note.display_title(),
            &meta,
            None,
            false,
        )
        .clicked()
        {
            open(st, Target::Note(note.id));
        }
    }
    for plate in &day.loose_plates {
        if widgets::list_item(
            ui,
            ("day-plate", plate.id),
            plate.display_name(),
            "Plate",
            None,
            false,
        )
        .clicked()
        {
            plates::open(st, plate.id);
        }
    }
    for blot in &day.loose_blots {
        if widgets::list_item(
            ui,
            ("day-blot", blot.id),
            blot.display_name(),
            "Western blot",
            None,
            false,
        )
        .clicked()
        {
            blots::open(st, blot.id);
        }
    }
    for batch in &day.frozen {
        let meta = format!(
            "Froze {} · P{}",
            count(batch.vials as usize, "vial"),
            batch.passage
        );
        widgets::list_item(
            ui,
            ("day-freeze", batch.id),
            &batch.line,
            &meta,
            None,
            false,
        );
    }
    for (batch, vials) in &day.thawed {
        let meta = format!("Thawed {}", count(*vials as usize, "vial"));
        widgets::list_item(ui, ("day-thaw", batch.id), &batch.line, &meta, None, false);
    }
}

/// A title, what it is for, and the button that does it.
fn offer(ui: &mut Ui, title: &str, body: &str, button: &str) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            clicked = ui.button(button).clicked();
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.label(title);
                widgets::small(ui, body, theme::palette(ui).muted);
            });
        });
    });
    ui.add_space(SP_SM);
    clicked
}

fn gaps(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    widgets::section(ui, "Fill in the rest of the bench");
    if lab.cultures.is_empty()
        && offer(
            ui,
            "Cell line",
            "Track passage, confluency and feeding for each line you keep in culture.",
            "Add a cell line",
        )
    {
        culture::create(lab, st, dirty);
    }
    if lab.reagents.is_empty()
        && offer(
            ui,
            "Reagent",
            "Lots, locations and expiry dates, so nothing runs out mid-experiment.",
            "Add a reagent",
        )
    {
        inventory::create(lab, st, dirty);
    }
    if lab.protocols.is_empty()
        && offer(
            ui,
            "Protocol",
            "Turn a repeated procedure into timed, checkable steps.",
            "Write a protocol",
        )
    {
        protocols::create(lab, st, dirty);
    }
}

fn onboarding(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    ui.set_max_width(ui.available_width().min(theme::FORM_WIDTH));
    widgets::section(ui, "Set up the bench");
    ui.label("Severo keeps the daily record, the procedures and the stock that supports them. Start with whichever is most useful today.");
    ui.add_space(SP_XL);

    if offer(
        ui,
        "Cell culture",
        "A line, its medium, passage number and confluency.",
        "Add line",
    ) {
        culture::create(lab, st, dirty);
    }
    if offer(
        ui,
        "Protocol",
        "A procedure broken into timed steps you can run.",
        "New protocol",
    ) {
        protocols::create(lab, st, dirty);
    }
    if offer(
        ui,
        "Notebook entry",
        "What you did, what you used, what happened.",
        "Write entry",
    ) {
        notebook::create(lab, st, dirty);
    }

    ui.add_space(SP_XL);
    ui.horizontal_wrapped(|ui| {
        widgets::caption(ui, "Want to see a populated lab first?");
        if ui.button("Load example lab").clicked() {
            st.dialog = Some(AppDialog::LoadExample);
        }
    });
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, Local};
    use egui::Key;
    use egui_kittest::kittest::Queryable;

    use crate::format::today;
    use crate::lab::Lab;
    use crate::protocols::model::{Protocol, ProtocolStep};
    use crate::storage;
    use crate::test_window::{click, exists, keys, open, scratch};

    fn seeded(tag: &str) -> (std::path::PathBuf, Lab, u64) {
        let path = scratch(tag);
        let mut lab = Lab::default();
        let id = lab.new_id();
        lab.protocols.push(Protocol {
            id,
            name: "Western".into(),
            steps: vec![ProtocolStep {
                title: "Block".into(),
                minutes: 60,
                ..ProtocolStep::default()
            }],
            ..Protocol::default()
        });
        (path, lab, id)
    }

    #[test]
    fn typing_on_a_past_day_files_the_entry_there() {
        let (path, lab, _) = seeded("day-entry");
        storage::save(&lab, &path).unwrap();
        let mut h = open(path);
        let past = today() - Duration::days(4);
        h.state_mut().state.today.day = Some(past);
        h.run_steps(3);
        {
            let field = h.get_by_label_contains("What did you do on");
            field.focus();
            field.type_text("Ran a gel");
        }
        h.run_steps(2);
        click(&mut h, "Add", 0);
        let notes = &h.state().session.lab.notebook;
        assert_eq!(notes.len(), 1);
        assert_eq!(
            (notes[0].date, notes[0].title.as_str()),
            (past, "Ran a gel")
        );
        assert!(h.state().session.lab.has_activity(past));
        assert!(exists(&h, "Ran a gel"), "the day lists its entry");
    }

    #[test]
    fn finishing_a_protocol_files_an_entry_but_stopping_does_not() {
        let (path, mut lab, id) = seeded("run-note");
        lab.protocols[0].start_run(Local::now() - Duration::minutes(30));
        storage::save(&lab, &path).unwrap();
        let mut h = open(path.clone());
        crate::protocols::open(&mut h.state_mut().state, id);
        h.run_steps(3);
        click(&mut h, "Stop run", 0);
        assert!(h.state().session.lab.notebook.is_empty());
        h.state_mut().session.lab.protocols[0].start_run(Local::now());
        h.run_steps(3);
        click(&mut h, "Finish protocol", 0);
        let notes = &h.state().session.lab.notebook;
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].protocol_id, Some(id));
        assert!(notes[0].body.contains("1. Block (60 min)"));
        assert!(h.state().session.lab.protocols[0].run.is_none());
    }

    #[test]
    fn an_attachment_survives_a_restart_and_removal_keeps_the_file() {
        let (path, mut lab, _) = seeded("attach");
        let src = path.with_file_name("gel.png");
        std::fs::write(&src, b"png").unwrap();
        let store = severo_core::attachments::dir(&path);
        let mut note = crate::notebook::model::Note {
            id: lab.new_id(),
            title: "Gel".into(),
            ..Default::default()
        };
        note.attachments
            .push(severo_core::attachments::import(&store, &src).unwrap());
        lab.notebook.push(note);
        storage::save(&lab, &path).unwrap();

        let mut h = open(path.clone());
        keys(&mut h, Key::Num2);
        assert!(
            exists(&h, "gel.png"),
            "the attachment is listed after a restart"
        );
        let kept = store.join("gel.png");
        click(&mut h, "Remove", 0);
        assert!(h.state().session.lab.notebook[0].attachments.is_empty());
        assert_eq!(std::fs::read(kept).unwrap(), b"png");
    }

    #[test]
    fn an_entry_starts_linked_records() {
        let (path, lab, _) = seeded("linked");
        storage::save(&lab, &path).unwrap();
        let mut h = open(path);
        keys(&mut h, Key::Num2);
        click(&mut h, "Write the first entry", 0);
        click(&mut h, "New qPCR plate", 0);
        let lab = &h.state().session.lab;
        assert_eq!(lab.plates[0].note_id, Some(lab.notebook[0].id));
        assert!(lab.plates[0].qpcr.is_some());
        keys(&mut h, Key::Num2);
        click(&mut h, "New blot", 0);
        let lab = &h.state().session.lab;
        assert_eq!(lab.blots[0].note_id, Some(lab.notebook[0].id));
    }
}

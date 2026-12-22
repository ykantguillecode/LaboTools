//! Overview: what the bench needs today.

use chrono::Local;
use egui::{RichText, Ui};

use crate::actions;
use crate::app::{CultureTab, UiState, View};
use crate::culture::model::CultureStatus;
use crate::format::{
    format_date, format_duration, format_quantity, relative_days, short_date, today, weekday_name,
};
use crate::lab::Lab;
use crate::notebook::model::NoteStatus;
use crate::theme::{self, SP_SM, SP_XL, T_LABEL, Tone};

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
        } else if reagent.expires_within(30)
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
        Target::Note(id) => {
            st.view = View::Notebook;
            st.selected_note = Some(id);
        }
        Target::Protocol(id) => {
            st.view = View::Protocols;
            st.selected_protocol = Some(id);
        }
        Target::Culture(id) => {
            st.view = View::Culture;
            st.culture_tab = CultureTab::Growing;
            st.selected_culture = Some(id);
        }
        Target::Reagent(id) => {
            st.view = View::Inventory;
            st.selected_reagent = Some(id);
        }
    }
}

pub fn show(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    theme::page(ui, 1120.0, |ui| {
        let alerts = collect_alerts(lab);
        let subtitle = format!("{} · {}", weekday_name(today()), format_date(today()));
        theme::page_header(ui, "Overview", &subtitle, |ui| {
            if theme::primary_button(ui, "New entry").clicked() {
                actions::new_note(lab, st);
                *dirty = true;
            }
        });

        if lab.is_empty() {
            onboarding(ui, lab, st, dirty);
            return;
        }

        if ui.available_width() < 820.0 {
            attention(ui, &alerts, st);
            bench(ui, lab, st);
            recent(ui, lab, st);
        } else {
            ui.columns(2, |cols| {
                attention(&mut cols[0], &alerts, st);
                recent(&mut cols[0], lab, st);
                bench(&mut cols[1], lab, st);
            });
        }

        if lab.cultures.is_empty() || lab.protocols.is_empty() || lab.reagents.is_empty() {
            gaps(ui, lab, st, dirty);
        }
    });
}

fn attention(ui: &mut Ui, alerts: &[Alert], st: &mut UiState) {
    theme::section(ui, "Needs attention");
    if alerts.is_empty() {
        theme::caption(
            ui,
            "Nothing: no line is above 85% confluency, and no reagent expires in the next 30 days.",
        );
    }
    let p = theme::palette(ui);
    for (index, alert) in alerts.iter().take(7).enumerate() {
        let color = theme::tone_fg(&p, alert.tone);
        if theme::list_item(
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
        theme::caption(ui, &format!("{} more not shown", alerts.len() - 7));
    }
}

fn bench(ui: &mut Ui, lab: &Lab, st: &mut UiState) {
    theme::section(ui, "On the bench");
    let p = theme::palette(ui);
    let now = Local::now();
    let mut any = false;

    for timer in &lab.timers {
        let finished = timer.done && !timer.acknowledged;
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
        if theme::list_item(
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
        if theme::list_item(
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
        theme::caption(ui, "No timer or protocol run is active.");
    }
}

fn recent(ui: &mut Ui, lab: &Lab, st: &mut UiState) {
    theme::section(ui, "Recent entries");
    let mut notes: Vec<_> = lab.notebook.iter().collect();
    notes.sort_by(|a, b| b.date.cmp(&a.date).then(b.created.cmp(&a.created)));
    if notes.is_empty() {
        theme::caption(ui, "Nothing written yet. Start with what you did today.");
    }
    for note in notes.into_iter().take(4) {
        let meta = format!("{} · {}", short_date(note.date), note.status.label());
        if theme::list_item(
            ui,
            ("recent", note.id),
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
}

/// A title, what it is for, and the button that does it.
fn offer(ui: &mut Ui, title: &str, body: &str, button: &str) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            clicked = ui.button(button).clicked();
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.label(title);
                ui.label(
                    RichText::new(body)
                        .size(T_LABEL)
                        .color(theme::palette(ui).muted),
                );
            });
        });
    });
    ui.add_space(SP_SM);
    clicked
}

fn gaps(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    theme::section(ui, "Fill in the rest of the bench");
    if lab.cultures.is_empty()
        && offer(
            ui,
            "Cell line",
            "Track passage, confluency and feeding for each line you keep in culture.",
            "Add a cell line",
        )
    {
        actions::new_culture(lab, st);
        *dirty = true;
    }
    if lab.reagents.is_empty()
        && offer(
            ui,
            "Reagent",
            "Lots, locations and expiry dates, so nothing runs out mid-experiment.",
            "Add a reagent",
        )
    {
        actions::new_reagent(lab, st);
        *dirty = true;
    }
    if lab.protocols.is_empty()
        && offer(
            ui,
            "Protocol",
            "Turn a repeated procedure into timed, checkable steps.",
            "Write a protocol",
        )
    {
        actions::new_protocol(lab, st);
        *dirty = true;
    }
}

fn onboarding(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    ui.set_max_width(ui.available_width().min(theme::FORM_WIDTH));
    theme::section(ui, "Set up the bench");
    ui.label("LabTools keeps the daily record, the procedures and the stock that supports them. Start with whichever is most useful today.");
    ui.add_space(SP_XL);

    if offer(
        ui,
        "Cell culture",
        "A line, its medium, passage number and confluency.",
        "Add line",
    ) {
        actions::new_culture(lab, st);
        *dirty = true;
    }
    if offer(
        ui,
        "Protocol",
        "A procedure broken into timed steps you can run.",
        "New protocol",
    ) {
        actions::new_protocol(lab, st);
        *dirty = true;
    }
    if offer(
        ui,
        "Notebook entry",
        "What you did, what you used, what happened.",
        "Write entry",
    ) {
        actions::new_note(lab, st);
        *dirty = true;
    }

    ui.add_space(SP_XL);
    ui.horizontal_wrapped(|ui| {
        theme::caption(ui, "Want to see a populated lab first?");
        if ui.button("Load example lab").clicked() {
            st.load_example_confirm = true;
        }
    });
}

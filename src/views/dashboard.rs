//! Overview: what the bench needs today.

use chrono::Local;
use egui::{Margin, RichText};

use crate::actions;
use crate::app::{UiState, View};
use crate::model::{
    CultureStatus, Lab, NoteStatus, format_date, format_duration, format_quantity, relative_days,
    short_date, today, weekday_name,
};
use crate::theme::{self, Tone};

#[derive(Clone, Copy)]
enum Target {
    Note(u64),
    Protocol(u64),
    Culture(u64),
    Reagent(u64),
    Timers,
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

    for protocol in &lab.protocols {
        if let Some(run) = &protocol.run {
            alerts.push(Alert {
                tone: Tone::Accent,
                title: format!("{} — running", protocol.display_name()),
                detail: format!(
                    "Step {} of {} · {} elapsed",
                    run.step + 1,
                    protocol.steps.len().max(1),
                    format_duration(protocol.elapsed_secs(Local::now()))
                ),
                target: Target::Protocol(protocol.id),
            });
        }
    }

    for timer in &lab.timers {
        if timer.done && !timer.acknowledged {
            alerts.push(Alert {
                tone: Tone::Accent,
                title: format!("Timer finished — {}", timer.display_label()),
                detail: "Reset it or start another.".to_owned(),
                target: Target::Timers,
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

pub fn show(ui: &mut egui::Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::NONE
                .inner_margin(Margin::symmetric(26, 20))
                .show(ui, |ui| {
                    theme::cap_content(ui, 1120.0);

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

                    stats(ui, lab);

                    let width = ui.available_width();
                    if width < 820.0 {
                        alerts_card(ui, &alerts, st);
                        ui.add_space(14.0);
                        bench_card(ui, lab, st);
                        ui.add_space(14.0);
                        recent_card(ui, lab, st);
                    } else {
                        let left = (width * 0.62).max(420.0);
                        let right = (width - left - 16.0).max(260.0);
                        ui.horizontal_top(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(left);
                                alerts_card(ui, &alerts, st);
                                ui.add_space(14.0);
                                recent_card(ui, lab, st);
                            });
                            ui.add_space(16.0);
                            ui.vertical(|ui| {
                                ui.set_width(right);
                                bench_card(ui, lab, st);
                            });
                        });
                    }

                    if lab.cultures.is_empty()
                        || lab.protocols.is_empty()
                        || lab.reagents.is_empty()
                    {
                        ui.add_space(16.0);
                        gaps(ui, lab, st, dirty);
                    }
                });
        });
}

fn stats(ui: &mut egui::Ui, lab: &Lab) {
    let needs = lab.needs_passage();
    let low = lab.low_stock();
    let expiring = lab.expiring_soon();
    let running = lab.running_protocols();
    let expired = lab.expired();
    let flagged = low + expiring + expired > 0;
    let last = lab
        .notebook
        .iter()
        .map(|n| n.created)
        .max()
        .map(ago)
        .unwrap_or_else(|| "no entries".to_owned());

    let culture_note = if needs > 0 {
        format!("{needs} need passaging")
    } else {
        "all below split point".to_owned()
    };
    let reagent_note = if expired > 0 {
        format!("{low} low · {expiring} expiring · {expired} expired")
    } else if flagged {
        format!("{low} low · {expiring} expiring")
    } else {
        "stock levels fine".to_owned()
    };
    let protocol_note = if running > 0 {
        format!("{running} running")
    } else {
        "none running".to_owned()
    };
    let notebook_note = format!("last {last}");
    let culture_count = lab.cultures.len().to_string();
    let reagent_count = lab.reagents.len().to_string();
    let protocol_count = lab.protocols.len().to_string();
    let notebook_count = lab.notebook.len().to_string();

    ui.columns(4, |cols| {
        theme::stat(
            &mut cols[0],
            &culture_count,
            "Cell lines",
            &culture_note,
            if needs > 0 { Tone::Warn } else { Tone::Neutral },
        );
        theme::stat(
            &mut cols[1],
            &reagent_count,
            "Reagents",
            &reagent_note,
            if flagged { Tone::Warn } else { Tone::Neutral },
        );
        theme::stat(
            &mut cols[2],
            &protocol_count,
            "Protocols",
            &protocol_note,
            if running > 0 {
                Tone::Accent
            } else {
                Tone::Neutral
            },
        );
        theme::stat(
            &mut cols[3],
            &notebook_count,
            "Notebook entries",
            &notebook_note,
            Tone::Neutral,
        );
    });

    ui.add_space(14.0);
}

fn alerts_card(ui: &mut egui::Ui, alerts: &[Alert], st: &mut UiState) {
    let p = theme::palette(ui);
    theme::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new("Needs attention").size(14.0).color(p.text));
            ui.add_space(4.0);
            if !alerts.is_empty() {
                theme::badge(ui, &alerts.len().to_string(), Tone::Warn);
            }
        });
        ui.add_space(8.0);

        if alerts.is_empty() {
            ui.label(
                RichText::new(
                    "Nothing needs attention. No line is above 85% confluency, and no reagent expires in the next 30 days.",
                )
                .size(12.0)
                .color(p.muted),
            );
            return;
        }

        for (index, alert) in alerts.iter().take(7).enumerate() {
            if index > 0 {
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);
            }
            ui.horizontal(|ui| {
                ui.add_space(2.0);
                theme::dot(ui, theme::tone_fg(&p, alert.tone));
                ui.add_space(2.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(&alert.title).size(12.5).color(p.text));
                    ui.label(RichText::new(&alert.detail).size(11.0).color(p.muted));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(RichText::new("Open").size(11.0)))
                        .clicked()
                    {
                        match alert.target {
                            Target::Note(id) => {
                                st.view = View::Notebook;
                                st.selected_note = Some(id);
                                st.search.clear();
                            }
                            Target::Protocol(id) => {
                                st.view = View::Protocols;
                                st.selected_protocol = Some(id);
                                st.search.clear();
                            }
                            Target::Culture(id) => {
                                st.view = View::Culture;
                                st.selected_culture = Some(id);
                                st.search.clear();
                            }
                            Target::Reagent(id) => {
                                st.view = View::Inventory;
                                st.selected_reagent = Some(id);
                                st.search.clear();
                            }
                            Target::Timers => st.view = View::Timers,
                        }
                    }
                });
            });
        }
        if alerts.len() > 7 {
            ui.add_space(6.0);
            theme::caption(ui, &format!("{} more not shown", alerts.len() - 7));
        }
    });
}

fn bench_card(ui: &mut egui::Ui, lab: &Lab, st: &mut UiState) {
    let p = theme::palette(ui);
    theme::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("Now on the bench").size(14.0).color(p.text));
        ui.add_space(8.0);

        let now = Local::now();
        let mut any = false;

        for timer in &lab.timers {
            if timer.is_running() || timer.done {
                any = true;
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(timer.display_label())
                                .size(12.5)
                                .color(p.text),
                        );
                        ui.label(
                            RichText::new(if timer.done {
                                "finished".to_owned()
                            } else {
                                format!("{} left", format_duration(timer.remaining_secs(now)))
                            })
                            .size(10.5)
                            .color(if timer.done {
                                p.warn
                            } else {
                                p.muted
                            }),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format_duration(timer.remaining_secs(now)))
                                .size(15.0)
                                .monospace()
                                .color(p.text),
                        );
                    });
                });
                ui.add_space(4.0);
            }
        }

        for protocol in &lab.protocols {
            if let Some(run) = &protocol.run {
                any = true;
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(protocol.display_name())
                                .size(12.5)
                                .color(p.text),
                        );
                        ui.label(
                            RichText::new(format!(
                                "Step {} of {}",
                                run.step + 1,
                                protocol.steps.len().max(1)
                            ))
                            .size(10.5)
                            .color(p.muted),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format_duration(protocol.elapsed_secs(now)))
                                .size(13.0)
                                .monospace()
                                .color(p.accent),
                        );
                    });
                });
                ui.add_space(4.0);
            }
        }

        if !any {
            ui.label(
                RichText::new("No timer or protocol run is active.")
                    .size(12.0)
                    .color(p.muted),
            );
            ui.add_space(8.0);
        }

        ui.separator();
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button("Timers").clicked() {
                st.view = View::Timers;
            }
            if ui.button("Protocols").clicked() {
                st.view = View::Protocols;
                st.search.clear();
            }
        });
    });
}

fn recent_card(ui: &mut egui::Ui, lab: &Lab, st: &mut UiState) {
    let p = theme::palette(ui);
    let mut notes: Vec<_> = lab.notebook.iter().collect();
    notes.sort_by(|a, b| b.date.cmp(&a.date).then(b.created.cmp(&a.created)));

    theme::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new("Recent entries").size(14.0).color(p.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(egui::Button::new(RichText::new("Open notebook").size(11.0)))
                    .clicked()
                {
                    st.view = View::Notebook;
                    st.search.clear();
                }
            });
        });
        ui.add_space(6.0);

        if notes.is_empty() {
            ui.label(
                RichText::new("Nothing written yet. Start with what you did today.")
                    .size(12.0)
                    .color(p.muted),
            );
            return;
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
                st.view = View::Notebook;
                st.selected_note = Some(note.id);
                st.search.clear();
            }
        }
    });
}

fn gaps(ui: &mut egui::Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let p = theme::palette(ui);
    let mut items: Vec<(&str, &str, &str)> = Vec::new();
    if lab.cultures.is_empty() {
        items.push((
            "Add a cell line",
            "Track passage, confluency and feeding for each line you keep in culture.",
            "culture",
        ));
    }
    if lab.reagents.is_empty() {
        items.push((
            "Add a reagent",
            "Lots, locations and expiry dates, so nothing runs out mid-experiment.",
            "reagent",
        ));
    }
    if lab.protocols.is_empty() {
        items.push((
            "Write a protocol",
            "Turn a repeated procedure into timed, checkable steps.",
            "protocol",
        ));
    }
    if items.is_empty() {
        return;
    }

    theme::soft_panel(ui, |ui| {
        ui.label(
            RichText::new("Fill in the rest of the bench")
                .size(13.0)
                .color(p.text),
        );
        ui.add_space(6.0);
        for (title, body, kind) in items {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).size(12.0).color(p.text));
                    ui.label(RichText::new(body).size(11.0).color(p.muted));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Add").clicked() {
                        match kind {
                            "culture" => actions::new_culture(lab, st),
                            "reagent" => actions::new_reagent(lab, st),
                            _ => actions::new_protocol(lab, st),
                        }
                        *dirty = true;
                    }
                });
            });
        }
    });
}

fn onboarding(ui: &mut egui::Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let p = theme::palette(ui);
    theme::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("Set up the bench").size(16.0).color(p.text));
        ui.add_space(3.0);
        ui.label(
            RichText::new(
                "LabTools keeps the daily record, the procedures and the stock that supports them. Start with whichever is most useful today.",
            )
            .size(12.5)
            .color(p.muted),
        );
        ui.add_space(14.0);

        let rows = [
            (
                "01",
                "Cell culture",
                "A line, its medium, passage number and confluency.",
            ),
            (
                "02",
                "Protocol",
                "A procedure broken into timed steps you can run.",
            ),
            (
                "03",
                "Notebook entry",
                "What you did, what you used, what happened.",
            ),
        ];
        for (number, title, body) in rows {
            ui.horizontal(|ui| {
                ui.label(RichText::new(number).size(11.0).monospace().color(p.muted));
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).size(12.5).color(p.text));
                    ui.label(RichText::new(body).size(11.0).color(p.muted));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(4.0);
                    let label = match number {
                        "01" => "Add line",
                        "02" => "New protocol",
                        _ => "Write entry",
                    };
                    if ui.button(label).clicked() {
                        match number {
                            "01" => actions::new_culture(lab, st),
                            "02" => actions::new_protocol(lab, st),
                            _ => actions::new_note(lab, st),
                        }
                        *dirty = true;
                    }
                });
            });
            ui.add_space(4.0);
        }

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Want to see a populated lab first?")
                    .size(11.5)
                    .color(p.muted),
            );
            if ui.button("Load example lab").clicked() {
                st.load_example_confirm = true;
            }
        });
    });
}

fn ago(dt: chrono::DateTime<Local>) -> String {
    let secs = (Local::now() - dt).num_seconds().max(0);
    if secs < 60 {
        "just now".to_owned()
    } else if secs < 3600 {
        format!("{} min ago", secs / 60)
    } else if secs < 86_400 {
        format!("{} h ago", secs / 3600)
    } else {
        format!("{} days ago", secs / 86_400)
    }
}

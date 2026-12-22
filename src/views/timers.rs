//! Bench timers that keep running while you do something else.

use chrono::{Duration, Local};
use egui::{RichText, vec2};

use crate::actions;
use crate::app::UiState;
use crate::model::{BenchTimer, format_duration};
use crate::theme::{self, Tone};

pub fn show(ui: &mut egui::Ui, lab: &mut crate::model::Lab, st: &mut UiState, dirty: &mut bool) {
    let mut start_request = false;
    let mut remove_request = None;
    let now = Local::now();

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(26, 20))
                .show(ui, |ui| {
                    theme::cap_content(ui, 1000.0);
                    let p = theme::palette(ui);

                    theme::page_header(
                        ui,
                        "Timers",
                        "Bench timers keep counting while you work elsewhere in the app.",
                        |ui| {
                            if !lab.timers.is_empty()
                                && theme::primary_button(ui, "New timer").clicked()
                            {
                                st.timer_form = !st.timer_form;
                            }
                        },
                    );

                    let finished: Vec<String> = lab
                        .timers
                        .iter()
                        .filter(|t| t.done && !t.acknowledged)
                        .map(|t| t.display_label().to_owned())
                        .collect();
                    if !finished.is_empty() {
                        theme::soft_panel(ui, |ui| {
                            ui.horizontal(|ui| {
                                theme::dot(ui, p.warn);
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} finished",
                                            finished.join(", ")
                                        ))
                                        .size(12.5)
                                        .color(p.warn),
                                    );
                                    ui.label(
                                        RichText::new("Reset the timer or dismiss this notice.")
                                            .size(11.0)
                                            .color(p.muted),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button("Dismiss").clicked() {
                                            for timer in &mut lab.timers {
                                                if timer.done {
                                                    timer.acknowledged = true;
                                                }
                                            }
                                            *dirty = true;
                                        }
                                    },
                                );
                            });
                        });
                        ui.add_space(12.0);
                    }

                    if st.timer_form {
                        theme::card(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new("Start a timer").size(13.0).color(p.text));
                            ui.add_space(6.0);
                            ui.horizontal_top(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_width(260.0);
                                    theme::text(ui, "Label", &mut st.timer_label);
                                });
                                ui.add_space(10.0);
                                ui.vertical(|ui| {
                                    ui.set_width(115.0);
                                    ui.label(
                                        RichText::new("Minutes").size(11.0).color(p.muted),
                                    );
                                    ui.add_space(1.0);
                                    ui.add(
                                        egui::DragValue::new(&mut st.timer_minutes)
                                            .range(0..=1440)
                                            .suffix(" min"),
                                    );
                                });
                                ui.add_space(6.0);
                                ui.vertical(|ui| {
                                    ui.set_width(100.0);
                                    ui.label(
                                        RichText::new("Seconds").size(11.0).color(p.muted),
                                    );
                                    ui.add_space(1.0);
                                    ui.add(
                                        egui::DragValue::new(&mut st.timer_seconds)
                                            .range(0..=59)
                                            .suffix(" s"),
                                    );
                                });
                                ui.add_space(10.0);
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new("Presets").size(11.0).color(p.muted),
                                    );
                                    ui.add_space(1.0);
                                    ui.horizontal(|ui| {
                                        for minutes in [1u32, 5, 10, 15, 30] {
                                            if ui.small_button(format!("{minutes} min")).clicked()
                                            {
                                                st.timer_minutes = minutes;
                                                st.timer_seconds = 0;
                                            }
                                        }
                                    });
                                });
                            });
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                let secs = st.timer_minutes * 60 + st.timer_seconds;
                                let button = egui::Button::new(
                                    RichText::new("Start timer").size(12.5).color(p.on_accent),
                                )
                                .fill(p.accent)
                                .min_size(vec2(0.0, 28.0));
                                if ui
                                    .add_enabled(secs > 0, button)
                                    .on_disabled_hover_text("Set a duration above zero")
                                    .clicked()
                                {
                                    start_request = true;
                                }
                                if ui.button("Cancel").clicked() {
                                    st.timer_form = false;
                                }
                                ui.label(
                                    RichText::new("No sound: the timer shows in the sidebar count and Overview.")
                                        .size(10.5)
                                        .color(p.muted),
                                );
                            });
                        });
                        ui.add_space(14.0);
                    }

                    if lab.timers.is_empty() {
                        if theme::empty_state(
                            ui,
                            "No timers running",
                            "Incubations, spins, blocking steps. Set one here and keep working.",
                            "New timer",
                        ) {
                            st.timer_form = true;
                        }
                    } else {
                        let ids: Vec<u64> = lab.timers.iter().map(|t| t.id).collect();
                        let columns = if ui.available_width() < 680.0 { 1 } else { 2 };
                        ui.columns(columns, |cols| {
                            for (index, id) in ids.iter().enumerate() {
                                let col = &mut cols[index % columns];
                                if let Some(position) =
                                    lab.timers.iter().position(|t| t.id == *id)
                                {
                                    let timer = &mut lab.timers[position];
                                    timer_card(col, timer, now, dirty, &mut remove_request);
                                    col.add_space(10.0);
                                }
                            }
                        });
                    }
                });
        });

    if start_request {
        let secs = st.timer_minutes * 60 + st.timer_seconds;
        if secs > 0 {
            let label = if st.timer_label.trim().is_empty() {
                if secs % 60 == 0 {
                    format!("{} min timer", secs / 60)
                } else {
                    format!("{secs} s timer")
                }
            } else {
                st.timer_label.trim().to_owned()
            };
            let id = actions::add_timer(lab, label, secs);
            if let Some(timer) = lab.timers.iter_mut().find(|t| t.id == id) {
                timer.start(now);
            }
            st.timer_label.clear();
            st.timer_minutes = 5;
            st.timer_seconds = 0;
            st.timer_form = false;
            *dirty = true;
        }
    }

    if let Some(timer_id) = remove_request {
        st.confirm_timer = Some(timer_id);
    }
    if let Some(timer_id) = st.confirm_timer {
        let mut open = true;
        if theme::confirm(
            ui.ctx(),
            "delete-timer",
            &mut open,
            "Remove this timer?",
            "The countdown is discarded. This does not affect experiments.",
            "Remove timer",
        ) {
            lab.timers.retain(|t| t.id != timer_id);
            st.confirm_timer = None;
            *dirty = true;
        } else if !open {
            st.confirm_timer = None;
        }
    }

    if lab.timers.iter().any(BenchTimer::is_running) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(500));
    }
}

fn extend(timer: &mut BenchTimer, secs: u32) {
    timer.add_seconds(secs);
    if let Some(end) = timer.ends_at {
        timer.ends_at = Some(end + Duration::seconds(secs as i64));
    } else {
        timer.paused_secs = timer.paused_secs.saturating_add(secs);
    }
}

fn timer_menu(
    ui: &mut egui::Ui,
    timer: &mut BenchTimer,
    dirty: &mut bool,
    remove_request: &mut Option<u64>,
) {
    ui.set_min_width(170.0);
    if !timer.done && ui.button("Add one minute").clicked() {
        extend(timer, 60);
        *dirty = true;
        ui.close();
    }
    if ui.button("Reset").clicked() {
        timer.reset();
        *dirty = true;
        ui.close();
    }
    ui.separator();
    if ui.button("Remove timer").clicked() {
        *remove_request = Some(timer.id);
        ui.close();
    }
}

fn timer_card(
    ui: &mut egui::Ui,
    timer: &mut BenchTimer,
    now: chrono::DateTime<Local>,
    dirty: &mut bool,
    remove_request: &mut Option<u64>,
) {
    let p = theme::palette(ui);
    let remaining = timer.remaining_secs(now);
    let duration = timer.duration_secs.max(1) as f64;
    let fraction = (1.0 - remaining as f64 / duration).clamp(0.0, 1.0);

    theme::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let response = ui.add(
                egui::TextEdit::singleline(&mut timer.label)
                    .frame(egui::Frame::NONE)
                    .desired_width((ui.available_width() - 90.0).max(60.0))
                    .font(egui::FontId::proportional(13.0))
                    .hint_text("Timer label"),
            );
            if response.changed() {
                *dirty = true;
            }
            response.context_menu(|ui| timer_menu(ui, timer, dirty, remove_request));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if timer.done {
                    theme::badge(ui, "Finished", Tone::Ok);
                } else if timer.is_running() {
                    theme::badge(ui, "Running", Tone::Accent);
                } else {
                    theme::badge(ui, "Paused", Tone::Neutral);
                }
            });
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            let clock = ui.label(
                RichText::new(format_duration(remaining))
                    .size(31.0)
                    .monospace()
                    .color(if timer.done {
                        p.ok
                    } else if timer.is_running() {
                        p.text
                    } else {
                        p.muted
                    }),
            );
            clock.context_menu(|ui| timer_menu(ui, timer, dirty, remove_request));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!(
                        "of {}",
                        format_duration(timer.duration_secs as i64)
                    ))
                    .size(10.5)
                    .color(p.muted),
                );
            });
        });
        let height = 8.0;
        let radius = egui::CornerRadius::same(4);
        let (track, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), height),
            egui::Sense::hover(),
        );
        if ui.is_rect_visible(track) {
            let painter = ui.painter();
            painter.rect_filled(track, radius, p.accent_soft);
            if fraction > 0.0 {
                let width = (track.width() * fraction as f32).max(height);
                let bar = egui::Rect::from_min_size(track.min, egui::vec2(width, height));
                painter.rect_filled(bar, radius, if timer.done { p.ok } else { p.accent });
            }
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if timer.is_running() {
                if ui.button("Pause").clicked() {
                    timer.pause(now);
                    *dirty = true;
                }
            } else if timer.done {
                let button =
                    egui::Button::new(RichText::new("Reset").size(12.0).color(p.on_accent))
                        .fill(p.accent);
                if ui.add(button).clicked() {
                    timer.reset();
                    *dirty = true;
                }
            } else {
                let button = egui::Button::new(
                    RichText::new(if timer.paused_secs == timer.duration_secs {
                        "Start"
                    } else {
                        "Resume"
                    })
                    .size(12.0)
                    .color(p.on_accent),
                )
                .fill(p.accent);
                if ui.add(button).clicked() {
                    timer.start(now);
                    *dirty = true;
                }
            }
            if !timer.done && ui.small_button("+1 min").clicked() {
                extend(timer, 60);
                *dirty = true;
            }
            if ui.small_button("Reset").clicked() {
                timer.reset();
                *dirty = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Remove").clicked() {
                    *remove_request = Some(timer.id);
                }
            });
        });
    });
}

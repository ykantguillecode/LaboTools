//! Bench timers that keep running while you do something else.

pub mod model;

use chrono::Local;
use egui::RichText;

use crate::format::format_duration;
use crate::lab::{Id, Lab};
use crate::theme::{self, SP_MD, SP_SM, T_READOUT};
use crate::timers::model::BenchTimer;
use crate::ui_state::UiState;
use crate::widgets;

/// The new-timer form and the pending removal. Never saved.
pub struct State {
    label: String,
    minutes: u32,
    seconds: u32,
    form: bool,
    confirm_remove: Option<Id>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            label: String::new(),
            minutes: 5,
            seconds: 0,
            form: false,
            confirm_remove: None,
        }
    }
}

impl State {
    pub fn modal_open(&self) -> bool {
        self.confirm_remove.is_some()
    }
}

/// Adds a countdown and starts it.
pub fn start(lab: &mut Lab, label: impl Into<String>, secs: u32, now: chrono::DateTime<Local>) {
    let id = lab.new_id();
    let label = label.into();
    let mut timer = BenchTimer {
        id,
        label: if label.trim().is_empty() {
            "Bench timer".to_owned()
        } else {
            label
        },
        duration_secs: secs,
        paused_secs: secs,
        ..Default::default()
    };
    timer.start(now);
    lab.timers.push(timer);
}

pub fn show(ui: &mut egui::Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let mut start_request = false;
    let mut remove_request = None;
    let now = Local::now();

    widgets::page(ui, 1000.0, |ui| {
        let p = theme::palette(ui);

        widgets::page_header(
            ui,
            "Timers",
            "Bench timers keep counting while you work elsewhere in the app.",
            |ui| {
                // With the form open, "Start timer" owns the fill.
                let clicked = if st.timers.form {
                    ui.button("New timer").clicked()
                } else {
                    widgets::primary_button(ui, "New timer").clicked()
                };
                if clicked {
                    st.timers.form = !st.timers.form;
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
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("{} finished", finished.join(", "))).color(p.warn));
                if ui.button("Dismiss").clicked() {
                    for timer in &mut lab.timers {
                        if timer.done {
                            timer.acknowledged = true;
                        }
                    }
                    *dirty = true;
                }
            });
            ui.add_space(SP_MD);
        }

        if st.timers.form {
            widgets::text(ui, "Label", &mut st.timers.label);
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::DragValue::new(&mut st.timers.minutes)
                        .range(0..=1440)
                        .suffix(" min"),
                );
                ui.add(
                    egui::DragValue::new(&mut st.timers.seconds)
                        .range(0..=59)
                        .suffix(" s"),
                );
                widgets::caption(ui, "Presets");
                for minutes in [1u32, 5, 10, 15, 30] {
                    if ui.button(format!("{minutes} min")).clicked() {
                        st.timers.minutes = minutes;
                        st.timers.seconds = 0;
                    }
                }
            });
            ui.horizontal(|ui| {
                let secs = st.timers.minutes * 60 + st.timers.seconds;
                let button = widgets::primary(ui, "Start timer");
                if ui
                    .add_enabled(secs > 0, button)
                    .on_disabled_hover_text("Set a duration above zero")
                    .clicked()
                {
                    start_request = true;
                }
                if ui.button("Cancel").clicked() {
                    st.timers.form = false;
                }
            });
            widgets::caption(
                ui,
                "No sound: the timer shows in the sidebar count and Overview.",
            );
            ui.add_space(SP_MD);
        }

        if lab.timers.is_empty() {
            widgets::caption(
                ui,
                "No timers yet. Incubations, spins, blocking steps: set one and keep working.",
            );
        } else {
            let columns = if ui.available_width() < 680.0 { 1 } else { 2 };
            ui.columns(columns, |cols| {
                for (index, timer) in lab.timers.iter_mut().enumerate() {
                    let col = &mut cols[index % columns];
                    timer_card(col, timer, now, dirty, &mut remove_request);
                    col.add_space(SP_SM);
                }
            });
        }
    });

    if start_request {
        let secs = st.timers.minutes * 60 + st.timers.seconds;
        if secs > 0 {
            let label = if st.timers.label.trim().is_empty() {
                if secs.is_multiple_of(60) {
                    format!("{} min timer", secs / 60)
                } else {
                    format!("{secs} s timer")
                }
            } else {
                st.timers.label.trim().to_owned()
            };
            start(lab, label, secs, now);
            st.timers.label.clear();
            st.timers.minutes = 5;
            st.timers.seconds = 0;
            st.timers.form = false;
            *dirty = true;
        }
    }

    if let Some(timer_id) = remove_request {
        st.timers.confirm_remove = Some(timer_id);
    }
    if let Some(timer_id) = st.timers.confirm_remove
        && let Some(confirmed) = widgets::confirm(
            ui.ctx(),
            "delete-timer",
            "Remove this timer?",
            "The countdown is discarded. This does not affect experiments.",
            "Remove timer",
        )
    {
        if confirmed {
            lab.timers.retain(|t| t.id != timer_id);
            *dirty = true;
        }
        st.timers.confirm_remove = None;
    }

    if lab.timers.iter().any(BenchTimer::is_running) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(500));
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
        timer.add_seconds(60);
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

    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let response = ui.add(
                egui::TextEdit::singleline(&mut timer.label)
                    .frame(egui::Frame::NONE)
                    .desired_width((ui.available_width() - 90.0).max(60.0))
                    .font(egui::TextStyle::Body)
                    .hint_text("Timer label"),
            );
            if response.changed() {
                *dirty = true;
            }
            response.context_menu(|ui| timer_menu(ui, timer, dirty, remove_request));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (text, color) = if timer.done {
                    ("Finished", p.ok)
                } else if timer.is_running() {
                    ("Running", p.accent)
                } else {
                    ("Paused", p.muted)
                };
                widgets::small(ui, text, color);
            });
        });
        ui.horizontal(|ui| {
            let clock = ui.label(
                RichText::new(format_duration(remaining))
                    .size(T_READOUT)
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
                widgets::small(
                    ui,
                    format!("of {}", format_duration(timer.duration_secs as i64)),
                    p.muted,
                );
            });
        });
        let height = 8.0;
        let radius = theme::RADIUS;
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
        ui.add_space(SP_SM);
        ui.horizontal(|ui| {
            if timer.is_running() {
                if ui.button("Pause").clicked() {
                    timer.pause(now);
                    *dirty = true;
                }
            } else if !timer.done {
                let label = if timer.paused_secs == timer.duration_secs {
                    "Start"
                } else {
                    "Resume"
                };
                if ui.button(label).clicked() {
                    timer.start(now);
                    *dirty = true;
                }
            }
            if !timer.done && ui.button("+1 min").clicked() {
                timer.add_seconds(60);
                *dirty = true;
            }
            if ui.button("Reset").clicked() {
                timer.reset();
                *dirty = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Remove").clicked() {
                    *remove_request = Some(timer.id);
                }
            });
        });
    });
}

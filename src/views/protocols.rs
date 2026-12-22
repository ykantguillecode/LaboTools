//! Procedure library with timed, checkable runs.

use chrono::Local;
use egui::{RichText, vec2};

use crate::actions;
use crate::app::UiState;
use crate::model::{Lab, Protocol, ProtocolStep, format_duration};
use crate::theme::{self, Tone};

pub fn show(ui: &mut egui::Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    if st
        .selected_protocol
        .is_some_and(|id| lab.protocols.iter().all(|p| p.id != id))
    {
        st.selected_protocol = None;
    }
    if st.selected_protocol.is_none() {
        st.selected_protocol = lab.protocols.iter().max_by_key(|p| p.updated).map(|p| p.id);
    }

    let mut wanted = st.selected_protocol;
    let mut search = st.search.clone();
    let mut new_clicked = false;
    let mut row_delete = None;

    egui::Panel::left("protocol-list")
        .resizable(true)
        .default_size(306.0)
        .size_range(250.0..=420.0)
        .frame(theme::list_frame(ui))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Protocols").size(19.0).color(theme::palette(ui).text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::primary_button(ui, "New").clicked() {
                        new_clicked = true;
                    }
                });
            });
            ui.add_space(6.0);
            theme::search(ui, &mut search, "Search procedures");
            ui.add_space(6.0);

            let needle = search.trim().to_lowercase();
            let mut protocols: Vec<&Protocol> = lab
                .protocols
                .iter()
                .filter(|p| {
                    needle.is_empty()
                        || p.name.to_lowercase().contains(&needle)
                        || p.category.to_lowercase().contains(&needle)
                        || p.description.to_lowercase().contains(&needle)
                })
                .collect();
            protocols.sort_by_key(|p| p.name.to_lowercase());

            theme::caption(
                ui,
                &format!("{} procedures", protocols.len()),
            );
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if protocols.is_empty() {
                        ui.add_space(10.0);
                        if lab.protocols.is_empty() {
                            if theme::empty_state(
                                ui,
                                "No protocols yet",
                                "Write the procedure once, run it with step timers, and keep the details out of your head.",
                                "Write a protocol",
                            ) {
                                new_clicked = true;
                            }
                        } else {
                            ui.label(
                                RichText::new("No protocol matches this search.")
                                    .size(12.0)
                                    .color(theme::palette(ui).muted),
                            );
                        }
                        return;
                    }

                    for protocol in protocols {
                        let p = theme::palette(ui);
                        let meta = if protocol.steps.is_empty() {
                            format!("{} · no steps", protocol.category)
                        } else {
                            format!(
                                "{} · {} steps · {} min",
                                protocol.category,
                                protocol.steps.len(),
                                protocol.total_minutes()
                            )
                        };
                        let right = if protocol.run.is_some() {
                            Some(("Running", p.accent))
                        } else {
                            None
                        };
                        let response = theme::list_item(
                            ui,
                            ("protocol", protocol.id),
                            protocol.display_name(),
                            &meta,
                            right,
                            wanted == Some(protocol.id),
                        );
                        if response.clicked() {
                            wanted = Some(protocol.id);
                        }
                        let name = protocol.display_name().to_owned();
                        response.context_menu(|ui| {
                            ui.set_min_width(180.0);
                            if ui.button("Open protocol").clicked() {
                                wanted = Some(protocol.id);
                                ui.close();
                            }
                            if ui.button("Copy name").clicked() {
                                ui.ctx().copy_text(name.clone());
                                ui.close();
                            }
                            ui.separator();
                            if ui.button("Delete protocol").clicked() {
                                row_delete = Some(protocol.id);
                                ui.close();
                            }
                        });
                    }
                });
        });

    st.search = search;
    st.selected_protocol = wanted;
    if let Some(id) = row_delete {
        st.confirm_protocol = Some(id);
    }
    if new_clicked {
        actions::new_protocol(lab, st);
        *dirty = true;
    }

    let Some(id) = st.selected_protocol else {
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(28, 24))
            .show(ui, |ui| {
                theme::empty_state(
                    ui,
                    "No protocol selected",
                    "Pick a procedure from the list, or write a new one.",
                    "New protocol",
                );
            });
        return;
    };

    let mut add_step = false;
    let mut remove_step = None;
    let mut delete_requested = false;
    let mut timer_request = None;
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
                    let Some(index) = lab.protocols.iter().position(|p| p.id == id) else {
                        return;
                    };
                    let protocol = &mut lab.protocols[index];
                    let running = protocol.run.is_some();

                    let title_response = ui.add(
                        egui::TextEdit::singleline(&mut protocol.name)
                            .font(theme::display(22.0))
                            .frame(egui::Frame::NONE)
                            .desired_width(f32::INFINITY)
                            .hint_text("Protocol name"),
                    );
                    if title_response.changed() {
                        protocol.updated = Local::now();
                        *dirty = true;
                    }
                    if request_focus {
                        title_response.request_focus();
                        request_focus = false;
                    }

                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        if !protocol.category.trim().is_empty() {
                            theme::badge(ui, &protocol.category, Tone::Neutral);
                        }
                        if !protocol.steps.is_empty() {
                            theme::badge(
                                ui,
                                &format!("{} min total", protocol.total_minutes()),
                                Tone::Neutral,
                            );
                        }
                        if running {
                            theme::badge(ui, "Running", Tone::Accent);
                        }
                    });
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(8.0);

                    theme::field_row(ui, &[240.0, 320.0], 10.0, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(240.0);
                            if theme::text(ui, "Category", &mut protocol.category) {
                                protocol.updated = Local::now();
                                *dirty = true;
                            }
                        });
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.set_width(320.0);
                            theme::caption(
                                ui,
                                &format!("Updated {}", protocol.updated.format("%d %b %Y")),
                            );
                        });
                    });

                    if theme::multiline(ui, "Description", &mut protocol.description, 3) {
                        protocol.updated = Local::now();
                        *dirty = true;
                    }

                    ui.add_space(4.0);
                    run_panel(ui, protocol, &mut timer_request, dirty);
                    ui.add_space(16.0);

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Steps").size(14.0).color(p.text));
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui.button("Add step").clicked() {
                                    add_step = true;
                                }
                            },
                        );
                    });
                    ui.add_space(6.0);

                    if protocol.steps.is_empty() {
                        theme::soft_panel(ui, |ui| {
                            ui.label(
                                RichText::new("No steps yet. Add the first step so this protocol can be run.")
                                    .size(12.0)
                                    .color(p.muted),
                            );
                        });
                    }

                    let run_snapshot = protocol
                        .run
                        .as_ref()
                        .map(|run| (run.step, run.done.clone()));
                    for (step_index, step) in protocol.steps.iter_mut().enumerate() {
                        let current = run_snapshot
                            .as_ref()
                            .is_some_and(|(active, _)| *active == step_index);
                        let completed = run_snapshot
                            .as_ref()
                            .and_then(|(_, done)| done.get(step_index).copied())
                            .unwrap_or(false);
                        let step_frame = egui::Frame::NONE
                            .fill(if current { p.accent_soft } else { egui::Color32::TRANSPARENT })
                            .corner_radius(egui::CornerRadius::same(6))
                            .inner_margin(egui::Margin::symmetric(8, 8));

                        ui.push_id(("step", step.id), |ui| {
                            step_frame.show(ui, |ui| {
                                ui.horizontal_top(|ui| {
                                    ui.vertical(|ui| {
                                        let (marker, _) = ui.allocate_exact_size(
                                            vec2(14.0, 16.0),
                                            egui::Sense::hover(),
                                        );
                                        if completed {
                                            let c = marker.center() + vec2(-0.5, 0.5);
                                            ui.painter().add(egui::Shape::line(
                                                vec![
                                                    c + vec2(-4.5, -0.5),
                                                    c + vec2(-1.2, 3.8),
                                                    c + vec2(5.0, -4.5),
                                                ],
                                                egui::Stroke::new(1.7, p.ok),
                                            ));
                                        } else {
                                            ui.painter().text(
                                                marker.center(),
                                                egui::Align2::CENTER_CENTER,
                                                format!("{:02}", step_index + 1),
                                                egui::FontId::monospace(11.0),
                                                p.muted,
                                            );
                                        }
                                        ui.add_space(8.0);
                                    });
                                    ui.vertical(|ui| {
                                        ui.set_width((ui.available_width() - 150.0).max(200.0));
                                        if ui
                                            .add(
                                                egui::TextEdit::singleline(&mut step.title)
                                                    .desired_width(f32::INFINITY)
                                                    .hint_text("Step title"),
                                            )
                                            .changed()
                                        {
                                            protocol.updated = Local::now();
                                            *dirty = true;
                                        }
                                        if ui
                                            .add(
                                                egui::TextEdit::multiline(&mut step.detail)
                                                    .desired_width(f32::INFINITY)
                                                    .desired_rows(2)
                                                    .hint_text("What to do, volumes, temperatures, cautions"),
                                            )
                                            .changed()
                                        {
                                            protocol.updated = Local::now();
                                            *dirty = true;
                                        }
                                    });
                                    ui.add_space(6.0);
                                    ui.vertical(|ui| {
                                        ui.set_width(130.0);
                                        if ui
                                            .add(
                                                egui::DragValue::new(&mut step.minutes)
                                                    .range(0..=600)
                                                    .speed(0.5)
                                                    .suffix(" min"),
                                            )
                                            .changed()
                                        {
                                            protocol.updated = Local::now();
                                            *dirty = true;
                                        }
                                        ui.add_space(2.0);
                                        if ui
                                            .add(egui::Button::new(
                                                RichText::new("Remove").size(10.5),
                                            ))
                                            .clicked()
                                        {
                                            remove_step = Some(step_index);
                                        }
                                    });
                                });
                            });
                        });
                        ui.add_space(6.0);
                    }

                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        theme::caption(
                            ui,
                            "Step durations feed the run timer. Changes save automatically.",
                        );
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if theme::danger_button(ui, "Delete protocol").clicked() {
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

    if add_step {
        let step_id = lab.new_id();
        if let Some(protocol) = lab.protocols.iter_mut().find(|p| p.id == id) {
            protocol.steps.push(ProtocolStep {
                id: step_id,
                title: String::new(),
                detail: String::new(),
                minutes: 5,
            });
            protocol.updated = Local::now();
            *dirty = true;
        }
    }
    if let Some(step_index) = remove_step {
        if let Some(protocol) = lab.protocols.iter_mut().find(|p| p.id == id) {
            if step_index < protocol.steps.len() {
                protocol.steps.remove(step_index);
                if let Some(run) = &mut protocol.run {
                    run.step = run.step.min(protocol.steps.len().saturating_sub(1));
                    run.done.truncate(protocol.steps.len());
                }
                protocol.updated = Local::now();
                *dirty = true;
            }
        }
    }
    if let Some((label, secs)) = timer_request {
        let timer_id = actions::add_timer(lab, label, secs);
        if let Some(timer) = lab.timers.iter_mut().find(|t| t.id == timer_id) {
            timer.start(Local::now());
        }
        st.view = crate::app::View::Timers;
        *dirty = true;
    }
    if delete_requested {
        st.confirm_protocol = Some(id);
    }
    if let Some(protocol_id) = st.confirm_protocol {
        let mut open = true;
        if theme::confirm(
            ui.ctx(),
            "delete-protocol",
            &mut open,
            "Delete this protocol?",
            "The steps and any run in progress will be removed.",
            "Delete protocol",
        ) {
            lab.protocols.retain(|p| p.id != protocol_id);
            st.selected_protocol = None;
            st.confirm_protocol = None;
            *dirty = true;
        } else if !open {
            st.confirm_protocol = None;
        }
    }
}

fn run_panel(
    ui: &mut egui::Ui,
    protocol: &mut Protocol,
    timer_request: &mut Option<(String, u32)>,
    dirty: &mut bool,
) {
    let p = theme::palette(ui);
    let now = Local::now();

    if protocol.run.is_none() {
        theme::soft_panel(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Ready to run").size(12.5).color(p.text));
                    ui.label(
                        RichText::new("One step at a time, with the elapsed time kept for you.")
                            .size(11.0)
                            .color(p.muted),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let enabled = !protocol.steps.is_empty();
                    let button = egui::Button::new(
                        RichText::new("Start protocol")
                            .size(12.5)
                            .color(p.on_accent),
                    )
                    .fill(p.accent)
                    .min_size(vec2(0.0, 28.0));
                    if ui
                        .add_enabled(enabled, button)
                        .on_disabled_hover_text("Add at least one step first")
                        .clicked()
                    {
                        protocol.start_run(now);
                        protocol.updated = now;
                        *dirty = true;
                    }
                });
            });
        });
        return;
    }

    let elapsed_total = protocol.elapsed_secs(now);
    let step_elapsed = protocol.step_elapsed_secs(now);
    let step_index = protocol.run.as_ref().map(|r| r.step).unwrap_or(0);
    let step_count = protocol.steps.len();
    let (step_title, step_minutes, step_detail) = protocol
        .current_step()
        .map(|s| (s.title.clone(), s.minutes, s.detail.clone()))
        .unwrap_or_else(|| ("Protocol complete".to_owned(), 0, String::new()));
    let over = step_minutes > 0 && step_elapsed > (step_minutes as i64 * 60);

    theme::card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    theme::badge(
                        ui,
                        &format!("Step {} of {}", step_index + 1, step_count.max(1)),
                        Tone::Accent,
                    );
                    theme::badge(
                        ui,
                        &format!("{} total", format_duration(elapsed_total)),
                        Tone::Neutral,
                    );
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(if step_title.trim().is_empty() {
                        "Untitled step"
                    } else {
                        &step_title
                    })
                    .size(14.0)
                    .color(p.text),
                );
                if !step_detail.trim().is_empty() {
                    ui.label(RichText::new(step_detail).size(11.5).color(p.muted));
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(format_duration(step_elapsed))
                            .size(24.0)
                            .monospace()
                            .color(if over { p.warn } else { p.text }),
                    );
                    ui.label(
                        RichText::new(if step_minutes == 0 {
                            "no target".to_owned()
                        } else if over {
                            format!("over {} min", step_minutes)
                        } else {
                            format!("target {} min", step_minutes)
                        })
                        .size(10.5)
                        .color(if over { p.warn } else { p.muted }),
                    );
                });
            });
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let last = step_index + 1 >= step_count;
            if theme::primary_button(ui, if last { "Finish protocol" } else { "Next step" })
                .clicked()
            {
                protocol.advance_run(now);
                protocol.updated = now;
                *dirty = true;
            }
            if ui.button("Start step timer").clicked() && step_minutes > 0 {
                *timer_request = Some((step_title.clone(), step_minutes.saturating_mul(60)));
            }
            if ui.button("Stop run").clicked() {
                protocol.run = None;
                protocol.updated = now;
                *dirty = true;
            }
        });
    });

    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(1000));
}

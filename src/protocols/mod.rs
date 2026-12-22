//! Procedure library with timed, checkable runs.

pub mod model;

use chrono::Local;
use egui::{RichText, Ui, vec2};

use crate::actions;
use crate::app::UiState;
use crate::format::format_duration;
use crate::lab::Lab;
use crate::protocols::model::{Protocol, ProtocolStep};
use crate::theme::{self, SP_SM, SP_XS, T_LABEL, T_READOUT, T_SECTION, Tone};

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

    theme::list_panel(ui, "protocol-list").show(ui, |ui| {
            new_clicked = theme::list_header(ui, "Protocols", false);
            theme::search(ui, &mut search, "Search procedures");
            ui.add_space(SP_SM);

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

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if protocols.is_empty() {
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
                            theme::caption(ui, "No protocol matches this search.");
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
        theme::detail(ui, |ui| {
            if theme::empty_state(
                ui,
                "No protocol selected",
                "Pick a procedure from the list, or write a new one.",
                "New protocol",
            ) {
                actions::new_protocol(lab, st);
                *dirty = true;
            }
        });
        return;
    };

    let mut add_step = false;
    let mut remove_step = None;
    let mut delete_requested = false;
    let mut timer_request = None;
    let focus = st.focus_title == Some(id);
    let editing = st.editing_steps == Some(id);
    let mut toggle_editing = false;

    theme::detail(ui, |ui| {
        let Some(protocol) = lab.protocols.iter_mut().find(|p| p.id == id) else {
            return;
        };
        let now = Local::now();
        let running = protocol.run.is_some();
        let mut changed = false;
        let mut start = false;

        let has_steps = !protocol.steps.is_empty();
        changed |= theme::record_header(ui, &mut protocol.name, "Protocol name", focus, |ui| {
            delete_requested = theme::more_menu(ui, "Delete protocol");
            if !running {
                let button = theme::primary(ui, "Start protocol");
                start = ui
                    .add_enabled(has_steps, button)
                    .on_disabled_hover_text("Add at least one step first")
                    .clicked();
            }
        });
        if start {
            protocol.start_run(now);
            changed = true;
        }

        let mut facts = vec![(
            format!("Updated {}", protocol.updated.format("%d %b %Y")),
            Tone::Neutral,
        )];
        if has_steps {
            facts.push((
                format!("{} min total", protocol.total_minutes()),
                Tone::Neutral,
            ));
        }
        theme::meta(ui, &facts);
        ui.add_space(SP_SM);

        theme::pair(ui, |cols| {
            changed |= theme::text(&mut cols[0], "Category", &mut protocol.category);
        });
        changed |= theme::multiline(ui, "Description", &mut protocol.description, 3);

        if protocol.run.is_some() {
            run_panel(ui, protocol, &mut timer_request, dirty);
        }

        theme::section(ui, "Steps");
        ui.horizontal(|ui| {
            let label = if editing {
                "Done editing"
            } else {
                "Edit steps"
            };
            toggle_editing = ui.button(label).clicked();
            if editing {
                add_step = ui.button("Add step").clicked();
            }
        });
        ui.add_space(SP_XS);
        if protocol.steps.is_empty() {
            theme::caption(
                ui,
                "No steps yet. Add the first step so this protocol can be run.",
            );
        }

        let run = protocol.run.as_ref().map(|r| (r.step, r.done.clone()));
        for (index, step) in protocol.steps.iter_mut().enumerate() {
            let current = run.as_ref().is_some_and(|(active, _)| *active == index);
            let completed = run
                .as_ref()
                .and_then(|(_, done)| done.get(index).copied())
                .unwrap_or(false);
            ui.push_id(("step", step.id), |ui| {
                ui.horizontal_top(|ui| {
                    marker(ui, index, completed, current);
                    ui.vertical(|ui| {
                        if editing {
                            changed |= ui
                                .add(
                                    egui::TextEdit::singleline(&mut step.title)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("Step title"),
                                )
                                .changed();
                            changed |= ui
                                .add(
                                    egui::TextEdit::multiline(&mut step.detail)
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(2)
                                        .hint_text("What to do, volumes, temperatures, cautions"),
                                )
                                .changed();
                            ui.horizontal(|ui| {
                                changed |= ui
                                    .add(
                                        egui::DragValue::new(&mut step.minutes)
                                            .range(0..=600)
                                            .speed(0.5)
                                            .suffix(" min"),
                                    )
                                    .changed();
                                if ui.button("Remove").clicked() {
                                    remove_step = Some(index);
                                }
                            });
                        } else {
                            let title = if step.title.trim().is_empty() {
                                "Untitled step"
                            } else {
                                &step.title
                            };
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(title).font(theme::display(T_SECTION)));
                                if step.minutes > 0 {
                                    theme::caption(ui, &format!("{} min", step.minutes));
                                }
                            });
                            if !step.detail.trim().is_empty() {
                                ui.label(&step.detail);
                            }
                        }
                    });
                });
            });
            ui.add_space(SP_SM);
        }

        if changed {
            protocol.updated = now;
            *dirty = true;
        }
    });

    if toggle_editing {
        st.editing_steps = (!editing).then_some(id);
    }
    if st.focus_title == Some(id) {
        st.focus_title = None;
    }

    if add_step {
        let step_id = lab.new_id();
        if let Some(protocol) = lab.protocols.iter_mut().find(|p| p.id == id) {
            protocol.add_step(ProtocolStep {
                id: step_id,
                title: String::new(),
                detail: String::new(),
                minutes: 5,
            });
            protocol.updated = Local::now();
            *dirty = true;
        }
    }
    if let Some(step_index) = remove_step
        && let Some(protocol) = lab.protocols.iter_mut().find(|p| p.id == id)
    {
        protocol.remove_step(step_index);
        protocol.updated = Local::now();
        *dirty = true;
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

/// Step number, or a tick once done; the running step is in the accent colour.
fn marker(ui: &mut Ui, index: usize, completed: bool, current: bool) {
    let p = theme::palette(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(24.0, 20.0), egui::Sense::hover());
    if current {
        ui.painter().rect_filled(rect, theme::RADIUS, p.accent_soft);
    }
    if completed {
        let c = rect.center() + vec2(-0.5, 0.5);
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
            rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("{:02}", index + 1),
            egui::FontId::monospace(T_LABEL),
            if current { p.accent } else { p.muted },
        );
    }
}

fn run_panel(
    ui: &mut Ui,
    protocol: &mut Protocol,
    timer_request: &mut Option<(String, u32)>,
    dirty: &mut bool,
) {
    let p = theme::palette(ui);
    let now = Local::now();
    let elapsed_total = protocol.elapsed_secs(now);
    let step_elapsed = protocol.step_elapsed_secs(now);
    let step_index = protocol.run.as_ref().map(|r| r.step).unwrap_or(0);
    let step_count = protocol.steps.len();
    let (step_title, step_minutes, step_detail) = protocol
        .current_step()
        .map(|s| (s.title.clone(), s.minutes, s.detail.clone()))
        .unwrap_or_else(|| ("Protocol complete".to_owned(), 0, String::new()));
    let over = step_minutes > 0 && step_elapsed > (step_minutes as i64 * 60);

    theme::section(ui, "Running");
    theme::caption(
        ui,
        &format!(
            "Step {} of {}, {} total",
            step_index + 1,
            step_count.max(1),
            format_duration(elapsed_total)
        ),
    );
    ui.label(
        RichText::new(if step_title.trim().is_empty() {
            "Untitled step"
        } else {
            &step_title
        })
        .font(theme::display(T_SECTION)),
    );
    if !step_detail.trim().is_empty() {
        ui.label(step_detail);
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(format_duration(step_elapsed))
                .size(T_READOUT)
                .monospace()
                .color(if over { p.warn } else { p.text }),
        );
        let target = if step_minutes == 0 {
            "no target".to_owned()
        } else if over {
            format!("over the {step_minutes} min target")
        } else {
            format!("target {step_minutes} min")
        };
        ui.label(
            RichText::new(target)
                .size(T_LABEL)
                .color(if over { p.warn } else { p.muted }),
        );
    });

    ui.horizontal_wrapped(|ui| {
        let last = step_index + 1 >= step_count;
        if theme::primary_button(ui, if last { "Finish protocol" } else { "Next step" }).clicked() {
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

    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(1000));
}

//! Procedure library with timed, checkable runs.

pub use severo_core::protocols::model;

use crate::widgets::{Needle, RowAction};
use chrono::Local;
use egui::{RichText, Ui, vec2};

use crate::format::{format_date, format_duration, or_unnamed};
use crate::lab::{Id, Lab};
use crate::protocols::model::{Protocol, ProtocolStep};
use crate::theme::{self, SP_SM, SP_XS, T_LABEL, T_READOUT, T_SECTION, Tone};
use crate::timers;
use crate::ui_state::{UiState, View};
use crate::widgets;

/// Never saved.
#[derive(Default)]
pub struct State {
    selected: Option<Id>,
    /// The protocol whose steps are shown as inputs rather than as text.
    editing_steps: Option<Id>,
    confirm_delete: Option<Id>,
}

impl State {
    pub fn modal_open(&self) -> bool {
        self.confirm_delete.is_some()
    }

    pub fn clear_selection(&mut self) {
        self.selected = None;
        self.editing_steps = None;
        self.confirm_delete = None;
    }
}

pub fn open(st: &mut UiState, id: Id) {
    st.view = View::Protocols;
    st.protocols.selected = Some(id);
}

pub fn create(lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let id = lab.new_id();
    let step = ProtocolStep {
        id: lab.new_id(),
        ..Default::default()
    };
    lab.protocols.push(Protocol {
        id,
        steps: vec![step],
        ..Protocol::default()
    });
    open(st, id);
    st.created(id);
    // A new procedure has nothing to read yet.
    st.protocols.editing_steps = Some(id);
    *dirty = true;
}

pub fn show(ui: &mut egui::Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    widgets::ensure_selected(
        &mut st.protocols.selected,
        |id| lab.protocols.iter().any(|p| p.id == id),
        || lab.protocols.iter().max_by_key(|p| p.updated).map(|p| p.id),
    );

    let mut new_clicked = false;

    widgets::list_panel(ui, "protocol-list").show(ui, |ui| {
            new_clicked = widgets::list_header(ui, "Protocols", false);
            widgets::search(ui, &mut st.search, "Search procedures");
            ui.add_space(SP_SM);

            let needle = Needle::new(&st.search);
            let mut protocols: Vec<&Protocol> = lab
                .protocols
                .iter()
                .filter(|p| needle.matches(&[&p.name, &p.category, &p.description]))
                .collect();
            protocols.sort_by_key(|p| p.name.to_lowercase());

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if protocols.is_empty() {
                        if lab.protocols.is_empty() {
                            if widgets::empty_state(
                                ui,
                                "No protocols yet",
                                "Write the procedure once, run it with step timers, and keep the details out of your head.",
                                "Write a protocol",
                            ) {
                                new_clicked = true;
                            }
                        } else {
                            widgets::caption(ui, "No protocol matches this search.");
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
                        let response = widgets::list_item(
                            ui,
                            ("protocol", protocol.id),
                            protocol.display_name(),
                            &meta,
                            right,
                            st.protocols.selected == Some(protocol.id),
                        );
                        let mut action = None;
                        if response.clicked() {
                            action = Some(RowAction::Open);
                        }
                        response.context_menu(|ui| {
                            ui.set_min_width(180.0);
                            action = widgets::record_menu(
                                ui,
                                "Open protocol",
                                "Copy name",
                                protocol.display_name(),
                                "Delete protocol",
                            )
                            .or(action);
                        });
                        match action {
                            Some(RowAction::Open) => st.protocols.selected = Some(protocol.id),
                            Some(RowAction::Delete) => {
                                st.protocols.confirm_delete = Some(protocol.id)
                            }
                            None => {}
                        }
                    }
                });
        });

    if new_clicked {
        create(lab, st, dirty);
    }

    let Some(id) = st.protocols.selected else {
        widgets::detail(ui, |ui| {
            if widgets::empty_state(
                ui,
                "No protocol selected",
                "Pick a procedure from the list, or write a new one.",
                "New protocol",
            ) {
                create(lab, st, dirty);
            }
        });
        return;
    };

    let mut add_step = false;
    let mut remove_step = None;
    let mut timer_request = None;
    let mut changed = false;
    let mut finished = None;
    let focus = st.take_focus(id);
    let editing = st.protocols.editing_steps == Some(id);
    let mut toggle_editing = false;

    widgets::detail(ui, |ui| {
        let Some(protocol) = lab.protocols.iter_mut().find(|p| p.id == id) else {
            return;
        };
        let now = Local::now();
        let running = protocol.run.is_some();
        let mut start = false;

        let has_steps = !protocol.steps.is_empty();
        changed |= widgets::record_header(ui, &mut protocol.name, "Protocol name", focus, |ui| {
            if widgets::more_menu(ui, "Delete protocol") {
                st.protocols.confirm_delete = Some(id);
            }
            if !running {
                let button = widgets::primary(ui, "Start protocol");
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
            format!("Updated {}", format_date(protocol.updated.date_naive())),
            Tone::Neutral,
        )];
        if has_steps {
            facts.push((
                format!("{} min total", protocol.total_minutes()),
                Tone::Neutral,
            ));
        }
        widgets::meta(ui, &facts);
        ui.add_space(SP_SM);

        changed |= widgets::pair(
            ui,
            |ui| widgets::text(ui, "Category", &mut protocol.category),
            |_| false,
        );
        changed |= widgets::multiline(ui, "Description", &mut protocol.description, 3);

        if protocol.run.is_some() {
            let started = protocol.run.as_ref().map(|r| r.started);
            let (edited, timer, completed) = run_panel(ui, protocol);
            if completed {
                finished = started;
            }
            changed |= edited;
            timer_request = timer;
        }

        widgets::section(ui, "Steps");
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
            widgets::caption(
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
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(step.display_title())
                                        .font(theme::display(T_SECTION)),
                                );
                                if step.minutes > 0 {
                                    widgets::caption(ui, &format!("{} min", step.minutes));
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
    });

    if toggle_editing {
        st.protocols.editing_steps = (!editing).then_some(id);
    }

    let new_step = add_step.then(|| ProtocolStep {
        id: lab.new_id(),
        minutes: 5,
        ..ProtocolStep::default()
    });
    if let Some(protocol) = lab.protocols.iter_mut().find(|p| p.id == id) {
        if let Some(step) = new_step {
            protocol.add_step(step);
            changed = true;
        }
        if let Some(index) = remove_step {
            protocol.remove_step(index);
            changed = true;
        }
        if changed {
            protocol.updated = Local::now();
            *dirty = true;
        }
    }
    // Stopping a run leaves no entry; only finishing it does.
    if let Some(started) = finished
        && lab.record_protocol_run(id, started, Local::now()).is_some()
    {
        st.notify("Entry added to the notebook");
        *dirty = true;
    }
    if let Some((label, secs)) = timer_request {
        timers::start(lab, label, secs, Local::now());
        st.view = View::Timers;
        *dirty = true;
    }
    if let Some(protocol_id) = st.protocols.confirm_delete
        && let Some(confirmed) = widgets::confirm(
            ui.ctx(),
            "delete-protocol",
            "Delete this protocol?",
            "The steps and any run in progress will be removed.",
            "Delete protocol",
        )
    {
        if confirmed {
            lab.delete_protocol(protocol_id);
            st.protocols.selected = None;
            *dirty = true;
        }
        st.protocols.confirm_delete = None;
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

/// The run in progress. Returns whether it changed the protocol, the step
/// timer asked for, and whether the last step was just finished.
fn run_panel(ui: &mut Ui, protocol: &mut Protocol) -> (bool, Option<(String, u32)>, bool) {
    let mut changed = false;
    let mut completed = false;
    let mut timer_request = None;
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

    widgets::section(ui, "Running");
    widgets::caption(
        ui,
        &format!(
            "Step {} of {}, {} total",
            step_index + 1,
            step_count.max(1),
            format_duration(elapsed_total)
        ),
    );
    widgets::progress(
        ui,
        ("run", protocol.id),
        protocol.run.as_ref().map_or(0.0, |r| r.step as f32) / step_count.max(1) as f32,
    );
    ui.label(
        RichText::new(or_unnamed(&step_title, "Untitled step")).font(theme::display(T_SECTION)),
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
        widgets::small(ui, target, if over { p.warn } else { p.muted });
    });

    ui.horizontal_wrapped(|ui| {
        let last = step_index + 1 >= step_count;
        if widgets::primary_button(ui, if last { "Finish protocol" } else { "Next step" }).clicked()
        {
            protocol.advance_run(now);
            completed = protocol.run.is_none();
            changed = true;
        }
        if ui.button("Start step timer").clicked() && step_minutes > 0 {
            timer_request = Some((step_title.clone(), step_minutes.saturating_mul(60)));
        }
        if ui.button("Stop run").clicked() {
            protocol.run = None;
            changed = true;
        }
    });

    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(1000));
    (changed, timer_request, completed)
}

//! First-run setup: name, look, areas, and an empty or example lab.
//! Nothing is written until the last step or Skip; closing half-way asks again.

use egui::{Align, Key, Layout, Modifiers, RichText, Sense, vec2};

use crate::motion;
use crate::session::Session;
use crate::settings;
use crate::theme::{self, SP_LG, SP_MD, SP_SM, T_LABEL};
use crate::widgets;

const STEPS: usize = 4;

#[derive(Default)]
pub struct State {
    /// 0-based.
    pub step: usize,
    /// Counts step changes, so each arrival fades in once.
    epoch: u32,
    example: bool,
}

impl State {
    pub fn at(step: usize) -> Self {
        Self {
            step: step.min(STEPS - 1),
            ..Self::default()
        }
    }
}

fn button(ui: &mut egui::Ui, label: &str, primary: bool) -> bool {
    let b = if primary {
        widgets::primary(ui, label)
    } else {
        egui::Button::new(label.to_owned()).min_size(vec2(0.0, 28.0))
    };
    ui.add(b).clicked()
}

/// Draws the assistant in place of the app; `wizard` becomes `None` when done.
pub fn show(ui: &mut egui::Ui, session: &mut Session, wizard: &mut Option<State>) {
    let Some(state) = wizard.as_mut() else { return };
    let p = theme::palette(ui);

    // Taken first, so a focused button does not act on the same key.
    let (enter, esc) = ui.input_mut(|i| {
        (
            i.consume_key(Modifiers::NONE, Key::Enter),
            i.consume_key(Modifiers::NONE, Key::Escape),
        )
    });
    let (mut next, mut back, mut skip) = (enter, false, esc);

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(p.bg))
        .show(ui, |ui| {
            if state.epoch > 0 {
                ui.set_opacity(motion::fade_in(ui.ctx(), ("wizard", state.epoch)));
            }
            widgets::page(ui, 520.0, |ui| {
                ui.add_space(SP_LG * 2.0);
                progress(ui, state.step);
                ui.add_space(SP_SM);
                let (title, sub) = match state.step {
                    0 => ("Welcome to Severo", "Name your lab. You can change anything later in Settings."),
                    1 => ("Make it yours", "Changes show right away."),
                    2 => ("What do you work on?", "Hides what you do not need from the sidebar."),
                    _ => ("Start with", "Pick how the lab begins."),
                };
                widgets::page_header(ui, title, sub, |_| {});
                let mut changed = false;
                match state.step {
                    0 => {
                        widgets::text(ui, "Lab name", &mut session.lab.name);
                        widgets::caption(ui, "Shown in the title bar and on the Today screen.");
                    }
                    1 => settings::look_form(ui, &mut session.lab.settings, &mut changed),
                    2 => {
                        settings::areas_form(ui, &mut session.lab.settings, &mut changed);
                        widgets::caption(ui, "Data and shortcuts are never removed.");
                    }
                    _ => {
                        widgets::tabs(
                            ui,
                            &mut state.example,
                            &[(false, "Empty lab"), (true, "Example lab")],
                        );
                        widgets::caption(
                            ui,
                            if state.example {
                                "A small lab with entries, protocols and stocks to look around. Clear it in Settings."
                            } else {
                                "Nothing in it yet. Press Ctrl+N for your first notebook entry."
                            },
                        );
                    }
                }
                ui.add_space(SP_LG * 2.0);
                ui.horizontal(|ui| {
                    skip |= button(ui, "Skip setup", false);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let last = state.step == STEPS - 1;
                        next |= button(ui, if last { "Start" } else { "Next" }, true);
                        if state.step > 0 {
                            back |= button(ui, "Back", false);
                        }
                    });
                });
                ui.add_space(SP_SM);
                widgets::caption(ui, "Enter continues, Esc skips.");
            });
        });

    if skip {
        session.finish_setup(false);
        *wizard = None;
    } else if next && state.step == STEPS - 1 {
        session.finish_setup(state.example);
        *wizard = None;
    } else if next || back {
        state.step = if next { state.step + 1 } else { state.step - 1 };
        state.epoch += 1;
    }
}

/// Step n of N, as dots and words.
fn progress(ui: &mut egui::Ui, step: usize) {
    let p = theme::palette(ui);
    ui.horizontal(|ui| {
        for i in 0..STEPS {
            let (rect, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
            let on = motion::strength(ui.ctx(), ui.id().with(("dot", i)), i <= step);
            ui.painter()
                .circle_filled(rect.center(), 4.0, p.line.lerp_to_gamma(p.accent, on));
        }
        ui.add_space(SP_MD);
        ui.label(
            RichText::new(format!("Step {} of {STEPS}", step + 1))
                .size(T_LABEL)
                .color(p.muted),
        );
    });
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use egui::Key;

    use crate::app::Severo;
    use crate::session::Session;
    use crate::test_window::{H, click, exists, inputs, keys_plain, scratch, type_into, window};

    fn first_run(path: PathBuf, legacy: Option<&std::path::Path>, demo: bool) -> bool {
        Session::open(path, legacy, demo).first_run
    }

    /// A window that behaves as the real one does on launch.
    fn launch(path: &std::path::Path) -> H<'static> {
        let mut app = Severo::for_test(path, false);
        app.start_wizard_if_first_run();
        window(app, egui::vec2(1200.0, 900.0))
    }

    #[test]
    fn only_a_brand_new_lab_asks() {
        let path = scratch("wiz-new");
        assert!(first_run(path.clone(), None, false));
        assert!(!first_run(path.clone(), None, true), "demo");

        let mut h = launch(&path);
        click(&mut h, "Skip setup", 0);
        drop(h);
        assert!(!first_run(path.clone(), None, false), "existing data");

        let corrupt = scratch("wiz-corrupt");
        std::fs::write(&corrupt, "{ half").unwrap();
        assert!(!first_run(corrupt, None, false), "load error");

        let old = scratch("wiz-old");
        std::fs::write(&old, r#"{"schema": 2, "name": "old"}"#).unwrap();
        let new = scratch("wiz-migrated").with_file_name("new/lab.json");
        assert!(!first_run(new, Some(&old), false), "migrated");
    }

    #[test]
    fn closing_half_way_asks_again_and_skip_does_not() {
        let path = scratch("wiz-half");
        let mut h = launch(&path);
        assert!(exists(&h, "Step 1 of 4"));
        click(&mut h, "Next", 0);
        assert!(exists(&h, "Step 2 of 4"));
        drop(h);
        assert!(!path.exists());
        assert!(first_run(path.clone(), None, false));
    }

    #[test]
    fn the_chosen_look_and_example_are_kept() {
        let path = scratch("wiz-flow");
        let mut h = launch(&path);
        assert_eq!(inputs(&h), 1);
        type_into(&mut h, 0, "Bench 7");
        keys_plain(&mut h, Key::Enter);
        click(&mut h, "Dark", 0);
        assert!(h.state().session.lab.settings.theme == crate::lab::ThemeChoice::Dark);
        click(&mut h, "Next", 0);
        click(&mut h, "Proteins", 0);
        click(&mut h, "Next", 0);
        assert!(exists(&h, "Step 4 of 4"));
        click(&mut h, "Example lab", 0);
        click(&mut h, "Start", 0);
        assert!(h.state().wizard.is_none());
        drop(h);

        assert!(!first_run(path.clone(), None, false));
        let lab = crate::storage::load(&path).unwrap().unwrap();
        assert_eq!(lab.name, "Bench 7");
        assert_eq!(lab.settings.theme, crate::lab::ThemeChoice::Dark);
        assert!(!lab.settings.areas.proteins && lab.settings.areas.cells);
        assert!(!lab.notebook.is_empty(), "the example lab came along");
    }
}

//! Application shell: top bar, menus, navigation, autosave, status line.

use std::path::{Path, PathBuf};
use std::time::Instant;

use chrono::Local;
use egui::{Align, Layout, Margin, RichText, vec2};

use crate::calculators::{self, CalcTab};
use crate::format::format_time;
use crate::lab::ThemeChoice;
use crate::session::{SaveStatus, Session};
use crate::snapshot::Snapshot;
use crate::theme::{self, Tone};
use crate::ui_state::{AppDialog, MOD, Shortcut, UiState, View};
use crate::widgets;
use crate::window::{self, ResizeDrag};
use crate::{culture, dashboard, inventory, notebook, plates, protocols, settings, stocks, timers};

#[derive(Default)]
pub struct Launch {
    pub demo: bool,
    pub snapshot: Option<PathBuf>,
    pub view: Option<String>,
    pub theme: Option<ThemeChoice>,
    pub size: Option<[f32; 2]>,
}

pub const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

pub struct LabTools {
    pub session: Session,
    pub state: UiState,
    applied_theme: ThemeChoice,
    last_title: String,
    /// Closing was stopped because the last changes could not be saved.
    close_blocked: bool,
    quit_unsaved: bool,
    snapshot: Option<Snapshot>,
    resize: Option<ResizeDrag>,
}

impl LabTools {
    pub fn new(cc: &eframe::CreationContext<'_>, launch: Launch) -> Self {
        let mut app = Self::open(crate::session::data_path(), launch.demo);
        if let Some(theme) = launch.theme {
            app.session.lab.settings.theme = theme;
        }
        if let Some(view) = launch.view.as_deref().and_then(View::from_key) {
            app.state.view = view;
        }
        theme::apply(&cc.egui_ctx, app.session.lab.settings.theme);
        app.applied_theme = app.session.lab.settings.theme;
        app.snapshot = launch.snapshot.map(Snapshot::new);
        app
    }

    fn open(path: PathBuf, demo: bool) -> Self {
        let session = Session::open(path, demo);
        let applied_theme = session.lab.settings.theme;
        Self {
            session,
            state: UiState::default(),
            applied_theme,
            last_title: String::new(),
            close_blocked: false,
            quit_unsaved: false,
            snapshot: None,
            resize: None,
        }
    }

    fn save_now(&mut self) {
        let message = self.session.save_now();
        self.state.notify(message);
    }

    fn ensure_theme(&mut self, ctx: &egui::Context) {
        if self.session.lab.settings.theme != self.applied_theme {
            theme::apply(ctx, self.session.lab.settings.theme);
            self.applied_theme = self.session.lab.settings.theme;
        }
    }

    fn ensure_title(&mut self, ctx: &egui::Context) {
        let title = format!("LabTools — {}", self.session.lab.display_name());
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
    }

    fn open_calc(&mut self, tab: CalcTab) {
        self.state.view = View::Calculators;
        self.state.calc.tab = tab;
    }

    fn start_timer(&mut self, label: &str, secs: u32) {
        timers::start(&mut self.session.lab, label, secs, Local::now());
        self.state.view = View::Timers;
        self.session.dirty = true;
    }

    /// Shows what a lab-replacing action did; the old selections go with the
    /// old lab.
    fn replaced(&mut self, outcome: Result<&'static str, String>) {
        match outcome {
            Ok(message) => {
                self.state.clear_selection();
                self.state.notify(message);
            }
            Err(err) => self.state.notify(err),
        }
    }

    fn load_example(&mut self) {
        let outcome = self.session.load_example();
        self.replaced(outcome);
    }

    fn clear_data(&mut self) {
        let outcome = self.session.clear();
        self.replaced(outcome);
    }

    fn restore(&mut self, backup: &Path) {
        let outcome = self.session.restore(backup);
        self.replaced(outcome);
    }

    fn export_backup(&mut self) {
        let message = self.session.export_backup();
        self.state.notify(message);
    }

    fn handle_shortcuts(&mut self, ui: &mut egui::Ui) {
        if Shortcut::SAVE.pressed(ui) {
            self.save_now();
        }
        if Shortcut::SIDEBAR.pressed(ui) {
            self.state.sidebar_hidden = !self.state.sidebar_hidden;
        }
        if Shortcut::PREFERENCES.pressed(ui) {
            self.state.view = View::Settings;
        }
        if !self.state.modal_open() && Shortcut::NEW_ENTRY.pressed(ui) {
            notebook::create(
                &mut self.session.lab,
                &mut self.state,
                &mut self.session.dirty,
            );
        }

        if !self.state.modal_open() {
            // Settings has its own shortcut, above, which works over dialogs.
            for view in View::all().filter(|v| *v != View::Settings) {
                if view.shortcut().pressed(ui) {
                    self.state.view = view;
                }
            }
        }
    }

    /// The window is undecorated, so this bar is the title bar: dragging it moves
    /// the window, double-clicking maximizes, and the controls on the right
    /// minimize, maximize and close it.
    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui);
        egui::Panel::top("titlebar")
            .exact_size(40.0)
            .frame(
                egui::Frame::NONE
                    .fill(p.panel)
                    .stroke(egui::Stroke::new(1.0, p.line))
                    .inner_margin(Margin::symmetric(12, 0)),
            )
            .show(ui, |ui| {
                window::drag_bar(ui);

                ui.horizontal_centered(|ui| {
                    let (mark, _) = ui.allocate_exact_size(vec2(12.0, 12.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        egui::Rect::from_center_size(mark.center(), egui::Vec2::splat(9.0)),
                        egui::CornerRadius::same(2),
                        p.accent,
                    );
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new("LabTools")
                            .font(theme::display(15.0))
                            .color(p.text),
                    );
                    ui.label(RichText::new("·").color(p.line));
                    let lab = widgets::elide(
                        ui,
                        self.session.lab.display_name(),
                        &egui::FontId::proportional(theme::T_LABEL),
                        160.0,
                    );
                    widgets::small(ui, lab, p.muted);

                    ui.add_space(theme::SP_MD);
                    egui::MenuBar::new().ui(ui, |ui| {
                        self.menus(ui);
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        window::buttons(ui);
                        ui.add_space(theme::SP_MD);
                        self.save_indicator(ui);
                    });
                });
            });
    }

    fn resize_edges(&mut self, ui: &mut egui::Ui) {
        if window::resize_edges(ui, &mut self.resize) {
            self.state
                .notify("The left edge can't resize this window — drag the right or bottom edge.");
        }
    }

    /// The one place the save state shows. After a failure, clicking retries.
    fn save_indicator(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui);
        let status = self.session.status();
        let (text, tone) = match status {
            SaveStatus::Failed(_) => ("Save failed".to_owned(), Tone::Bad),
            SaveStatus::Off => ("Saving off".to_owned(), Tone::Bad),
            SaveStatus::Example => ("Example data, not saved".to_owned(), Tone::Neutral),
            SaveStatus::Unsaved => ("Unsaved".to_owned(), Tone::Warn),
            SaveStatus::Saved(at) => (format!("Saved {}", format_time(at)), Tone::Neutral),
            SaveStatus::NotSaved => ("Not saved yet".to_owned(), Tone::Neutral),
        };
        // Painted at an exact width: the title bar lays out right-to-left, and a
        // nested layout there would take the window buttons' space.
        let color = theme::tone_fg(&p, tone);
        let galley = ui.painter().layout_no_wrap(
            text.clone(),
            egui::FontId::proportional(theme::T_LABEL),
            color,
        );
        let sense = if matches!(status, SaveStatus::Failed(_)) {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 14.0, 26.0), sense);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text.as_str()));
        ui.painter()
            .circle_filled(egui::pos2(rect.left() + 3.0, rect.center().y), 2.5, color);
        ui.painter().galley(
            egui::pos2(rect.left() + 11.0, rect.center().y - galley.size().y / 2.0),
            galley,
            color,
        );
        if let SaveStatus::Failed(err) = status {
            let clicked = response
                .on_hover_text(format!("{err}\nClick to try again."))
                .clicked();
            if clicked {
                self.save_now();
            }
        }
    }

    fn menu_item(ui: &mut egui::Ui, label: &str, shortcut: Option<&str>) -> bool {
        let mut button = egui::Button::new(label)
            .frame(false)
            .min_size(vec2(ui.available_width(), 0.0));
        if let Some(shortcut) = shortcut {
            button = button.shortcut_text(shortcut);
        }
        ui.add(button).clicked()
    }

    fn menus(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("File", |ui| {
            ui.set_min_width(210.0);
            if Self::menu_item(ui, "New notebook entry", Some(&Shortcut::NEW_ENTRY.hint())) {
                notebook::create(
                    &mut self.session.lab,
                    &mut self.state,
                    &mut self.session.dirty,
                );
                ui.close();
            }
            if Self::menu_item(ui, "New protocol", None) {
                protocols::create(
                    &mut self.session.lab,
                    &mut self.state,
                    &mut self.session.dirty,
                );
                ui.close();
            }
            if Self::menu_item(ui, "New plate", None) {
                plates::create(
                    &mut self.session.lab,
                    &mut self.state,
                    &mut self.session.dirty,
                );
                ui.close();
            }
            if Self::menu_item(ui, "New cell line", None) {
                culture::create(
                    &mut self.session.lab,
                    &mut self.state,
                    &mut self.session.dirty,
                );
                ui.close();
            }
            if Self::menu_item(ui, "New reagent", None) {
                inventory::create(
                    &mut self.session.lab,
                    &mut self.state,
                    &mut self.session.dirty,
                );
                ui.close();
            }
            ui.separator();
            if Self::menu_item(ui, "Save now", Some(&Shortcut::SAVE.hint())) {
                self.save_now();
                ui.close();
            }
            if Self::menu_item(ui, "Export backup", None) {
                self.export_backup();
                ui.close();
            }
            ui.separator();
            if Self::menu_item(ui, "Quit", None) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });

        ui.menu_button("Edit", |ui| {
            ui.set_min_width(200.0);
            if Self::menu_item(ui, "Preferences", Some(&Shortcut::PREFERENCES.hint())) {
                self.state.view = View::Settings;
                ui.close();
            }
            ui.menu_button("Theme", |ui| {
                for choice in ThemeChoice::ALL {
                    if ui
                        .selectable_value(
                            &mut self.session.lab.settings.theme,
                            choice,
                            choice.label(),
                        )
                        .changed()
                    {
                        self.session.dirty = true;
                        ui.close();
                    }
                }
            });
            ui.separator();
            if Self::menu_item(ui, "Clear search", None) {
                self.state.search.clear();
                ui.close();
            }
        });

        ui.menu_button("View", |ui| {
            ui.set_min_width(220.0);
            for view in View::all() {
                if Self::menu_item(ui, view.label(), Some(&view.shortcut().hint())) {
                    self.state.view = view;
                    ui.close();
                }
            }
            ui.separator();
            if Self::menu_item(ui, "Toggle sidebar", Some(&Shortcut::SIDEBAR.hint())) {
                self.state.sidebar_hidden = !self.state.sidebar_hidden;
                ui.close();
            }
            if Self::menu_item(ui, "Keyboard shortcuts", None) {
                self.state.dialog = Some(AppDialog::Shortcuts);
                ui.close();
            }
        });

        ui.menu_button("Tools", |ui| {
            ui.set_min_width(220.0);
            // Built from the tab list, so the menu and the calculator screen can
            // never drift apart in names or in what is reachable.
            ui.menu_button("Calculators", |ui| {
                for tab in CalcTab::all() {
                    if Self::menu_item(ui, tab.label(), None) {
                        self.open_calc(tab);
                        ui.close();
                    }
                }
            });
            ui.separator();
            if Self::menu_item(ui, "Start a 5-minute timer", None) {
                self.start_timer("5 min", 300);
                ui.close();
            }
            if Self::menu_item(ui, "Start a 15-minute timer", None) {
                self.start_timer("15 min", 900);
                ui.close();
            }
        });

        ui.menu_button("Help", |ui| {
            ui.set_min_width(220.0);
            if Self::menu_item(ui, "Keyboard shortcuts", None) {
                self.state.dialog = Some(AppDialog::Shortcuts);
                ui.close();
            }
            if Self::menu_item(ui, "Load example lab", None) {
                self.state.dialog = Some(AppDialog::LoadExample);
                ui.close();
            }
            ui.separator();
            if Self::menu_item(ui, "About LabTools", None) {
                self.state.dialog = Some(AppDialog::About);
                ui.close();
            }
        });
    }

    fn nav(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui);
        let needs_passage = self.session.lab.needs_passage();
        let low = self.session.lab.low_stock();
        let timers_done = self
            .session
            .lab
            .timers
            .iter()
            .filter(|t| t.unseen())
            .count();
        let width = if ui.ctx().content_rect().width() < theme::COMPACT_BELOW {
            168.0
        } else {
            200.0
        };

        egui::Panel::left("nav")
            .resizable(false)
            .exact_size(width)
            .frame(
                egui::Frame::NONE
                    .fill(p.panel)
                    .inner_margin(Margin::symmetric(8, 8)),
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::SP_XS / 2.0;
                let mut chosen = None;
                let mut item = |ui: &mut egui::Ui, view: View, alerts: usize| {
                    if widgets::nav_item(ui, view.label(), alerts, self.state.view == view)
                        .on_hover_text(view.shortcut().hint())
                        .clicked()
                    {
                        chosen = Some(view);
                    }
                };
                for (title, views) in View::SECTIONS {
                    ui.add_space(theme::SP_MD);
                    widgets::caption(ui, title);
                    for &view in views {
                        let alerts = match view {
                            View::Culture => needs_passage,
                            View::Inventory => low,
                            View::Timers => timers_done,
                            _ => 0,
                        };
                        item(ui, view, alerts);
                    }
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    item(ui, View::Settings, 0);
                    ui.separator();
                });
                if let Some(view) = chosen {
                    self.state.view = view;
                    self.state.search.clear();
                }
            });
    }

    /// Passing messages, floating so no screen has to reserve a row for them.
    fn toast(&self, ctx: &egui::Context) {
        let Some((message, until)) = &self.state.toast else {
            return;
        };
        if Instant::now() >= *until {
            return;
        }
        egui::Area::new(egui::Id::unique("toast"))
            .anchor(
                egui::Align2::RIGHT_BOTTOM,
                vec2(-theme::SP_LG, -theme::SP_LG),
            )
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_max_width(420.0);
                    ui.label(message);
                });
            });
    }

    fn load_error_banner(&self, ui: &mut egui::Ui) {
        let Some(err) = self.session.load_error() else {
            return;
        };
        let p = theme::palette(ui);
        egui::Panel::top("load-error")
            .frame(
                egui::Frame::NONE
                    .fill(p.bg)
                    .inner_margin(Margin::symmetric(14, 8)),
            )
            .show(ui, |ui| {
                widgets::small(ui, err, p.bad);
                widgets::small(ui, "Saving is off: nothing you do here will be kept. Fix the problem above, then restart LabTools.", p.bad);
            });
    }

    /// What the settings screen asked for, if it was the one shown.
    fn central(&mut self, ui: &mut egui::Ui) -> Option<settings::Request> {
        let p = theme::palette(ui);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(p.bg))
            .show(ui, |ui| {
                let st = &mut self.state;
                let path = self.session.path().to_path_buf();
                let lab = &mut self.session.lab;
                let dirty = &mut self.session.dirty;
                match st.view {
                    View::Overview => dashboard::show(ui, lab, st, dirty),
                    View::Notebook => notebook::show(ui, lab, st, dirty),
                    View::Protocols => protocols::show(ui, lab, st, dirty),
                    View::Plates => plates::show(ui, lab, st, dirty),
                    View::Culture => culture::show(ui, lab, st, dirty),
                    View::Inventory => inventory::show(ui, lab, st, dirty),
                    View::Stocks => stocks::show(ui, lab, st, dirty),
                    View::Timers => timers::show(ui, lab, st, dirty),
                    View::Calculators => calculators::show(ui, &mut st.calc),
                    View::Settings => return settings::show(ui, lab, st, dirty, &path),
                }
                None
            })
            .inner
    }

    fn modals(&mut self, ctx: &egui::Context) {
        match self.state.dialog.clone() {
            Some(AppDialog::LoadExample) => {
                if let Some(confirmed) = widgets::confirm(
                    ctx,
                    "load-example",
                    "Load the example lab?",
                    "This replaces everything currently in this lab with the example data. Export a backup first if you want to keep it.",
                    "Load example lab",
                ) {
                    if confirmed {
                        self.load_example();
                    }
                    self.state.dialog = None;
                }
            }
            Some(AppDialog::Restore(backup)) => {
                let name = backup.file_name().unwrap_or_default().to_string_lossy();
                if let Some(confirmed) = widgets::confirm(
                    ctx,
                    "restore-backup",
                    "Restore this backup?",
                    &format!(
                        "{name} replaces everything in this lab. The current lab is backed up first."
                    ),
                    "Restore",
                ) {
                    if confirmed {
                        self.restore(&backup);
                    }
                    self.state.dialog = None;
                }
            }
            Some(AppDialog::ClearData) => {
                if let Some(confirmed) = widgets::confirm(
                    ctx,
                    "reset-lab",
                    "Clear all lab data?",
                    "Every notebook entry, protocol, culture, reagent, stock and timer will be removed from this lab file. A backup is written first.",
                    "Clear all data",
                ) {
                    if confirmed {
                        self.clear_data();
                    }
                    self.state.dialog = None;
                }
            }
            _ => {}
        }
        if self.close_blocked {
            self.close_blocked_modal(ctx);
        }
        let open = match self.state.dialog {
            Some(AppDialog::Shortcuts) => shortcuts_modal(ctx),
            Some(AppDialog::About) => about_modal(ctx),
            _ => true,
        };
        if !open {
            self.state.dialog = None;
        }
    }

    fn close_blocked_modal(&mut self, ctx: &egui::Context) {
        let modal = egui::Modal::new(egui::Id::unique("close-blocked")).show(ctx, |ui| {
            let p = theme::palette(ui);
            ui.set_max_width(380.0);
            ui.label(
                RichText::new("Your changes are not saved")
                    .size(theme::T_TITLE)
                    .color(p.text),
            );
            ui.add_space(4.0);
            let err = self.session.error().unwrap_or_default();
            widgets::small(ui, err, p.muted);
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if widgets::primary_button(ui, "Try again").clicked() {
                    self.session.persist();
                    if !self.session.dirty {
                        self.close_blocked = false;
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                if widgets::danger_button(ui, "Quit without saving").clicked() {
                    self.quit_unsaved = true;
                    self.close_blocked = false;
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
        if modal.should_close() {
            self.close_blocked = false;
        }
    }

    fn tick_timers(&mut self) {
        let now = Local::now();
        let mut changed = false;
        for timer in &mut self.session.lab.timers {
            changed |= timer.tick(now);
        }
        if changed {
            self.state.notify("A timer finished");
            self.session.dirty = true;
        }
    }

    fn autosave(&mut self, ctx: &egui::Context) {
        if let Some(wait) = self.session.autosave() {
            ctx.request_repaint_after(wait);
        }
    }
}

impl LabTools {
    /// The whole shell, independent of the windowing layer.
    pub fn ui_root(&mut self, ui: &mut egui::Ui) {
        self.ensure_theme(ui.ctx());
        self.ensure_title(ui.ctx());
        self.tick_timers();
        self.handle_shortcuts(ui);

        self.top_bar(ui);
        self.load_error_banner(ui);
        if !self.state.sidebar_hidden {
            self.nav(ui);
        }
        let request = self.central(ui);
        self.resize_edges(ui);
        self.toast(ui.ctx());
        self.modals(ui.ctx());

        if ui.ctx().input(|i| i.viewport().close_requested())
            && self.session.dirty
            && self.session.writable()
            && !self.quit_unsaved
        {
            self.session.persist();
            if self.session.dirty {
                self.close_blocked = true;
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
        }

        match request {
            Some(settings::Request::Save) => self.save_now(),
            Some(settings::Request::ExportBackup) => self.export_backup(),
            None => {}
        }
        self.autosave(ui.ctx());

        if self.state.toast.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(500));
            if let Some((_, until)) = &self.state.toast
                && Instant::now() >= *until
            {
                self.state.toast = None;
            }
        }

        Snapshot::step(&mut self.snapshot, ui.ctx());
    }
}

impl eframe::App for LabTools {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.ui_root(ui);
    }
}

/// False once dismissed.
fn shortcuts_modal(ctx: &egui::Context) -> bool {
    let mut open = true;
    let modal = egui::Modal::new(egui::Id::unique("shortcuts-modal")).show(ctx, |ui| {
        let p = theme::palette(ui);
        ui.set_max_width(430.0);
        ui.label(
            RichText::new("Keyboard shortcuts")
                .size(theme::T_TITLE)
                .color(p.text),
        );
        ui.add_space(10.0);
        egui::Grid::new("shortcuts-grid")
            .num_columns(2)
            .spacing(vec2(28.0, 7.0))
            .show(ui, |ui| {
                let rows: [(&str, &str); 10] = [
                    ("New notebook entry", &Shortcut::NEW_ENTRY.hint()),
                    ("Save now", &Shortcut::SAVE.hint()),
                    ("Preferences", &Shortcut::PREFERENCES.hint()),
                    ("Toggle sidebar", &Shortcut::SIDEBAR.hint()),
                    ("Jump to a section", &format!("{MOD}+1…9")),
                    ("Plate map: move / extend", "Arrows / Shift+arrows"),
                    (
                        "Plate map: toggle well, select all",
                        &format!("Space, {MOD}+A"),
                    ),
                    ("Plate map: label, clear, deselect", "Enter, Delete, Esc"),
                    ("Zoom the interface", &format!("{MOD} + / − / 0")),
                    ("Close a dialog", "Esc"),
                ];
                for (label, keys) in rows {
                    widgets::small(ui, label, p.text);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(keys)
                                .size(theme::T_LABEL)
                                .monospace()
                                .color(p.muted),
                        );
                    });
                    ui.end_row();
                }
            });
        ui.add_space(12.0);
        if ui.button("Close").clicked() {
            open = false;
        }
    });
    open && !modal.should_close()
}

/// False once dismissed.
fn about_modal(ctx: &egui::Context) -> bool {
    let mut open = true;
    let modal = egui::Modal::new(egui::Id::unique("about-modal")).show(ctx, |ui| {
        let p = theme::palette(ui);
        ui.set_max_width(390.0);
        ui.label(RichText::new("LabTools").size(theme::T_TITLE).color(p.text));
        widgets::small(ui, VERSION, p.muted);
        ui.add_space(10.0);
        widgets::small(ui, "A local-first bench companion for molecular and cell biology labs. Notebook, protocols, cultures, reagents, freezer stocks and the calculations that come up every day — kept in one JSON file you own.", p.muted);
        ui.add_space(10.0);
        widgets::small(ui, "Data stays on this computer. No account, no sync, no telemetry.", p.muted);
        ui.add_space(14.0);
        if ui.button("Close").clicked() {
            open = false;
        }
    });
    open && !modal.should_close()
}

#[cfg(test)]
mod session {
    use super::*;
    use crate::demo;
    use crate::lab::Lab;
    use crate::storage;
    use crate::window::{MIN_HEIGHT, MIN_WIDTH};
    use egui::accesskit::Role;
    use egui::{Key, Modifiers, vec2};
    use egui_kittest::Harness;
    use egui_kittest::kittest::{By, Queryable};
    use std::time::Duration;

    type H<'a> = Harness<'a, LabTools>;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("labtools-session-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch dir");
        dir.join("lab.json")
    }

    #[test]
    fn a_second_window_cannot_write_over_the_first() {
        let path = scratch("two-windows");
        let mut first = app_at(&path);
        let mut second = app_at(&path);
        assert!(first.session.writable() && !second.session.writable());
        notebook::create(
            &mut first.session.lab,
            &mut first.state,
            &mut first.session.dirty,
        );
        first.session.persist();
        second.session.persist();
        assert_eq!(storage::load(&path).unwrap().unwrap().notebook.len(), 1);
        drop(first);
        drop(second);
        assert!(app_at(&path).session.writable());
    }

    #[test]
    fn a_read_only_lab_writes_no_backup() {
        let path = scratch("demo-export");
        let mut app = LabTools::open(path.clone(), true);
        app.export_backup();
        assert!(storage::backups(&path).is_empty());
        assert!(app.state.toast.is_some_and(|t| t.0.starts_with("Example")));
    }

    fn app_at(path: &std::path::Path) -> LabTools {
        let mut app = LabTools::open(path.to_path_buf(), false);
        // Force one theme application on the first frame.
        app.applied_theme = match app.session.lab.settings.theme {
            ThemeChoice::Light => ThemeChoice::Dark,
            _ => ThemeChoice::Light,
        };
        app
    }

    fn open_sized(path: PathBuf, size: egui::Vec2) -> H<'static> {
        let app = app_at(&path);
        let mut h = Harness::builder()
            .with_size(size)
            .build_ui_state(move |ui, app: &mut LabTools| app.ui_root(ui), app);
        h.run_steps(4);
        h
    }

    fn open(path: PathBuf) -> H<'static> {
        open_sized(path, vec2(1400.0, 1000.0))
    }

    /// A window with no data file behind it: nothing here is saved.
    fn headless() -> H<'static> {
        // One per window: a shared path would open all but one read-only.
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let unused = scratch(&format!("unused-{n}"));
        let mut h = Harness::builder()
            .with_size(vec2(1400.0, 1000.0))
            .build_ui_state(
                move |ui, app: &mut LabTools| app.ui_root(ui),
                app_at(&unused),
            );
        h.run_steps(4);
        h
    }

    fn exists(h: &H<'_>, label: &str) -> bool {
        h.query_all_by_label(label).next().is_some()
    }

    fn click(h: &mut H<'_>, label: &str, nth: usize) {
        {
            let nodes: Vec<_> = h.get_all_by_label(label).collect();
            assert!(
                nodes.len() > nth,
                "expected a {nth}-indexed widget labelled {label:?}, found {}",
                nodes.len()
            );
            nodes[nth].click();
        }
        h.run_steps(3);
    }

    fn is_editable(node: &egui_kittest::kittest::AccessKitNode<'_>) -> bool {
        matches!(node.role(), Role::TextInput | Role::MultilineTextInput)
    }

    fn inputs(h: &H<'_>) -> usize {
        h.get_all(By::new().predicate(is_editable)).count()
    }

    fn type_into(h: &mut H<'_>, index: usize, text: &str) {
        {
            let nodes: Vec<_> = h.get_all(By::new().predicate(is_editable)).collect();
            assert!(
                nodes.len() > index,
                "expected text input #{index}, only {} on screen",
                nodes.len()
            );
            nodes[index].focus();
            nodes[index].type_text(text);
        }
        h.run_steps(3);
    }

    fn keys(h: &mut H<'_>, key: Key) {
        h.key_press_modifiers(Modifiers::COMMAND, key);
        h.run_steps(3);
    }

    fn settle(h: &mut H<'_>) {
        std::thread::sleep(Duration::from_millis(1100));
        h.run_steps(2);
    }

    #[test]
    fn a_working_session_survives_a_restart() {
        let path = scratch("restart");
        let mut h = open(path.clone());

        // --- An empty lab offers the setup path. ---
        assert_eq!(h.state().session.lab.notebook.len(), 0);
        assert!(
            exists(&h, "Set up the bench"),
            "empty overview should offer setup"
        );

        // --- Write an entry. ---
        keys(&mut h, Key::Num2);
        assert_eq!(h.state().state.view, View::Notebook);
        click(&mut h, "Write the first entry", 0);
        assert_eq!(
            h.state().session.lab.notebook.len(),
            1,
            "entry should be created"
        );

        type_into(&mut h, 1, "Passage check — HeLa");
        let title = h.state().session.lab.notebook[0].title.clone();
        assert_eq!(
            title, "Passage check — HeLa",
            "title should take typed text"
        );

        let body_index = inputs(&h) - 1;
        type_into(
            &mut h,
            body_index,
            "Split 1:4 into T75. 70% confluent, no contamination.",
        );
        let body = h.state().session.lab.notebook[0].body.clone();
        assert!(
            body.contains("T75"),
            "body should keep typed text, got {body:?}"
        );

        // --- Write and run a protocol. ---
        keys(&mut h, Key::Num3);
        click(&mut h, "Write a protocol", 0);
        assert_eq!(h.state().session.lab.protocols.len(), 1);
        type_into(&mut h, 1, "Heat-shock transformation");
        assert_eq!(
            h.state().session.lab.protocols[0].name,
            "Heat-shock transformation"
        );

        click(&mut h, "Add step", 0);
        assert_eq!(
            h.state().session.lab.protocols[0].steps.len(),
            2,
            "second step"
        );
        click(&mut h, "Start protocol", 0);
        assert!(
            h.state().session.lab.protocols[0].run.is_some(),
            "protocol run should start"
        );
        click(&mut h, "Next step", 0);
        let run = h.state().session.lab.protocols[0]
            .run
            .clone()
            .expect("run continues");
        assert_eq!(run.step, 1, "run should advance to the second step");

        // --- Start a bench timer. ---
        keys(&mut h, Key::Num8);
        click(&mut h, "New timer", 0);
        type_into(&mut h, 0, "Blocking — 5% milk");
        click(&mut h, "Start timer", 0);
        assert_eq!(h.state().session.lab.timers.len(), 1, "timer should exist");
        assert!(
            h.state().session.lab.timers[0].is_running(),
            "timer should run"
        );
        assert_eq!(h.state().session.lab.timers[0].label, "Blocking — 5% milk");
        let before_restart = h.state().session.lab.timers[0].remaining_secs(Local::now());
        assert!(before_restart > 200, "5 min timer, got {before_restart}s");

        // --- Record a passage. ---
        keys(&mut h, Key::Num5);
        click(&mut h, "Add a cell line", 0);
        assert_eq!(h.state().session.lab.cultures.len(), 1);
        type_into(&mut h, 1, "HeLa");
        assert_eq!(h.state().session.lab.cultures[0].line, "HeLa");

        click(&mut h, "Record passage", 0);
        assert!(exists(&h, "Record a passage"), "passage dialog should open");
        click(&mut h, "Record passage", 1);
        assert_eq!(
            h.state().session.lab.cultures[0].passage,
            1,
            "passage number should advance"
        );
        assert_eq!(
            h.state().session.lab.notebook.len(),
            2,
            "passage should file a note"
        );
        assert!(
            h.state()
                .session
                .lab
                .notebook
                .iter()
                .any(|n| n.title == "Passaged HeLa — P1"),
            "passage note title"
        );

        // --- Let autosave write, then quit. ---
        settle(&mut h);
        assert!(!h.state().session.dirty, "autosave should have flushed");
        assert!(path.exists(), "data file should be on disk");
        drop(h);

        // --- Reopen the file as the app would. ---
        let mut h = open(path.clone());
        let lab = &h.state().session.lab;
        assert_eq!(lab.notebook.len(), 2, "entries reload");
        assert_eq!(
            lab.notebook[0].title, "Passage check — HeLa",
            "entry text reloads"
        );
        assert!(lab.notebook[0].body.contains("T75"), "entry body reloads");
        assert_eq!(lab.protocols.len(), 1, "protocol reloads");
        assert_eq!(lab.protocols[0].name, "Heat-shock transformation");
        assert_eq!(lab.protocols[0].steps.len(), 2, "steps reload");
        assert!(
            lab.protocols[0].run.as_ref().is_some_and(|r| r.step == 1),
            "an in-progress run reloads at the right step"
        );
        assert_eq!(lab.cultures[0].line, "HeLa");
        assert_eq!(lab.cultures[0].passage, 1, "passage number reloads");
        assert_eq!(lab.timers.len(), 1, "timer reloads");
        assert!(
            lab.timers[0].is_running(),
            "timer still counts after reopening"
        );

        let after_restart = lab.timers[0].remaining_secs(Local::now());
        assert!(
            after_restart <= before_restart,
            "timer should not gain time across a restart: {before_restart} -> {after_restart}"
        );

        // --- It keeps counting while the app sits open. ---
        std::thread::sleep(Duration::from_millis(3200));
        h.run_steps(2);
        let after_wait = h.state().session.lab.timers[0].remaining_secs(Local::now());
        assert!(
            after_wait <= after_restart - 2,
            "timer should tick down while open: {after_restart} -> {after_wait}"
        );

        // --- Finish the run and confirm it closes cleanly. ---
        keys(&mut h, Key::Num3);
        click(&mut h, "Finish protocol", 0);
        assert!(
            h.state().session.lab.protocols[0].run.is_none(),
            "finishing the last step should close the run"
        );
    }

    /// A timer that ran out while the app was closed is reported on opening.
    #[test]
    fn timer_that_ends_while_closed_reports_finished() {
        let path = scratch("expired");
        let mut lab = Lab::default();
        lab.timers.push(crate::timers::model::BenchTimer {
            id: lab.next_id,
            label: "Spin".to_owned(),
            duration_secs: 60,
            paused_secs: 60,
            ends_at: Some(Local::now() - chrono::Duration::seconds(30)),
            ..Default::default()
        });
        lab.next_id += 1;
        storage::save(&lab, &path).expect("seed a running timer");

        let mut h = open(path);
        keys(&mut h, Key::Num8);
        assert!(
            h.state().session.lab.timers[0].done,
            "expired timer should be marked done"
        );
        assert!(
            !h.state().session.lab.timers[0].is_running(),
            "an expired timer should not still be running"
        );
        assert!(exists(&h, "Finished"), "timer should read as finished");
    }

    /// A run left in progress, so the completed-step marker and the run clock are
    /// both on screen the next time the file is opened.
    #[test]
    fn protocol_run_mid_flight_is_saved() {
        let path = scratch("midrun");
        let mut h = open(path.clone());
        keys(&mut h, Key::Num3);
        click(&mut h, "Write a protocol", 0);
        type_into(&mut h, 1, "Miniprep");
        click(&mut h, "Add step", 0);
        click(&mut h, "Start protocol", 0);
        click(&mut h, "Next step", 0);
        settle(&mut h);
        assert!(path.exists(), "in-progress run should be saved");
    }

    #[test]
    fn dragging_the_window_corner_resizes_it() {
        let mut h = open(scratch("edge"));
        let before = h.ctx.content_rect().size();
        let start = egui::pos2(before.x - 2.0, before.y - 2.0);
        h.hover_at(start);
        h.run_steps(1);
        h.drag_at(start);
        h.run_steps(1);
        let to = start + vec2(140.0, 90.0);
        h.hover_at(to);
        h.run_steps(1);
        h.drop_at(to);
        h.run_steps(2);
        let after = h.ctx.content_rect().size();
        assert!(
            after.x > before.x + 100.0 && after.y > before.y + 60.0,
            "dragging the corner should grow the window: {before:?} -> {after:?}"
        );
    }

    #[test]
    fn content_follows_the_window_width() {
        let path = scratch("width");
        let mut h = open(path.clone());
        keys(&mut h, Key::Num1);
        let wide = h.get_by_label("New entry").rect().right();
        h.set_size(vec2(900.0, 700.0));
        h.run_steps(3);
        let resized = h.get_by_label("New entry").rect().right();

        let mut small = open_sized(path, vec2(900.0, 700.0));
        keys(&mut small, Key::Num1);
        let narrow = small.get_by_label("New entry").rect().right();
        assert!(
            wide - resized > 300.0,
            "content should follow a resize: {wide} -> {resized}"
        );
        assert!(
            (resized - narrow).abs() < 2.0,
            "a resized window and a window opened at that size should match: {resized} vs {narrow}"
        );
    }

    #[test]
    fn a_left_edge_press_explains_that_it_does_nothing() {
        let mut h = open(scratch("west-edge"));
        let before = h.ctx.content_rect().size();
        let start = egui::pos2(2.0, before.y / 2.0);
        h.hover_at(start);
        h.run_steps(1);
        h.drag_at(start);
        h.run_steps(1);
        let to = start - vec2(80.0, 0.0);
        h.hover_at(to);
        h.run_steps(2);
        h.drop_at(to);
        h.run_steps(1);

        let after = h.ctx.content_rect().size();
        assert!(
            (after.x - before.x).abs() < 1.0,
            "the left edge must not resize from the wrong side: {before:?} -> {after:?}"
        );
        let toast = h.state().state.toast.as_ref().map(|(text, _)| text.clone());
        assert!(
            toast
                .as_deref()
                .is_some_and(|text| text.contains("left edge")),
            "the app should explain the missing edge, got {toast:?}"
        );
    }

    #[test]
    fn a_resize_stops_at_the_minimum_size() {
        let mut h = open(scratch("min-size"));
        let before = h.ctx.content_rect().size();
        let start = egui::pos2(before.x - 2.0, before.y - 2.0);
        h.hover_at(start);
        h.run_steps(1);
        h.drag_at(start);
        h.run_steps(1);
        let to = start - vec2(900.0, 700.0);
        h.hover_at(to);
        h.run_steps(1);
        h.drop_at(to);
        h.run_steps(2);

        let after = h.ctx.content_rect().size();
        assert!(
            after.x >= MIN_WIDTH - 1.0 && after.y >= MIN_HEIGHT - 1.0,
            "a corner drag must not shrink past the minimum: {after:?}"
        );
        assert!(
            after.x < before.x,
            "the drag should still have shrunk the window: {before:?} -> {after:?}"
        );
    }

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

    /// Opens `text` as the lab file, edits, autosaves and presses Ctrl+S.
    fn assert_left_untouched(tag: &str, text: &str) -> String {
        let path = scratch(tag);
        std::fs::write(&path, text).unwrap();
        let mut h = open(path.clone());
        keys(&mut h, Key::N);
        assert_eq!(h.state().session.lab.notebook.len(), 1);
        settle(&mut h);
        keys(&mut h, Key::S);
        assert_eq!(std::fs::read(&path).unwrap(), text.as_bytes());
        let error = h
            .state()
            .session
            .load_error()
            .expect("load error is kept")
            .to_owned();
        assert!(exists(&h, &error), "the error should stay on screen");
        error
    }

    #[test]
    fn a_corrupt_file_is_never_overwritten() {
        assert_left_untouched("corrupt", "{ \"name\": \"half a fi");
    }

    #[test]
    fn a_newer_schema_is_refused() {
        let error = assert_left_untouched("schema", r#"{"schema": 3, "name": "future"}"#);
        assert!(error.contains("schema 3"), "{error}");
    }

    #[test]
    fn empty_and_older_files_still_load() {
        for (tag, text) in [
            ("empty-object", "{}"),
            ("old-fields", r#"{"reagents": [{"name": "Tris"}]}"#),
        ] {
            let path = scratch(tag);
            std::fs::write(&path, text).unwrap();
            let app = app_at(&path);
            assert_eq!(app.session.load_error(), None);
            assert!(app.session.writable());
        }
    }

    #[test]
    fn an_onboarding_record_survives_a_restart() {
        let path = scratch("onboarding");
        let mut h = open(path.clone());
        click(&mut h, "Add line", 0);
        settle(&mut h);
        assert_eq!(app_at(&path).session.lab.cultures.len(), 1);
    }

    fn content(lab: &Lab) -> serde_json::Value {
        serde_json::to_value(lab).unwrap()
    }

    #[test]
    fn a_backup_restores_the_same_content() {
        let path = scratch("restore");
        let mut app = app_at(&path);
        app.session.lab = demo::lab();
        let before = content(&app.session.lab);

        app.clear_data();
        app.clear_data();
        let backups = storage::backups(&path);
        assert_eq!(backups.len(), 2, "same-second backups must not collide");

        let original = backups.last().unwrap().clone();
        app.restore(&original);
        assert_eq!(content(&app.session.lab), before);
        assert_eq!(content(&app_at(&path).session.lab), before);
        assert_eq!(storage::backups(&path).len(), 3);

        app.restore(&path.with_file_name("missing.json"));
        assert_eq!(content(&app.session.lab), before);
    }

    #[test]
    fn nothing_is_destroyed_when_the_backup_fails() {
        let path = scratch("backup-fails");
        std::fs::write(storage::backups_dir(&path), "in the way").unwrap();
        let mut app = app_at(&path);
        app.session.lab = demo::lab();
        let before = content(&app.session.lab);
        app.clear_data();
        app.load_example();
        assert_eq!(content(&app.session.lab), before);
    }

    fn request_close(h: &mut H<'_>) -> bool {
        let root = egui::ViewportId::ROOT;
        let viewport = h.input_mut().viewports.entry(root).or_default();
        viewport.events.push(egui::ViewportEvent::Close);
        h.step();
        let cancelled = h.output().viewport_output[&root]
            .commands
            .contains(&egui::ViewportCommand::CancelClose);
        let viewport = h.input_mut().viewports.entry(root).or_default();
        viewport.events.clear();
        h.run_steps(2);
        cancelled
    }

    #[test]
    fn closing_after_a_failed_save_is_stopped() {
        let path = scratch("close");
        let mut h = open(path.clone());
        let blocker = path.with_extension("json.tmp");
        std::fs::create_dir(&blocker).unwrap();
        keys(&mut h, Key::N);

        assert!(request_close(&mut h), "the close should be cancelled");
        assert!(exists(&h, "Quit without saving"));

        std::fs::remove_dir(&blocker).unwrap();
        click(&mut h, "Try again", 0);
        assert_eq!(app_at(&path).session.lab.notebook.len(), 1);
        assert!(!request_close(&mut h));
    }

    // kittest panics when a character has no glyph in the font, which in the app
    // shows up as an empty box. One test per tab so every bad glyph is reported.
    fn calculator_tab(tab: &str) {
        let mut h = headless();
        keys(&mut h, Key::Num9);
        click(&mut h, tab, 0);
        h.run_steps(2);
    }

    #[test]
    fn calculator_molarity() {
        calculator_tab("Molarity");
    }

    #[test]
    fn calculator_dilution() {
        calculator_tab("Dilution");
    }

    #[test]
    fn calculator_quantification() {
        calculator_tab("Quantification");
    }

    #[test]
    fn calculator_ligation() {
        calculator_tab("Ligation");
    }

    #[test]
    fn calculator_primer() {
        calculator_tab("Primer Tm");
    }

    #[test]
    fn calculator_pcr() {
        calculator_tab("PCR mix");
    }

    #[test]
    fn calculator_seeding() {
        calculator_tab("Seeding");
    }

    #[test]
    fn calculator_centrifuge() {
        calculator_tab("Centrifuge");
    }

    #[test]
    fn calculator_serial_dilution() {
        calculator_tab("Serial dilution");
    }

    #[test]
    fn the_calculators_menu_offers_every_calculator() {
        let mut h = headless();
        click(&mut h, "Tools", 0);
        click(&mut h, "Calculators", 0);
        for tab in CalcTab::all() {
            let label = tab.label();
            assert!(exists(&h, label), "the Tools menu is missing {label}");
        }
        click(&mut h, "Serial dilution", 0);
        assert_eq!(h.state().state.view, View::Calculators);
        assert_eq!(h.state().state.calc.tab, CalcTab::Serial);
    }

    #[test]
    fn every_screen_renders() {
        let mut h = headless();
        for key in [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
            Key::Num9,
            Key::Comma,
        ] {
            keys(&mut h, key);
        }
    }

    fn open_plates(tag: &str, size: egui::Vec2) -> H<'static> {
        let mut h = open_sized(scratch(tag), size);
        h.state_mut().session.lab = Lab::default();
        plates::create(
            &mut h.state_mut().session.lab,
            &mut UiState::default(),
            &mut false,
        );
        h.state_mut().state.view = View::Plates;
        h.run_steps(4);
        h
    }

    fn selected_wells(h: &H<'_>) -> usize {
        h.state().state.plates.editor.selected.len()
    }

    #[test]
    fn a_well_is_clicked_extended_with_the_keyboard_and_labelled() {
        let mut h = open_plates("plate-map", vec2(1400.0, 1000.0));
        click(&mut h, "Well A1, empty", 0);
        assert_eq!(selected_wells(&h), 1);
        h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowRight);
        h.run_steps(2);
        h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowDown);
        h.run_steps(2);
        assert_eq!(selected_wells(&h), 4);

        // Enter goes to Sample, a second Enter applies and returns to the grid.
        keys_plain(&mut h, Key::Enter);
        h.get_by_role_and_label(Role::TextInput, "Sample")
            .type_text("siCtrl");
        h.run_steps(2);
        keys_plain(&mut h, Key::Enter);
        let plate = &h.state().session.lab.plates[0];
        assert_eq!(plate.wells.len(), 4);
        assert_eq!(plate.well((1, 1)).unwrap().sample, "siCtrl");

        keys_plain(&mut h, Key::ArrowRight);
        assert_eq!(selected_wells(&h), 1, "focus should be back on the grid");
        keys_plain(&mut h, Key::Escape);
        assert_eq!(selected_wells(&h), 0);
    }

    fn keys_plain(h: &mut H<'_>, key: Key) {
        h.key_press(key);
        h.run_steps(3);
    }

    #[test]
    fn apply_button_labels_the_selection_and_clearing_many_asks_first() {
        let mut h = open_plates("plate-apply", vec2(1400.0, 1000.0));
        click(&mut h, "Row A", 0);
        assert_eq!(selected_wells(&h), 12);
        let condition = h.get_by_role_and_label(Role::TextInput, "Condition");
        condition.focus();
        condition.type_text("24 h");
        h.run_steps(3);
        click(&mut h, "Apply to 12 wells", 0);
        assert_eq!(h.state().session.lab.plates[0].wells.len(), 12);
        click(&mut h, "24 h (12)", 0);
        assert_eq!(selected_wells(&h), 12);
        click(&mut h, "Clear wells", 0);
        assert!(exists(&h, "Clear these wells?"));
        click(&mut h, "Clear wells", 1);
        assert!(h.state().session.lab.plates[0].wells.is_empty());
    }

    #[test]
    fn unapplied_labels_survive_a_new_selection_with_a_warning() {
        let mut h = open_plates("plate-carry", vec2(1400.0, 1000.0));
        click(&mut h, "Well A1, empty", 0);
        let sample = h.get_by_role_and_label(Role::TextInput, "Sample");
        sample.focus();
        sample.type_text("siCtrl");
        h.run_steps(3);
        click(&mut h, "Well B2, empty", 0);
        assert!(exists(&h, "Typed labels are not applied yet."));
        assert!(h.state().session.lab.plates[0].wells.is_empty());
        click(&mut h, "Apply to 1 well", 0);
        assert_eq!(
            h.state().session.lab.plates[0].well((1, 1)).unwrap().sample,
            "siCtrl"
        );
        assert!(!exists(&h, "Typed labels are not applied yet."));
    }

    #[test]
    fn dragging_selects_a_rectangle() {
        let mut h = open_plates("plate-drag", vec2(1400.0, 1000.0));
        let from = h.get_by_label("Well B2, empty").rect().center();
        let to = h.get_by_label("Well D4, empty").rect().center();
        h.hover_at(from);
        h.run_steps(1);
        h.drag_at(from);
        h.run_steps(1);
        h.hover_at(to);
        h.run_steps(2);
        h.drop_at(to);
        h.run_steps(2);
        assert_eq!(selected_wells(&h), 9);
    }

    #[test]
    fn vials_are_frozen_from_a_culture_and_then_thawed() {
        let mut h = open(scratch("freeze"));
        keys(&mut h, Key::Num5);
        click(&mut h, "Add a cell line", 0);
        type_into(&mut h, 1, "HeLa");
        click(&mut h, "Freeze vials", 0);
        let batch = &h.state().session.lab.freezes[0];
        assert_eq!((batch.line.as_str(), batch.remaining()), ("HeLa", 1));
        assert_eq!(batch.culture_id, Some(h.state().session.lab.cultures[0].id));

        click(&mut h, "Thaw", 0);
        let today = crate::format::iso_date(crate::format::today());
        {
            // The batch's own "Frozen on" is today too; the dialog's comes last.
            let dates: Vec<_> = h
                .get_all(By::new().predicate(is_editable).value(&today))
                .collect();
            let date = dates.last().unwrap();
            date.focus();
            date.type_text("x");
        }
        h.run_steps(3);
        click(&mut h, "Record thaw", 0);
        assert_eq!(
            h.state().session.lab.freezes[0].remaining(),
            1,
            "invalid date"
        );
        click(&mut h, "Today", 1);
        click(&mut h, "Record thaw", 0);
        assert_eq!(h.state().session.lab.freezes[0].remaining(), 0);
        click(&mut h, "Remove thaw", 0);
        assert_eq!(
            h.state().session.lab.freezes[0].remaining(),
            0,
            "asks first"
        );
        click(&mut h, "Remove", 0);
        assert_eq!(h.state().session.lab.freezes[0].remaining(), 1);
        click(&mut h, "Thaw", 0);
        click(&mut h, "Record thaw", 0);
        click(&mut h, "Thaw", 0);
        assert!(
            !exists(&h, "Record thaw"),
            "an empty batch cannot be thawed"
        );
    }

    #[test]
    fn what_is_typed_in_the_passage_dialog_is_recorded() {
        let mut h = headless();
        keys(&mut h, Key::Num5);
        click(&mut h, "Add a cell line", 0);
        click(&mut h, "Record passage", 0);
        h.get_by_value("1:4").click();
        h.run_steps(3);
        click(&mut h, "1:10", 0);
        // The dialog's two inputs come after the screen's.
        let count = inputs(&h);
        type_into(&mut h, count - 2, "T175");
        type_into(&mut h, count - 1, "looks healthy");
        click(&mut h, "Record passage", 1);

        let lab = &h.state().session.lab;
        assert!(lab.cultures[0].vessel.contains("T175"));
        let body = &lab.notebook[0].body;
        assert!(body.starts_with("Split 1:10 into "), "{body}");
        assert!(
            body.contains("T175") && body.ends_with("looks healthy"),
            "{body}"
        );
    }

    #[test]
    fn all_96_wells_fit_across_the_smallest_window() {
        let h = open_plates("plate-small", vec2(MIN_WIDTH, MIN_HEIGHT));
        let first = h.get_by_label("Well A1, empty").rect();
        let last = h.get_by_label("Well H12, empty").rect();
        assert!(first.left() > 0.0 && last.right() <= MIN_WIDTH, "{last:?}");
        assert!(last.bottom() <= MIN_HEIGHT, "{last:?}");
    }
}

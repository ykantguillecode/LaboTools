//! Application shell: top bar, menus, navigation, autosave, status line.

use std::path::{Path, PathBuf};
use std::time::Instant;

use chrono::Local;
use egui::{Align, Layout, Margin, RichText, vec2};

use crate::calculators::{self, CalcTab};
use crate::format::format_time;
use crate::lab::{Settings, ThemeChoice};
use crate::motion;
use crate::session::{SaveStatus, Session};
use crate::snapshot::Snapshot;
use crate::theme::{self, Tone};
use crate::ui_state::{AppDialog, MOD, Shortcut, UiState, View};
use crate::widgets;
use crate::window::{self, ResizeDrag};
use crate::{
    blots, culture, dashboard, inventory, notebook, plates, protocols, settings, stocks, timers,
};

#[derive(Default)]
pub struct Launch {
    pub demo: bool,
    pub snapshot: Option<PathBuf>,
    pub view: Option<String>,
    pub theme: Option<ThemeChoice>,
    pub size: Option<[f32; 2]>,
    /// Debug: show the setup assistant at this 1-based step, saving nothing in `--demo`.
    pub wizard: Option<usize>,
}

pub const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

pub struct Severo {
    pub session: Session,
    pub state: UiState,
    /// The look last given to egui; `None` until the first frame applies it.
    applied_look: Option<Settings>,
    last_title: String,
    /// Closing was stopped because the last changes could not be saved.
    close_blocked: bool,
    quit_unsaved: bool,
    snapshot: Option<Snapshot>,
    resize: Option<ResizeDrag>,
}

impl Severo {
    pub fn new(cc: &eframe::CreationContext<'_>, launch: Launch) -> Self {
        let legacy = crate::storage::legacy_data_path();
        let mut app = Self::open(crate::session::data_path(), legacy.as_deref(), launch.demo);
        if let Some(theme) = launch.theme {
            app.session.lab.settings.theme = theme;
        }
        if let Some(view) = launch.view.as_deref().and_then(View::from_key) {
            app.state.view = view;
        }
        app.start_wizard_if_first_run();
        if let Some(step) = launch.wizard {
            app.state.wizard = Some(crate::wizard::State::at(step.saturating_sub(1)));
        }
        theme::apply(&cc.egui_ctx, &app.session.lab.settings);
        app.applied_look = Some(app.session.lab.settings.clone());
        app.snapshot = launch.snapshot.map(Snapshot::new);
        app
    }

    fn open(path: PathBuf, legacy: Option<&Path>, demo: bool) -> Self {
        let session = Session::open(path, legacy, demo);
        Self {
            session,
            state: UiState::default(),
            applied_look: None,
            last_title: String::new(),
            close_blocked: false,
            quit_unsaved: false,
            snapshot: None,
            resize: None,
        }
    }

    pub(crate) fn start_wizard_if_first_run(&mut self) {
        if self.session.first_run {
            self.state.wizard = Some(crate::wizard::State::default());
        }
    }

    fn save_now(&mut self) {
        let message = self.session.save_now();
        self.state.notify(message);
    }

    fn ensure_theme(&mut self, ctx: &egui::Context) {
        let wanted = &self.session.lab.settings;
        if self.applied_look.as_ref() != Some(wanted) {
            theme::apply(ctx, wanted);
            self.applied_look = Some(wanted.clone());
        }
    }

    fn ensure_title(&mut self, ctx: &egui::Context) {
        let title = format!("Severo — {}", self.session.lab.display_name());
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
                if view.shortcut().is_some_and(|s| s.pressed(ui)) {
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
                        RichText::new("Severo")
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
                    // The setup assistant is modal: no menu can change data under it.
                    if self.state.wizard.is_none() {
                        egui::MenuBar::new().ui(ui, |ui| {
                            self.menus(ui);
                        });
                    }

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
                if Self::menu_item(
                    ui,
                    view.label(),
                    view.shortcut().map(Shortcut::hint).as_deref(),
                ) {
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
            if Self::menu_item(ui, "About Severo", None) {
                self.state.dialog = Some(AppDialog::About);
                ui.close();
            }
        });
    }

    /// The sidebar, which slides away and back. Hiding an area only drops its
    /// entries here: its screens, data and shortcuts stay.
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
        let areas = self.session.lab.settings.areas;
        let width = if ui.ctx().content_rect().width() < theme::COMPACT_BELOW {
            168.0
        } else {
            200.0
        };

        let mut expanded = !self.state.sidebar_hidden;
        egui::Panel::left("nav")
            .resizable(false)
            .exact_size(width)
            .frame(
                egui::Frame::NONE
                    .fill(p.panel)
                    .inner_margin(Margin::symmetric(8, 8)),
            )
            .show_collapsible(ui, &mut expanded, |ui| {
                ui.spacing_mut().item_spacing.y = theme::SP_XS / 2.0;
                let mut chosen = None;
                let mut item = |ui: &mut egui::Ui, view: View, alerts: usize| {
                    let response =
                        widgets::nav_item(ui, view.label(), alerts, self.state.view == view);
                    let response = match view.shortcut() {
                        Some(shortcut) => response.on_hover_text(shortcut.hint()),
                        None => response,
                    };
                    if response.clicked() {
                        chosen = Some(view);
                    }
                };
                for (title, views) in View::SECTIONS {
                    let shown: Vec<View> = views
                        .iter()
                        .copied()
                        .filter(|v| v.area().is_none_or(|a| areas.get(a)))
                        .collect();
                    if shown.is_empty() {
                        continue;
                    }
                    ui.add_space(theme::SP_MD);
                    widgets::caption(ui, title);
                    for view in shown {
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
        self.state.sidebar_hidden = !expanded;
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
                widgets::small(ui, "Saving is off: nothing you do here will be kept. Fix the problem above, then restart Severo.", p.bad);
            });
    }

    /// What the settings screen asked for, if it was the one shown.
    fn central(&mut self, ui: &mut egui::Ui) -> Option<settings::Request> {
        let p = theme::palette(ui);
        self.state.track_view();
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(p.bg))
            .show(ui, |ui| {
                let st = &mut self.state;
                if st.view_epoch > 0 {
                    ui.set_opacity(motion::fade_in(ui.ctx(), st.view_epoch));
                }
                let path = self.session.path().to_path_buf();
                let store = self
                    .session
                    .writable()
                    .then(|| severo_core::attachments::dir(&path));
                let lab = &mut self.session.lab;
                let dirty = &mut self.session.dirty;
                match st.view {
                    View::Overview => dashboard::show(ui, lab, st, dirty),
                    View::Notebook => notebook::show(ui, lab, st, dirty, store.as_deref()),
                    View::Protocols => protocols::show(ui, lab, st, dirty),
                    View::Plates => plates::show(ui, lab, st, dirty),
                    View::Blots => blots::show(ui, lab, st, dirty),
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

impl Severo {
    /// The whole shell, independent of the windowing layer.
    pub fn ui_root(&mut self, ui: &mut egui::Ui) {
        self.ensure_theme(ui.ctx());
        self.ensure_title(ui.ctx());
        self.tick_timers();
        let setting_up = self.state.wizard.is_some();
        if !setting_up {
            self.handle_shortcuts(ui);
        }

        self.top_bar(ui);
        self.load_error_banner(ui);
        let mut request = None;
        if setting_up {
            crate::wizard::show(ui, &mut self.session, &mut self.state.wizard);
        } else {
            self.nav(ui);
            request = self.central(ui);
        }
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

        // One repaint at the deadline, not a poll while it shows.
        if let Some((_, until)) = &self.state.toast {
            let now = Instant::now();
            if now >= *until {
                self.state.toast = None;
            } else {
                ui.ctx().request_repaint_after(*until - now);
            }
        }

        Snapshot::step(&mut self.snapshot, ui.ctx());
    }
}

impl eframe::App for Severo {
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
        ui.label(RichText::new("Severo").size(theme::T_TITLE).color(p.text));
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
impl Severo {
    /// A window's app that applies its theme on the first frame.
    pub(crate) fn for_test(path: &Path, demo: bool) -> Self {
        Self::open(path.to_path_buf(), None, demo)
    }
}

#[cfg(test)]
mod tests {
    use crate::lab::Lab;
    use crate::storage;
    use crate::test_window::{
        app_at, click, demo_window, exists, inputs, keys, open, scratch, settle, type_into,
    };
    use crate::ui_state::View;
    use chrono::Local;
    use egui::Key;
    use egui_kittest::kittest::{By, Queryable};
    use std::time::Duration;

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

    #[test]
    fn an_onboarding_record_survives_a_restart() {
        let path = scratch("onboarding");
        let mut h = open(path.clone());
        click(&mut h, "Add line", 0);
        settle(&mut h);
        assert_eq!(app_at(&path).session.lab.cultures.len(), 1);
    }

    #[test]
    fn replacing_the_lab_drops_pending_delete_dialogs() {
        let mut h = open(scratch("replace"));
        h.state_mut().load_example();
        h.run_steps(3);

        keys(&mut h, Key::Num2);
        h.get_by_label("HeLa passage P14").click_secondary();
        h.run_steps(4);
        click(&mut h, "Delete entry", 0);
        assert!(exists(&h, "Delete this entry?"));
        h.state_mut().load_example();
        h.run_steps(3);
        assert!(!exists(&h, "Delete this entry?"));

        keys(&mut h, Key::Num8);
        click(&mut h, "Remove", 0);
        assert!(exists(&h, "Remove this timer?"));
        h.state_mut().clear_data();
        h.run_steps(3);
        assert!(!h.state().state.modal_open());
    }

    #[test]
    fn every_screen_renders() {
        let mut h = demo_window();
        for (key, shown) in [
            (Key::Num1, "Needs attention"),
            (Key::Num2, "HeLa passage P14"),
            (Key::Num3, "Passage adherent cells"),
            (Key::Num4, "siRNA screen 1"),
            (Key::Num5, "HEK293T"),
            (Key::Num6, "BL21(DE3)"),
            (Key::Num7, "Fetal bovine serum"),
            (Key::Num8, "Blocking — 5% milk"),
            (Key::Num9, "Mass to weigh"),
            (Key::Comma, "Clear all data"),
        ] {
            keys(&mut h, key);
            // A timer's label is the value of its input.
            let found = h.query_all_by_label(shown).next().is_some()
                || h.query_all(By::new().value(shown)).next().is_some();
            assert!(found, "{shown} is not on its screen");
        }
    }
}

//! Application shell: top bar, menus, navigation, autosave, status line.

use std::path::PathBuf;
use std::time::Instant;

use chrono::{DateTime, Local};
use egui::{Align, Layout, Margin, RichText, pos2, vec2};

use crate::model::{Lab, NoteStatus, StockKind, ThemeChoice, format_time};
use crate::storage;
use crate::theme::{self, Tone};
use crate::views::{self, calculators::CalcState, calculators::CalcTab};
use crate::{
    actions,
    views::culture::{PassageDraft, ThawDraft},
    views::plates::PlateUi,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Overview,
    Notebook,
    Protocols,
    Plates,
    Culture,
    Stocks,
    Inventory,
    Timers,
    Calculators,
    Settings,
}

impl View {
    /// Sidebar order, which Ctrl+1…9 follows.
    pub const ALL: [Self; 10] = [
        Self::Overview,
        Self::Notebook,
        Self::Protocols,
        Self::Plates,
        Self::Culture,
        Self::Stocks,
        Self::Inventory,
        Self::Timers,
        Self::Calculators,
        Self::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Notebook => "Notebook",
            Self::Protocols => "Protocols",
            Self::Plates => "Plates",
            Self::Culture => "Cell culture",
            Self::Inventory => "Inventory",
            Self::Stocks => "Strains & stocks",
            Self::Timers => "Timers",
            Self::Calculators => "Calculators",
            Self::Settings => "Settings",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|view| {
            view.label().eq_ignore_ascii_case(key)
                || matches!(
                    (key, view),
                    ("dashboard", Self::Overview)
                        | ("notes", Self::Notebook)
                        | ("protocols", Self::Protocols)
                        | ("plates", Self::Plates)
                        | ("culture", Self::Culture)
                        | ("inventory", Self::Inventory)
                        | ("stocks", Self::Stocks)
                        | ("timers", Self::Timers)
                        | ("calculators", Self::Calculators)
                        | ("settings", Self::Settings)
                )
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InventoryFilter {
    #[default]
    All,
    Low,
    Expiring,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CultureTab {
    #[default]
    Growing,
    Frozen,
}

pub struct UiState {
    pub view: View,
    pub search: String,
    pub focus_title: Option<u64>,
    pub selected_note: Option<u64>,
    pub selected_protocol: Option<u64>,
    pub selected_culture: Option<u64>,
    pub culture_tab: CultureTab,
    pub selected_freeze: Option<u64>,
    pub confirm_thaw: Option<(u64, usize)>,
    pub confirm_freeze: Option<u64>,
    pub thaw: Option<ThawDraft>,
    /// The protocol whose steps are shown as inputs rather than as text.
    pub editing_steps: Option<u64>,
    pub selected_reagent: Option<u64>,
    pub selected_stock: Option<u64>,
    pub selected_plate: Option<u64>,
    pub plate: PlateUi,
    pub confirm_plate: Option<u64>,
    pub note_status: Option<NoteStatus>,
    pub inventory_filter: InventoryFilter,
    pub stock_kind: Option<StockKind>,
    pub confirm_note: Option<u64>,
    pub confirm_protocol: Option<u64>,
    pub confirm_culture: Option<u64>,
    pub confirm_reagent: Option<u64>,
    pub confirm_stock: Option<u64>,
    pub confirm_timer: Option<u64>,
    pub passage: Option<PassageDraft>,
    pub calc: CalcState,
    pub timer_label: String,
    pub timer_minutes: u32,
    pub timer_seconds: u32,
    pub timer_form: bool,
    pub sidebar: bool,
    pub show_shortcuts: bool,
    pub show_about: bool,
    pub force_save: bool,
    pub export_backup: bool,
    pub reset_confirm: bool,
    pub load_example_confirm: bool,
    pub load_example: bool,
    pub clear_data: bool,
    pub restore_confirm: Option<PathBuf>,
    pub toast: Option<(String, Instant)>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            view: View::Overview,
            search: String::new(),
            focus_title: None,
            selected_note: None,
            selected_protocol: None,
            selected_culture: None,
            culture_tab: CultureTab::default(),
            selected_freeze: None,
            confirm_thaw: None,
            confirm_freeze: None,
            thaw: None,
            editing_steps: None,
            selected_reagent: None,
            selected_stock: None,
            selected_plate: None,
            plate: PlateUi::default(),
            confirm_plate: None,
            note_status: None,
            inventory_filter: InventoryFilter::All,
            stock_kind: None,
            confirm_note: None,
            confirm_protocol: None,
            confirm_culture: None,
            confirm_reagent: None,
            confirm_stock: None,
            confirm_timer: None,
            passage: None,
            calc: CalcState::default(),
            timer_label: String::new(),
            timer_minutes: 5,
            timer_seconds: 0,
            timer_form: false,
            sidebar: true,
            show_shortcuts: false,
            show_about: false,
            force_save: false,
            export_backup: false,
            reset_confirm: false,
            load_example_confirm: false,
            load_example: false,
            clear_data: false,
            restore_confirm: None,
            toast: None,
        }
    }
}

impl UiState {
    pub fn notify(&mut self, text: impl Into<String>) {
        self.toast = Some((
            text.into(),
            Instant::now() + std::time::Duration::from_secs(4),
        ));
    }

    pub fn modal_open(&self) -> bool {
        self.confirm_note.is_some()
            || self.confirm_protocol.is_some()
            || self.confirm_culture.is_some()
            || self.confirm_reagent.is_some()
            || self.confirm_stock.is_some()
            || self.confirm_timer.is_some()
            || self.confirm_plate.is_some()
            || self.plate.confirm_clear
            || self.passage.is_some()
            || self.thaw.is_some()
            || self.confirm_freeze.is_some()
            || self.confirm_thaw.is_some()
            || self.show_shortcuts
            || self.show_about
            || self.reset_confirm
            || self.load_example_confirm
            || self.restore_confirm.is_some()
    }

    fn clear_selection(&mut self) {
        self.selected_note = None;
        self.selected_protocol = None;
        self.selected_culture = None;
        self.selected_freeze = None;
        self.editing_steps = None;
        self.selected_reagent = None;
        self.selected_stock = None;
        self.selected_plate = None;
        self.plate = PlateUi::default();
    }
}

struct SaveState {
    dirty: bool,
    last_saved: Option<DateTime<Local>>,
    error: Option<String>,
    last_attempt: Option<Instant>,
}

#[derive(Default)]
pub struct Launch {
    pub demo: bool,
    pub snapshot: Option<PathBuf>,
    pub view: Option<String>,
    pub theme: Option<ThemeChoice>,
    pub size: Option<[f32; 2]>,
}

pub const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

/// The name of egui's `COMMAND` modifier on this platform.
macro_rules! cmd {
    () => {
        if cfg!(target_os = "macos") {
            "Cmd"
        } else {
            "Ctrl"
        }
    };
}

pub const MOD: &str = cmd!();

pub const MIN_WIDTH: f32 = 900.0;
pub const MIN_HEIGHT: f32 = 620.0;
const EDGE_BAND: f32 = 6.0;

const DRAG_THRESHOLD: f32 = 2.0;

/// The resize bands the app can drive: only the edges whose opposite side stays
/// anchored. Pulling the top or left edge means moving the window origin, and the
/// pointer position egui sees is window-relative — the window moving under the
/// cursor cancels the drag out — so those edges get no band.
fn bands(rect: egui::Rect) -> [(egui::ResizeDirection, egui::Rect); 3] {
    use egui::ResizeDirection as Dir;
    let (l, t, r, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let band = EDGE_BAND;
    [
        (
            Dir::East,
            egui::Rect::from_min_max(pos2(r - band, t + band), pos2(r, b - band)),
        ),
        (
            Dir::South,
            egui::Rect::from_min_max(pos2(l + band, b - band), pos2(r - band, b)),
        ),
        (
            Dir::SouthEast,
            egui::Rect::from_min_max(pos2(r - band, b - band), pos2(r, b)),
        ),
    ]
}

/// The border line(s) an edge pulls: one for a side, two for a corner.
fn edge_lines(
    direction: egui::ResizeDirection,
    rect: egui::Rect,
) -> ([egui::Pos2; 2], Option<[egui::Pos2; 2]>) {
    use egui::ResizeDirection as Dir;
    let (l, t, r, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let top = [pos2(l, t), pos2(r, t)];
    let bottom = [pos2(l, b), pos2(r, b)];
    let left = [pos2(l, t), pos2(l, b)];
    let right = [pos2(r, t), pos2(r, b)];
    match direction {
        Dir::North => (top, None),
        Dir::South => (bottom, None),
        Dir::West => (left, None),
        Dir::East => (right, None),
        Dir::NorthWest => (top, Some(left)),
        Dir::NorthEast => (top, Some(right)),
        Dir::SouthWest => (bottom, Some(left)),
        Dir::SouthEast => (bottom, Some(right)),
    }
}

/// An undecorated window has nothing showing where it ends, and the resize bands
/// are invisible. The border doubles as their affordance: it turns accent on the
/// edge under the pointer.
fn paint_border(ctx: &egui::Context, hot: Option<egui::ResizeDirection>) {
    let p = theme::palette_for(ctx.style_of(ctx.theme()).visuals.dark_mode);
    let rect = ctx.content_rect().shrink(0.5);
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("window-border"),
    ));
    painter.rect_stroke(
        rect,
        egui::CornerRadius::ZERO,
        // Between a separator and the muted text: a frame has to read as one.
        egui::Stroke::new(1.0, p.muted.gamma_multiply(0.55)),
        egui::StrokeKind::Inside,
    );
    let Some(direction) = hot else { return };
    let (first, second) = edge_lines(direction, rect.shrink(1.0));
    for segment in std::iter::once(first).chain(second) {
        painter.line_segment(segment, egui::Stroke::new(2.0, p.accent));
    }
}

fn resize_cursor(direction: egui::ResizeDirection) -> egui::CursorIcon {
    use egui::CursorIcon as Icon;
    use egui::ResizeDirection as Dir;
    match direction {
        Dir::North => Icon::ResizeNorth,
        Dir::South => Icon::ResizeSouth,
        Dir::East => Icon::ResizeEast,
        Dir::West => Icon::ResizeWest,
        Dir::NorthEast => Icon::ResizeNorthEast,
        Dir::NorthWest => Icon::ResizeNorthWest,
        Dir::SouthEast => Icon::ResizeSouthEast,
        Dir::SouthWest => Icon::ResizeSouthWest,
    }
}

#[derive(Clone, Copy)]
struct ResizeDrag {
    direction: egui::ResizeDirection,
    pointer: egui::Pos2,
    size: egui::Vec2,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WindowButton {
    Minimize,
    Maximize,
    Close,
}

impl WindowButton {
    fn label(self) -> &'static str {
        match self {
            Self::Minimize => "Minimize window",
            Self::Maximize => "Maximize window",
            Self::Close => "Close window",
        }
    }
}

pub struct LabTools {
    pub lab: Lab,
    pub state: UiState,
    path: PathBuf,
    save: SaveState,
    applied_theme: ThemeChoice,
    last_title: String,
    read_only: bool,
    /// Lock on the data file, released when the app is dropped.
    _lock: Option<std::fs::File>,
    /// Why the data file could not be loaded. While set, nothing is written to it.
    load_error: Option<String>,
    /// Closing was stopped because the last changes could not be saved.
    close_blocked: bool,
    quit_unsaved: bool,
    snapshot: Option<(PathBuf, u32)>,
    frames: u32,
    resize: Option<ResizeDrag>,
}

impl LabTools {
    pub fn new(cc: &eframe::CreationContext<'_>, launch: Launch) -> Self {
        let mut app = Self::open(storage::data_path(), launch.demo);
        if let Some(theme) = launch.theme {
            app.lab.settings.theme = theme;
        }
        if let Some(view) = launch.view.as_deref().and_then(View::from_key) {
            app.state.view = view;
        }
        theme::apply(&cc.egui_ctx, app.lab.settings.theme);
        app.applied_theme = app.lab.settings.theme;
        app.snapshot = launch.snapshot.map(|path| (path, 3));
        app
    }

    /// Loads the lab at `path`, or the example lab when `demo` is set. A file
    /// that cannot be loaded leaves the app unable to write to it.
    fn open(path: PathBuf, demo: bool) -> Self {
        // Taken before loading, so the file read is the file we own.
        let (lock, locked) = match (!demo).then(|| storage::lock(&path)) {
            Some(Ok(lock)) => (lock, None),
            Some(Err(err)) => (None, Some(err)),
            None => (None, None),
        };
        let (lab, load_error) = if demo {
            (Lab::demo(), None)
        } else {
            match storage::load(&path) {
                Ok(lab) => (lab, None),
                Err(err) => (Lab::default(), Some(err)),
            }
        };
        let load_error = load_error.or(locked);
        let applied_theme = lab.settings.theme;
        Self {
            lab,
            state: UiState::default(),
            path,
            save: SaveState {
                dirty: false,
                last_saved: None,
                error: None,
                last_attempt: None,
            },
            applied_theme,
            last_title: String::new(),
            read_only: demo || load_error.is_some(),
            _lock: lock,
            load_error,
            close_blocked: false,
            quit_unsaved: false,
            snapshot: None,
            frames: 0,
            resize: None,
        }
    }

    fn not_written(&self) -> &'static str {
        if self.load_error.is_some() {
            "Not saved: saving is off, see the message at the top"
        } else {
            "Example lab is not written to disk"
        }
    }

    fn save_now(&mut self) {
        self.persist();
        if self.read_only {
            self.state.notify(self.not_written());
        } else if let Some(err) = &self.save.error {
            self.state.notify(err.clone());
        } else {
            self.state.notify("Saved");
        }
    }

    fn persist(&mut self) {
        if self.read_only {
            return;
        }
        match storage::save(&self.lab, &self.path) {
            Ok(()) => {
                self.save.dirty = false;
                self.save.last_saved = Some(Local::now());
                self.save.error = None;
            }
            Err(err) => {
                self.save.error = Some(err);
                self.save.dirty = true;
            }
        }
        self.save.last_attempt = Some(Instant::now());
    }

    fn ensure_theme(&mut self, ctx: &egui::Context) {
        if self.lab.settings.theme != self.applied_theme {
            theme::apply(ctx, self.lab.settings.theme);
            self.applied_theme = self.lab.settings.theme;
        }
    }

    fn ensure_title(&mut self, ctx: &egui::Context) {
        let title = format!("LabTools — {}", self.lab.display_name());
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
        let id = actions::add_timer(&mut self.lab, label, secs);
        if let Some(timer) = self.lab.timers.iter_mut().find(|t| t.id == id) {
            timer.start(Local::now());
        }
        self.state.view = View::Timers;
        self.save.dirty = true;
    }

    /// Backs up the current lab before it is replaced. `false` means the
    /// replacement must not happen. A read-only lab has nothing on disk to lose.
    fn backed_up(&mut self) -> bool {
        if self.read_only {
            return true;
        }
        match storage::backup(&self.lab, &self.path) {
            Ok(_) => true,
            Err(err) => {
                self.state.notify(format!("Nothing was changed. {err}"));
                false
            }
        }
    }

    fn replace_lab(&mut self, lab: Lab, message: &str) {
        self.lab = lab;
        self.state.clear_selection();
        self.state.notify(message);
        if !self.read_only {
            self.save.dirty = true;
        }
    }

    fn load_example(&mut self) {
        if !self.backed_up() {
            return;
        }
        let mut lab = Lab::demo();
        lab.settings.theme = self.lab.settings.theme;
        if !self.lab.name.trim().is_empty() {
            lab.name = self.lab.name.clone();
        }
        self.replace_lab(lab, "Example lab loaded");
    }

    fn clear_data(&mut self) {
        if !self.backed_up() {
            return;
        }
        let lab = Lab {
            name: self.lab.name.clone(),
            settings: self.lab.settings.clone(),
            ..Lab::default()
        };
        self.replace_lab(lab, "Lab data cleared");
    }

    fn restore(&mut self, backup: &std::path::Path) {
        if self.read_only {
            self.state.notify(self.not_written());
            return;
        }
        // `load` reads a missing file as an empty lab, which must not happen here.
        let loaded = if backup.is_file() {
            storage::load(backup)
        } else {
            Err(format!("{} no longer exists", backup.display()))
        };
        match loaded {
            Ok(lab) => {
                if self.backed_up() {
                    self.replace_lab(lab, "Backup restored");
                    self.persist();
                }
            }
            Err(err) => self.state.notify(err),
        }
    }

    fn export_backup(&mut self) {
        if self.read_only {
            self.state.notify(self.not_written());
            return;
        }
        match storage::backup(&self.lab, &self.path) {
            Ok(path) => {
                let shown = storage::short_path(&path);
                self.state.notify(format!("Backup written to {shown}"));
            }
            Err(err) => self.state.notify(err),
        }
    }

    fn handle_shortcuts(&mut self, ui: &mut egui::Ui) {
        use egui::{Key, KeyboardShortcut, Modifiers};

        let new_entry = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
        let save = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
        let sidebar = KeyboardShortcut::new(Modifiers::COMMAND, Key::B);
        let prefs = KeyboardShortcut::new(Modifiers::COMMAND, Key::Comma);

        if ui.input_mut(|i| i.consume_shortcut(&save)) {
            self.save_now();
        }
        if ui.input_mut(|i| i.consume_shortcut(&sidebar)) {
            self.state.sidebar = !self.state.sidebar;
        }
        if ui.input_mut(|i| i.consume_shortcut(&prefs)) {
            self.state.view = View::Settings;
        }
        if !self.state.modal_open() && ui.input_mut(|i| i.consume_shortcut(&new_entry)) {
            actions::new_note(&mut self.lab, &mut self.state);
            self.save.dirty = true;
        }

        let keys = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
            Key::Num9,
        ];
        // Settings, last in `View::ALL`, is reached with Ctrl+comma.
        if !self.state.modal_open() {
            for (index, key) in keys.into_iter().enumerate() {
                if ui.input_mut(|i| {
                    i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, key))
                }) {
                    self.state.view = View::ALL[index];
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
                let bar = ui.max_rect();
                let drag = ui.interact(
                    bar,
                    egui::Id::unique("titlebar-drag"),
                    egui::Sense::click_and_drag(),
                );
                if drag.drag_started_by(egui::PointerButton::Primary) {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if drag.double_clicked_by(egui::PointerButton::Primary) {
                    let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                }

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
                    let lab = theme::elide(
                        ui,
                        self.lab.display_name(),
                        &egui::FontId::proportional(theme::T_LABEL),
                        160.0,
                    );
                    ui.label(RichText::new(lab).size(theme::T_LABEL).color(p.muted));

                    ui.add_space(theme::SP_MD);
                    egui::MenuBar::new().ui(ui, |ui| {
                        self.menus(ui);
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.window_button(ui, WindowButton::Close) {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if self.window_button(ui, WindowButton::Maximize) {
                            let maximized =
                                ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
                            ui.ctx()
                                .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                        }
                        if self.window_button(ui, WindowButton::Minimize) {
                            ui.ctx()
                                .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                        ui.add_space(theme::SP_MD);
                        self.save_indicator(ui);
                    });
                });
            });
    }

    /// The window is undecorated, so these bands are its only resize handles. See
    /// [`bands`] for why only the right and bottom edges have one.
    fn resize_edges(&mut self, ui: &mut egui::Ui) {
        use egui::ResizeDirection as Dir;
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            self.resize = None;
            return;
        }
        let pointer = ctx.input(|i| i.pointer.interact_pos());

        if let Some(drag) = self.resize {
            let cancelled = !ctx.input(|i| i.pointer.primary_down())
                || ctx.input(|i| i.key_pressed(egui::Key::Escape))
                || ctx.input(|i| i.viewport().focused == Some(false));
            if cancelled {
                self.resize = None;
                return;
            }
            let Some(now) = pointer else { return };
            ctx.set_cursor_icon(resize_cursor(drag.direction));
            ctx.request_repaint();
            paint_border(&ctx, Some(drag.direction));

            // The drag is absolute against the press point, so a frame the window
            // layer drops cannot make the edge drift away from the pointer.
            let delta = now - drag.pointer;
            if delta.length() < DRAG_THRESHOLD {
                return;
            }
            let mut size = drag.size;
            if matches!(drag.direction, Dir::East | Dir::SouthEast) {
                size.x = (drag.size.x + delta.x).max(MIN_WIDTH);
            }
            if matches!(drag.direction, Dir::South | Dir::SouthEast) {
                size.y = (drag.size.y + delta.y).max(MIN_HEIGHT);
            }
            if (size - drag.size).length() > 0.25 {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            }
            return;
        }

        let content = ctx.content_rect();
        let mut hot = None;
        for (index, (direction, rect)) in bands(content).into_iter().enumerate() {
            let response = ui.interact(
                rect,
                egui::Id::unique(("resize-edge", index)),
                egui::Sense::drag(),
            );
            if response.hovered() {
                ctx.set_cursor_icon(resize_cursor(direction));
                hot = Some(direction);
            }
            if response.hovered() && ctx.input(|i| i.pointer.primary_pressed()) {
                self.resize = Some(ResizeDrag {
                    direction,
                    pointer: ctx
                        .input(|i| i.pointer.press_origin())
                        .unwrap_or_else(|| rect.center()),
                    size: content.size(),
                });
                ctx.request_repaint();
            }
        }

        // The top strip is the title bar, so the left edge is the only one that
        // leaves a press with nothing to do.
        let west = egui::Rect::from_min_max(
            pos2(content.left(), content.top() + EDGE_BAND),
            pos2(content.left() + EDGE_BAND, content.bottom() - EDGE_BAND),
        );
        if pointer.is_some_and(|pos| west.contains(pos))
            && ctx.input(|i| i.pointer.primary_pressed())
        {
            self.state
                .notify("The left edge can't resize this window — drag the right or bottom edge.");
        }
        paint_border(&ctx, hot);
    }

    fn window_button(&self, ui: &mut egui::Ui, kind: WindowButton) -> bool {
        let p = theme::palette(ui);
        let (rect, response) = ui.allocate_exact_size(vec2(36.0, 26.0), egui::Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
        let close = kind == WindowButton::Close;
        let color = if response.hovered() {
            if close { p.bad } else { p.text }
        } else {
            p.muted
        };
        if response.hovered() {
            let fill = if close { p.bad_soft } else { p.hover };
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(4), fill);
        }
        let c = rect.center();
        let stroke = egui::Stroke::new(1.2, color);
        match kind {
            WindowButton::Minimize => {
                ui.painter()
                    .line_segment([c + vec2(-4.0, 0.0), c + vec2(4.0, 0.0)], stroke);
            }
            WindowButton::Maximize if maximized => {
                ui.painter().rect_stroke(
                    egui::Rect::from_center_size(c + vec2(1.5, 1.5), vec2(7.0, 7.0)),
                    egui::CornerRadius::same(1),
                    stroke,
                    egui::StrokeKind::Middle,
                );
                ui.painter().rect_stroke(
                    egui::Rect::from_center_size(c - vec2(1.5, 1.5), vec2(7.0, 7.0)),
                    egui::CornerRadius::same(1),
                    stroke,
                    egui::StrokeKind::Middle,
                );
            }
            WindowButton::Maximize => {
                ui.painter().rect_stroke(
                    egui::Rect::from_center_size(c, vec2(9.0, 9.0)),
                    egui::CornerRadius::same(1),
                    stroke,
                    egui::StrokeKind::Middle,
                );
            }
            WindowButton::Close => {
                ui.painter()
                    .line_segment([c + vec2(-4.0, -4.0), c + vec2(4.0, 4.0)], stroke);
                ui.painter()
                    .line_segment([c + vec2(4.0, -4.0), c + vec2(-4.0, 4.0)], stroke);
            }
        }
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, kind.label()));
        response.clicked()
    }

    /// The one place the save state shows. After a failure, clicking retries.
    fn save_indicator(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui);
        let (text, tone) = if let Some(err) = &self.save.error {
            let _ = err;
            ("Save failed".to_owned(), Tone::Bad)
        } else if self.load_error.is_some() {
            ("Saving off".to_owned(), Tone::Bad)
        } else if self.read_only {
            ("Example data, not saved".to_owned(), Tone::Neutral)
        } else if self.save.dirty {
            ("Unsaved".to_owned(), Tone::Warn)
        } else if let Some(saved) = self.save.last_saved {
            (format!("Saved {}", format_time(saved)), Tone::Neutral)
        } else {
            ("Not saved yet".to_owned(), Tone::Neutral)
        };
        // Painted at an exact width: the title bar lays out right-to-left, and a
        // nested layout there would take the window buttons' space.
        let color = theme::tone_fg(&p, tone);
        let galley = ui.painter().layout_no_wrap(
            text.clone(),
            egui::FontId::proportional(theme::T_LABEL),
            color,
        );
        let sense = if self.save.error.is_some() {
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
        if let Some(err) = &self.save.error {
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
            if Self::menu_item(ui, "New notebook entry", Some(&format!("{MOD}+N"))) {
                actions::new_note(&mut self.lab, &mut self.state);
                self.save.dirty = true;
                ui.close();
            }
            if Self::menu_item(ui, "New protocol", None) {
                actions::new_protocol(&mut self.lab, &mut self.state);
                self.save.dirty = true;
                ui.close();
            }
            if Self::menu_item(ui, "New plate", None) {
                actions::new_plate(&mut self.lab, &mut self.state);
                self.save.dirty = true;
                ui.close();
            }
            if Self::menu_item(ui, "New cell line", None) {
                actions::new_culture(&mut self.lab, &mut self.state);
                self.save.dirty = true;
                ui.close();
            }
            if Self::menu_item(ui, "New reagent", None) {
                actions::new_reagent(&mut self.lab, &mut self.state);
                self.save.dirty = true;
                ui.close();
            }
            ui.separator();
            if Self::menu_item(ui, "Save now", Some(&format!("{MOD}+S"))) {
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
            if Self::menu_item(ui, "Preferences", Some(&format!("{MOD}+,"))) {
                self.state.view = View::Settings;
                ui.close();
            }
            ui.menu_button("Theme", |ui| {
                for choice in ThemeChoice::ALL {
                    if ui
                        .selectable_value(&mut self.lab.settings.theme, choice, choice.label())
                        .changed()
                    {
                        self.save.dirty = true;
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
            for (index, view) in View::ALL.into_iter().enumerate() {
                if Self::menu_item(ui, view.label(), Some(&shortcut_for(index))) {
                    self.state.view = view;
                    ui.close();
                }
            }
            ui.separator();
            if Self::menu_item(ui, "Toggle sidebar", Some(&format!("{MOD}+B"))) {
                self.state.sidebar = !self.state.sidebar;
                ui.close();
            }
            if Self::menu_item(ui, "Keyboard shortcuts", None) {
                self.state.show_shortcuts = true;
                ui.close();
            }
        });

        ui.menu_button("Tools", |ui| {
            ui.set_min_width(220.0);
            // Built from the tab list, so the menu and the calculator screen can
            // never drift apart in names or in what is reachable.
            ui.menu_button("Calculators", |ui| {
                for (tab, label) in CalcTab::ALL {
                    if Self::menu_item(ui, label, None) {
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
                self.state.show_shortcuts = true;
                ui.close();
            }
            if Self::menu_item(ui, "Load example lab", None) {
                self.state.load_example_confirm = true;
                ui.close();
            }
            ui.separator();
            if Self::menu_item(ui, "About LabTools", None) {
                self.state.show_about = true;
                ui.close();
            }
        });
    }

    fn nav(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui);
        let needs_passage = self.lab.needs_passage();
        let low = self.lab.low_stock();
        let timers_done = self
            .lab
            .timers
            .iter()
            .filter(|t| t.done && !t.acknowledged)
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
                let sections: [(&str, &[View]); 3] = [
                    (
                        "Records",
                        &[
                            View::Overview,
                            View::Notebook,
                            View::Protocols,
                            View::Plates,
                        ],
                    ),
                    (
                        "Cells and materials",
                        &[View::Culture, View::Stocks, View::Inventory],
                    ),
                    ("Bench", &[View::Timers, View::Calculators]),
                ];
                let mut chosen = None;
                let mut item = |ui: &mut egui::Ui, view: View, alerts: usize| {
                    let index = View::ALL.iter().position(|v| *v == view).unwrap_or(0);
                    if theme::nav_item(ui, view.label(), alerts, self.state.view == view)
                        .on_hover_text(shortcut_for(index))
                        .clicked()
                    {
                        chosen = Some(view);
                    }
                };
                for (title, views) in sections {
                    ui.add_space(theme::SP_MD);
                    theme::caption(ui, title);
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
        let Some(err) = &self.load_error else { return };
        let p = theme::palette(ui);
        egui::Panel::top("load-error")
            .frame(
                egui::Frame::NONE
                    .fill(p.bg)
                    .inner_margin(Margin::symmetric(14, 8)),
            )
            .show(ui, |ui| {
                ui.label(RichText::new(err).size(theme::T_LABEL).color(p.bad));
                ui.label(
                    RichText::new(
                        "Saving is off: nothing you do here will be kept. Fix the problem above, then restart LabTools.",
                    )
                    .size(theme::T_LABEL)
                    .color(p.bad),
                );
            });
    }

    fn central(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(p.bg))
            .show(ui, |ui| {
                let mut dirty = self.save.dirty;
                match self.state.view {
                    View::Overview => {
                        views::dashboard::show(ui, &mut self.lab, &mut self.state, &mut dirty)
                    }
                    View::Notebook => {
                        views::notebook::show(ui, &mut self.lab, &mut self.state, &mut dirty)
                    }
                    View::Protocols => {
                        views::protocols::show(ui, &mut self.lab, &mut self.state, &mut dirty)
                    }
                    View::Plates => {
                        views::plates::show(ui, &mut self.lab, &mut self.state, &mut dirty)
                    }
                    View::Culture => {
                        views::culture::show(ui, &mut self.lab, &mut self.state, &mut dirty)
                    }
                    View::Inventory => {
                        views::inventory::show(ui, &mut self.lab, &mut self.state, &mut dirty)
                    }
                    View::Stocks => {
                        views::stocks::show(ui, &mut self.lab, &mut self.state, &mut dirty)
                    }
                    View::Timers => {
                        views::timers::show(ui, &mut self.lab, &mut self.state, &mut dirty)
                    }
                    View::Calculators => {
                        views::calculators::show(ui, &mut self.lab, &mut self.state, &mut dirty)
                    }
                    View::Settings => views::settings::show(
                        ui,
                        &mut self.lab,
                        &mut self.state,
                        &mut dirty,
                        &self.path,
                    ),
                }
                self.save.dirty = dirty;
            });
    }

    fn modals(&mut self, ctx: &egui::Context) {
        if self.state.load_example_confirm {
            let mut open = true;
            if theme::confirm(
                ctx,
                "load-example",
                &mut open,
                "Load the example lab?",
                "This replaces everything currently in this lab with the example data. Export a backup first if you want to keep it.",
                "Load example lab",
            ) {
                self.load_example();
            }
            self.state.load_example_confirm = open;
        }
        if let Some(backup) = self.state.restore_confirm.clone() {
            let mut open = true;
            let name = backup.file_name().unwrap_or_default().to_string_lossy();
            if theme::confirm(
                ctx,
                "restore-backup",
                &mut open,
                "Restore this backup?",
                &format!(
                    "{name} replaces everything in this lab. The current lab is backed up first."
                ),
                "Restore",
            ) {
                self.restore(&backup);
                open = false;
            }
            if !open {
                self.state.restore_confirm = None;
            }
        }
        if self.close_blocked {
            self.close_blocked_modal(ctx);
        }
        if self.state.show_shortcuts {
            shortcuts_modal(ctx, &mut self.state.show_shortcuts);
        }
        if self.state.show_about {
            about_modal(ctx, &mut self.state.show_about);
        }
    }

    fn close_blocked_modal(&mut self, ctx: &egui::Context) {
        let p = theme::palette_for(ctx.style_of(ctx.theme()).visuals.dark_mode);
        let modal = egui::Modal::new(egui::Id::unique("close-blocked")).show(ctx, |ui| {
            ui.set_max_width(380.0);
            ui.label(
                RichText::new("Your changes are not saved")
                    .size(theme::T_TITLE)
                    .color(p.text),
            );
            ui.add_space(4.0);
            let err = self.save.error.as_deref().unwrap_or_default();
            ui.label(RichText::new(err).size(theme::T_LABEL).color(p.muted));
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if theme::primary_button(ui, "Try again").clicked() {
                    self.persist();
                    if !self.save.dirty {
                        self.close_blocked = false;
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                if theme::danger_button(ui, "Quit without saving").clicked() {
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

    fn handle_pending(&mut self) {
        if self.state.force_save {
            self.state.force_save = false;
            self.save_now();
        }
        if self.state.export_backup {
            self.state.export_backup = false;
            self.export_backup();
        }
        if self.state.load_example {
            self.state.load_example = false;
            self.load_example();
        }
        if self.state.clear_data {
            self.state.clear_data = false;
            self.clear_data();
        }
    }

    fn tick_timers(&mut self) {
        let now = Local::now();
        let mut changed = false;
        for timer in &mut self.lab.timers {
            changed |= timer.tick(now);
        }
        if changed {
            self.state.notify("A timer finished");
            self.save.dirty = true;
        }
    }

    fn autosave(&mut self, ctx: &egui::Context) {
        if !self.save.dirty || self.read_only {
            return;
        }
        let due = self
            .save
            .last_attempt
            .is_none_or(|at| at.elapsed().as_millis() > 900);
        if due {
            self.persist();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(900));
        }
    }

    fn handle_snapshot(&mut self, ctx: &egui::Context) {
        let Some((path, target_frame)) = self.snapshot.clone() else {
            return;
        };
        if self.frames < target_frame {
            self.frames += 1;
            ctx.request_repaint();
            return;
        }
        self.snapshot = None;
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let close_ctx = ctx.clone();
        let saved = path.clone();
        ctx.request_screenshot(move |image| {
            let [width, height] = image.size;
            match image::save_buffer(
                &saved,
                image.as_raw(),
                width as u32,
                height as u32,
                image::ExtendedColorType::Rgba8,
            ) {
                Ok(()) => eprintln!("snapshot written: {}", saved.display()),
                Err(err) => eprintln!("snapshot failed: {err}"),
            }
            close_ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        });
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
        if self.state.sidebar {
            self.nav(ui);
        }
        self.central(ui);
        self.resize_edges(ui);
        self.toast(ui.ctx());
        self.modals(ui.ctx());

        if ui.ctx().input(|i| i.viewport().close_requested())
            && self.save.dirty
            && !self.read_only
            && !self.quit_unsaved
        {
            self.persist();
            if self.save.dirty {
                self.close_blocked = true;
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
        }

        self.handle_pending();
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

        self.handle_snapshot(ui.ctx());
    }
}

impl eframe::App for LabTools {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.ui_root(ui);
    }
}

/// The keys that open `View::ALL[index]`.
fn shortcut_for(index: usize) -> String {
    if index < 9 {
        format!("{MOD}+{}", index + 1)
    } else {
        format!("{MOD}+,")
    }
}

fn shortcuts_modal(ctx: &egui::Context, open: &mut bool) {
    let p = theme::palette_for(ctx.style_of(ctx.theme()).visuals.dark_mode);
    let modal = egui::Modal::new(egui::Id::unique("shortcuts-modal")).show(ctx, |ui| {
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
                    ("New notebook entry", &format!("{MOD}+N")),
                    ("Save now", &format!("{MOD}+S")),
                    ("Preferences", &format!("{MOD}+,")),
                    ("Toggle sidebar", &format!("{MOD}+B")),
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
                    ui.label(RichText::new(label).size(theme::T_LABEL).color(p.text));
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
            *open = false;
        }
    });
    if modal.should_close() {
        *open = false;
    }
}

fn about_modal(ctx: &egui::Context, open: &mut bool) {
    let p = theme::palette_for(ctx.style_of(ctx.theme()).visuals.dark_mode);
    let modal = egui::Modal::new(egui::Id::unique("about-modal")).show(ctx, |ui| {
        ui.set_max_width(390.0);
        ui.label(RichText::new("LabTools").size(theme::T_TITLE).color(p.text));
        ui.label(RichText::new(VERSION).size(theme::T_LABEL).color(p.muted));
        ui.add_space(10.0);
        ui.label(
            RichText::new(
                "A local-first bench companion for molecular and cell biology labs. Notebook, protocols, cultures, reagents, freezer stocks and the calculations that come up every day — kept in one JSON file you own.",
            )
            .size(theme::T_LABEL)
            .color(p.muted),
        );
        ui.add_space(10.0);
        ui.label(
            RichText::new("Data stays on this computer. No account, no sync, no telemetry.")
                .size(theme::T_LABEL)
                .color(p.muted),
        );
        ui.add_space(14.0);
        if ui.button("Close").clicked() {
            *open = false;
        }
    });
    if modal.should_close() {
        *open = false;
    }
}

#[cfg(test)]
mod session {
    use super::*;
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
        assert!(!first.read_only && second.read_only);
        actions::new_note(&mut first.lab, &mut first.state);
        first.persist();
        second.persist();
        assert_eq!(storage::load(&path).unwrap().notebook.len(), 1);
        drop(first);
        drop(second);
        assert!(!app_at(&path).read_only);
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
        app.applied_theme = match app.lab.settings.theme {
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
        assert_eq!(h.state().lab.notebook.len(), 0);
        assert!(
            exists(&h, "Set up the bench"),
            "empty overview should offer setup"
        );

        // --- Write an entry. ---
        keys(&mut h, Key::Num2);
        assert_eq!(h.state().state.view, View::Notebook);
        click(&mut h, "Write the first entry", 0);
        assert_eq!(h.state().lab.notebook.len(), 1, "entry should be created");

        type_into(&mut h, 1, "Passage check — HeLa");
        let title = h.state().lab.notebook[0].title.clone();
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
        let body = h.state().lab.notebook[0].body.clone();
        assert!(
            body.contains("T75"),
            "body should keep typed text, got {body:?}"
        );

        // --- Write and run a protocol. ---
        keys(&mut h, Key::Num3);
        click(&mut h, "Write a protocol", 0);
        assert_eq!(h.state().lab.protocols.len(), 1);
        type_into(&mut h, 1, "Heat-shock transformation");
        assert_eq!(h.state().lab.protocols[0].name, "Heat-shock transformation");

        click(&mut h, "Add step", 0);
        assert_eq!(h.state().lab.protocols[0].steps.len(), 2, "second step");
        click(&mut h, "Start protocol", 0);
        assert!(
            h.state().lab.protocols[0].run.is_some(),
            "protocol run should start"
        );
        click(&mut h, "Next step", 0);
        let run = h.state().lab.protocols[0]
            .run
            .clone()
            .expect("run continues");
        assert_eq!(run.step, 1, "run should advance to the second step");

        // --- Start a bench timer. ---
        keys(&mut h, Key::Num8);
        click(&mut h, "New timer", 0);
        type_into(&mut h, 0, "Blocking — 5% milk");
        click(&mut h, "Start timer", 0);
        assert_eq!(h.state().lab.timers.len(), 1, "timer should exist");
        assert!(h.state().lab.timers[0].is_running(), "timer should run");
        assert_eq!(h.state().lab.timers[0].label, "Blocking — 5% milk");
        let before_restart = h.state().lab.timers[0].remaining_secs(Local::now());
        assert!(before_restart > 200, "5 min timer, got {before_restart}s");

        // --- Record a passage. ---
        keys(&mut h, Key::Num5);
        click(&mut h, "Add a cell line", 0);
        assert_eq!(h.state().lab.cultures.len(), 1);
        type_into(&mut h, 1, "HeLa");
        assert_eq!(h.state().lab.cultures[0].line, "HeLa");

        click(&mut h, "Record passage", 0);
        assert!(exists(&h, "Record a passage"), "passage dialog should open");
        click(&mut h, "Record passage", 1);
        assert_eq!(
            h.state().lab.cultures[0].passage,
            1,
            "passage number should advance"
        );
        assert_eq!(
            h.state().lab.notebook.len(),
            2,
            "passage should file a note"
        );
        assert!(
            h.state()
                .lab
                .notebook
                .iter()
                .any(|n| n.title == "Passaged HeLa — P1"),
            "passage note title"
        );

        // --- Let autosave write, then quit. ---
        settle(&mut h);
        assert!(!h.state().save.dirty, "autosave should have flushed");
        assert!(path.exists(), "data file should be on disk");
        drop(h);

        // --- Reopen the file as the app would. ---
        let mut h = open(path.clone());
        let lab = &h.state().lab;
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
        let after_wait = h.state().lab.timers[0].remaining_secs(Local::now());
        assert!(
            after_wait <= after_restart - 2,
            "timer should tick down while open: {after_restart} -> {after_wait}"
        );

        // --- Finish the run and confirm it closes cleanly. ---
        keys(&mut h, Key::Num3);
        click(&mut h, "Finish protocol", 0);
        assert!(
            h.state().lab.protocols[0].run.is_none(),
            "finishing the last step should close the run"
        );
    }

    /// A timer that ran out while the app was closed is reported on opening.
    #[test]
    fn timer_that_ends_while_closed_reports_finished() {
        let path = scratch("expired");
        let mut lab = Lab::default();
        let id = actions::add_timer(&mut lab, "Spin", 60);
        if let Some(timer) = lab.timers.iter_mut().find(|t| t.id == id) {
            timer.paused_secs = 60;
            timer.ends_at = Some(Local::now() - chrono::Duration::seconds(30));
        }
        storage::save(&lab, &path).expect("seed a running timer");

        let mut h = open(path);
        keys(&mut h, Key::Num8);
        assert!(
            h.state().lab.timers[0].done,
            "expired timer should be marked done"
        );
        assert!(
            !h.state().lab.timers[0].is_running(),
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
    fn a_corner_border_highlights_both_sides() {
        use egui::ResizeDirection as Dir;
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), vec2(100.0, 60.0));
        assert_eq!(edge_lines(Dir::South, rect).1, None);
        let (first, second) = edge_lines(Dir::SouthEast, rect);
        assert_eq!(first, [rect.left_bottom(), rect.right_bottom()]);
        assert_eq!(second, Some([rect.right_top(), rect.right_bottom()]));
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
        assert_eq!(h.state().lab.notebook.len(), 1);
        settle(&mut h);
        keys(&mut h, Key::S);
        assert_eq!(std::fs::read(&path).unwrap(), text.as_bytes());
        let error = h.state().load_error.clone().expect("load error is kept");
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
            assert_eq!(app.load_error, None);
            assert!(!app.read_only);
        }
    }

    #[test]
    fn an_onboarding_record_survives_a_restart() {
        let path = scratch("onboarding");
        let mut h = open(path.clone());
        click(&mut h, "Add line", 0);
        settle(&mut h);
        assert_eq!(app_at(&path).lab.cultures.len(), 1);
    }

    fn content(lab: &Lab) -> serde_json::Value {
        serde_json::to_value(lab).unwrap()
    }

    #[test]
    fn a_backup_restores_the_same_content() {
        let path = scratch("restore");
        let mut app = app_at(&path);
        app.lab = Lab::demo();
        let before = content(&app.lab);

        app.clear_data();
        app.clear_data();
        let backups = storage::backups(&path);
        assert_eq!(backups.len(), 2, "same-second backups must not collide");

        let original = backups.last().unwrap().clone();
        app.restore(&original);
        assert_eq!(content(&app.lab), before);
        assert_eq!(content(&app_at(&path).lab), before);
        assert_eq!(storage::backups(&path).len(), 3);

        app.restore(&path.with_file_name("missing.json"));
        assert_eq!(content(&app.lab), before);
    }

    #[test]
    fn nothing_is_destroyed_when_the_backup_fails() {
        let path = scratch("backup-fails");
        std::fs::write(storage::backups_dir(&path), "in the way").unwrap();
        let mut app = app_at(&path);
        app.lab = Lab::demo();
        let before = content(&app.lab);
        app.clear_data();
        app.load_example();
        assert_eq!(content(&app.lab), before);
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
        assert_eq!(app_at(&path).lab.notebook.len(), 1);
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
        for (_, label) in CalcTab::ALL {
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
        h.state_mut().lab = Lab::default();
        actions::new_plate(&mut h.state_mut().lab, &mut UiState::default());
        h.state_mut().state.view = View::Plates;
        h.run_steps(4);
        h
    }

    fn selected_wells(h: &H<'_>) -> usize {
        h.state().state.plate.selected.len()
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
        let plate = &h.state().lab.plates[0];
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
        assert_eq!(h.state().lab.plates[0].wells.len(), 12);
        click(&mut h, "24 h (12)", 0);
        assert_eq!(selected_wells(&h), 12);
        click(&mut h, "Clear wells", 0);
        assert!(exists(&h, "Clear these wells?"));
        click(&mut h, "Clear wells", 1);
        assert!(h.state().lab.plates[0].wells.is_empty());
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
        assert!(h.state().lab.plates[0].wells.is_empty());
        click(&mut h, "Apply to 1 well", 0);
        assert_eq!(
            h.state().lab.plates[0].well((1, 1)).unwrap().sample,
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
        let batch = &h.state().lab.freezes[0];
        assert_eq!((batch.line.as_str(), batch.remaining()), ("HeLa", 1));
        assert_eq!(batch.culture_id, Some(h.state().lab.cultures[0].id));

        click(&mut h, "Thaw", 0);
        let today = crate::model::today().format("%Y-%m-%d").to_string();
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
        assert_eq!(h.state().lab.freezes[0].remaining(), 1, "invalid date");
        click(&mut h, "Today", 1);
        click(&mut h, "Record thaw", 0);
        assert_eq!(h.state().lab.freezes[0].remaining(), 0);
        click(&mut h, "Remove thaw", 0);
        assert_eq!(h.state().lab.freezes[0].remaining(), 0, "asks first");
        click(&mut h, "Remove", 0);
        assert_eq!(h.state().lab.freezes[0].remaining(), 1);
        click(&mut h, "Thaw", 0);
        click(&mut h, "Record thaw", 0);
        click(&mut h, "Thaw", 0);
        assert!(
            !exists(&h, "Record thaw"),
            "an empty batch cannot be thawed"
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

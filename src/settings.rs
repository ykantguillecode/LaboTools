//! Preferences, data location and lab-level actions.

use std::path::Path;

use egui::{RichText, Sense, Stroke, vec2};

use crate::lab::{Accent, Area, Lab, Settings, ThemeChoice};
use crate::storage;
use crate::theme::{SP_SM, T_LABEL};
use crate::ui_state::{AppDialog, UiState};
use crate::widgets;

/// What only the app can do, because it needs the open file.
pub enum Request {
    Save,
    ExportBackup,
}

pub fn show(
    ui: &mut egui::Ui,
    lab: &mut Lab,
    st: &mut UiState,
    dirty: &mut bool,
    path: &Path,
) -> Option<Request> {
    let mut request = None;
    widgets::page(ui, 560.0, |ui| {
        ui.set_max_width(ui.available_width().min(560.0));
        widgets::page_header(
            ui,
            "Settings",
            "Lab identity, appearance and where the data lives.",
            |_ui| {},
        );

        widgets::section(ui, "Lab");
        *dirty |= widgets::text(ui, "Name, shown in the title bar", &mut lab.name);

        look_form(ui, &mut lab.settings, dirty);
        areas_form(ui, &mut lab.settings, dirty);

        widgets::section(ui, "Data");
        ui.label(
            RichText::new(storage::short_path(path))
                .size(T_LABEL)
                .monospace(),
        )
        .on_hover_text(path.display().to_string());
        widgets::caption(
            ui,
            "One JSON file, written atomically. Nothing leaves this computer.",
        );
        ui.add_space(SP_SM);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Save now").clicked() {
                request = Some(Request::Save);
            }
            if ui.button("Export backup").clicked() {
                request = Some(Request::ExportBackup);
            }
            if ui.button("Copy path").clicked() {
                ui.ctx().copy_text(path.display().to_string());
            }
            if ui.button("Load example lab").clicked() {
                st.dialog = Some(AppDialog::LoadExample);
            }
        });

        widgets::section(ui, "Backups");
        let backups = storage::backups(path);
        if backups.is_empty() {
            widgets::caption(ui, "No backups yet.");
        }
        egui::Grid::new("backups").num_columns(2).show(ui, |ui| {
            for backup in backups {
                let name = backup.file_name().unwrap_or_default();
                ui.label(
                    RichText::new(name.to_string_lossy())
                        .size(T_LABEL)
                        .monospace(),
                );
                if ui.button("Restore").clicked() {
                    st.dialog = Some(AppDialog::Restore(backup.clone()));
                }
                ui.end_row();
            }
        });

        widgets::section(ui, "Help");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Keyboard shortcuts").clicked() {
                st.dialog = Some(AppDialog::Shortcuts);
            }
            if ui.button("About Severo").clicked() {
                st.dialog = Some(AppDialog::About);
            }
            widgets::caption(ui, crate::app::VERSION);
        });

        widgets::section(ui, "Clear the lab");
        widgets::caption(
            ui,
            "Removes every entry, protocol, culture and reagent. A backup is written first.",
        );
        if widgets::danger_button(ui, "Clear all data").clicked() {
            st.dialog = Some(AppDialog::ClearData);
        }
    });

    request
}

/// Theme, accent, size and motion; shared with the setup assistant.
pub fn look_form(ui: &mut egui::Ui, settings: &mut Settings, dirty: &mut bool) {
    widgets::section(ui, "Appearance");
    *dirty |= widgets::tabs(
        ui,
        &mut settings.theme,
        &ThemeChoice::ALL.map(|c| (c, c.label())),
    );
    widgets::caption(ui, "Follow system switches with the desktop.");

    widgets::section(ui, "Accent");
    *dirty |= accent_picker(ui, &mut settings.accent);

    widgets::section(ui, "Size");
    *dirty |= widgets::tabs(
        ui,
        &mut settings.scale,
        &SCALES.map(|s| (s, scale_label(s))),
    );
    widgets::caption(
        ui,
        &format!(
            "Scales text and controls. {} + and − zoom for now without changing it.",
            crate::ui_state::MOD
        ),
    );
    *dirty |= ui
        .checkbox(&mut settings.reduce_motion, "Reduce motion")
        .changed();
}

/// Which lines of work show in the sidebar; shared with the setup assistant.
pub fn areas_form(ui: &mut egui::Ui, settings: &mut Settings, dirty: &mut bool) {
    widgets::section(ui, "Areas");
    ui.horizontal_wrapped(|ui| {
        for area in Area::ALL {
            *dirty |= ui
                .checkbox(settings.areas.get_mut(area), area.label())
                .changed();
        }
    });
    widgets::caption(
        ui,
        "Hides the matching screens from the sidebar. Their data and shortcuts stay.",
    );
}

/// The sizes offered; they sit inside [`SCALE_RANGE`].
const SCALES: [f32; 5] = [0.9, 1.0, 1.1, 1.25, 1.5];

fn scale_label(scale: f32) -> &'static str {
    match scale {
        s if s < 0.95 => "90%",
        s if s < 1.05 => "100%",
        s if s < 1.15 => "110%",
        s if s < 1.3 => "125%",
        _ => "150%",
    }
}

/// A row of colour dots; the chosen one wears a ring.
fn accent_picker(ui: &mut egui::Ui, current: &mut Accent) -> bool {
    let p = crate::theme::palette(ui);
    let dark = ui.visuals().dark_mode;
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        for accent in Accent::ALL {
            let (rect, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
            let response = ui
                .interact(
                    rect,
                    ui.scope_id().with(("accent", accent.label())),
                    Sense::click(),
                )
                .on_hover_text(accent.label())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::Role::Button,
                    true,
                    *current == accent,
                    accent.label(),
                )
            });
            let chosen = crate::motion::strength(ui.ctx(), response.id, *current == accent);
            let painter = ui.painter();
            painter.circle_filled(
                rect.center(),
                8.0 + 1.5 * response.hovered() as u8 as f32,
                crate::theme::accent_color(accent, dark),
            );
            if chosen > 0.0 {
                painter.circle_stroke(
                    rect.center(),
                    11.5,
                    Stroke::new(1.5, p.text.gamma_multiply(chosen)),
                );
            }
            if response.clicked() && *current != accent {
                *current = accent;
                changed = true;
            }
        }
    });
    changed
}

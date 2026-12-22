//! Preferences, data location and lab-level actions.

use std::path::Path;

use egui::RichText;

use crate::lab::{Lab, ThemeChoice};
use crate::storage;
use crate::theme::{SP_SM, T_LABEL};
use crate::ui_state::{AppDialog, UiState};
use crate::widgets;

pub fn show(ui: &mut egui::Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool, path: &Path) {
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

        widgets::section(ui, "Appearance");
        *dirty |= widgets::tabs(
            ui,
            &mut lab.settings.theme,
            &ThemeChoice::ALL.map(|c| (c, c.label())),
        );
        widgets::caption(
            ui,
            &format!(
                "Follow system switches with the desktop. The interface zooms with {} + and −.",
                crate::app::MOD
            ),
        );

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
                st.force_save = true;
            }
            if ui.button("Export backup").clicked() {
                st.export_backup = true;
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
            if ui.button("About LabTools").clicked() {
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

    if st.dialog == Some(AppDialog::ClearData)
        && let Some(confirmed) = widgets::confirm(
            ui.ctx(),
            "reset-lab",
            "Clear all lab data?",
            "Every notebook entry, protocol, culture, reagent, stock and timer will be removed from this lab file. A backup is written first.",
            "Clear all data",
        )
    {
        if confirmed {
            st.clear_data = true;
        }
        st.dialog = None;
    }
}

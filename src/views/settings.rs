//! Preferences, data location and lab-level actions.

use std::path::Path;

use egui::RichText;

use crate::app::UiState;
use crate::model::{Lab, ThemeChoice};
use crate::storage;
use crate::theme::{self, SP_SM, T_LABEL};

pub fn show(ui: &mut egui::Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool, path: &Path) {
    theme::page(ui, 560.0, |ui| {
        ui.set_max_width(ui.available_width().min(560.0));
        theme::page_header(
            ui,
            "Settings",
            "Lab identity, appearance and where the data lives.",
            |_ui| {},
        );

        theme::section(ui, "Lab");
        *dirty |= theme::text(ui, "Name, shown in the title bar", &mut lab.name);

        theme::section(ui, "Appearance");
        *dirty |= theme::tabs(
            ui,
            &mut lab.settings.theme,
            &ThemeChoice::ALL.map(|c| (c, c.label())),
        );
        theme::caption(
            ui,
            &format!(
                "Follow system switches with the desktop. The interface zooms with {} + and −.",
                crate::app::MOD
            ),
        );

        theme::section(ui, "Data");
        ui.label(
            RichText::new(storage::short_path(path))
                .size(T_LABEL)
                .monospace(),
        )
        .on_hover_text(path.display().to_string());
        theme::caption(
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
                st.load_example_confirm = true;
            }
        });

        theme::section(ui, "Backups");
        let backups = storage::backups(path);
        if backups.is_empty() {
            theme::caption(ui, "No backups yet.");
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
                    st.restore_confirm = Some(backup.clone());
                }
                ui.end_row();
            }
        });

        theme::section(ui, "Help");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Keyboard shortcuts").clicked() {
                st.show_shortcuts = true;
            }
            if ui.button("About LabTools").clicked() {
                st.show_about = true;
            }
            theme::caption(ui, crate::app::VERSION);
        });

        theme::section(ui, "Clear the lab");
        theme::caption(
            ui,
            "Removes every entry, protocol, culture and reagent. A backup is written first.",
        );
        if theme::danger_button(ui, "Clear all data").clicked() {
            st.reset_confirm = true;
        }
    });

    if st.reset_confirm {
        let mut open = true;
        if theme::confirm(
            ui.ctx(),
            "reset-lab",
            &mut open,
            "Clear all lab data?",
            "Every notebook entry, protocol, culture, reagent, stock and timer will be removed from this lab file. A backup is written first.",
            "Clear all data",
        ) {
            st.clear_data = true;
            st.reset_confirm = false;
        } else if !open {
            st.reset_confirm = false;
        }
    }
}

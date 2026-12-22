//! Preferences, data location and lab-level actions.

use std::path::Path;

use egui::{Margin, RichText};

use crate::app::UiState;
use crate::model::{Lab, ThemeChoice};
use crate::storage;
use crate::theme;

pub fn show(ui: &mut egui::Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool, path: &Path) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::NONE
                .inner_margin(Margin::symmetric(26, 20))
                .show(ui, |ui| {
                    theme::cap_content(ui, 760.0);
                    let p = theme::palette(ui);

                    theme::page_header(ui, "Settings", "Lab identity, appearance and where the data lives.", |_ui| {});

                    theme::card(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Lab").size(13.0).color(p.text));
                        ui.add_space(6.0);
                        if theme::text(ui, "Name", &mut lab.name) {
                            *dirty = true;
                        }
                        theme::caption(
                            ui,
                            "Used in the title bar. Rename it to match the room or group.",
                        );
                    });

                    ui.add_space(12.0);

                    theme::card(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Appearance").size(13.0).color(p.text));
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            for choice in ThemeChoice::ALL {
                                let selected = lab.settings.theme == choice;
                                if ui.selectable_label(selected, choice.label()).clicked() {
                                    lab.settings.theme = choice;
                                    *dirty = true;
                                }
                            }
                        });
                        ui.add_space(4.0);
                        theme::caption(
                            ui,
                            "Follow system switches with the desktop. The interface zooms with Ctrl + and −.",
                        );
                    });

                    ui.add_space(12.0);

                    theme::card(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Data").size(13.0).color(p.text));
                        ui.add_space(6.0);
                        let shown = storage::short_path(path);
                        ui.label(
                            RichText::new(shown)
                                .size(11.5)
                                .monospace()
                                .color(p.text),
                        )
                        .on_hover_text(path.display().to_string());
                        ui.add_space(3.0);
                        theme::caption(
                            ui,
                            "One JSON file, written atomically. Nothing leaves this computer.",
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if theme::primary_button(ui, "Save now").clicked() {
                                st.force_save = true;
                            }
                            if ui.button("Export backup").clicked() {
                                st.export_backup = true;
                            }
                            if ui.button("Copy path").clicked() {
                                ui.ctx().copy_text(path.display().to_string());
                            }
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui.button("Load example lab").clicked() {
                                st.load_example_confirm = true;
                            }
                        });
                    });

                    ui.add_space(12.0);

                    theme::card(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Backups").size(13.0).color(p.text));
                        ui.add_space(6.0);
                        let backups = storage::backups(path);
                        if backups.is_empty() {
                            theme::caption(ui, "No backups yet.");
                        }
                        for backup in backups {
                            ui.horizontal(|ui| {
                                let name = backup.file_name().unwrap_or_default();
                                ui.label(
                                    RichText::new(name.to_string_lossy())
                                        .size(11.5)
                                        .monospace()
                                        .color(p.text),
                                );
                                if ui.small_button("Restore").clicked() {
                                    st.restore_confirm = Some(backup.clone());
                                }
                            });
                        }
                    });

                    ui.add_space(12.0);

                    theme::card(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Help").size(13.0).color(p.text));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui.button("Keyboard shortcuts").clicked() {
                                st.show_shortcuts = true;
                            }
                            if ui.button("About LabTools").clicked() {
                                st.show_about = true;
                            }
                            theme::caption(ui, crate::app::VERSION);
                        });
                    });

                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        theme::caption(
                            ui,
                            "Clearing the lab removes every entry, protocol, culture and reagent. Export a backup first.",
                        );
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if theme::danger_button(ui, "Clear all data").clicked() {
                                    st.reset_confirm = true;
                                }
                            },
                        );
                    });
                });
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

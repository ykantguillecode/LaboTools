//! Reagent inventory: lots, locations, expiry and low-stock thresholds.

use egui::RichText;

use crate::actions;
use crate::app::{InventoryFilter, UiState};
use crate::model::{Lab, Reagent, today};
use crate::theme::{self, Tone};

pub fn show(ui: &mut egui::Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    if st
        .selected_reagent
        .is_some_and(|id| lab.reagents.iter().all(|r| r.id != id))
    {
        st.selected_reagent = None;
    }
    if st.selected_reagent.is_none() {
        st.selected_reagent = lab.reagents.first().map(|r| r.id);
    }

    let mut wanted = st.selected_reagent;
    let mut search = st.search.clone();
    let mut filter = st.inventory_filter;
    let mut new_clicked = false;
    let mut row_delete = None;

    egui::Panel::left("inventory-list")
        .resizable(true)
        .default_size(306.0)
        .size_range(250.0..=420.0)
        .frame(theme::list_frame(ui))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Inventory").size(19.0).color(theme::palette(ui).text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::primary_button(ui, "New").clicked() {
                        new_clicked = true;
                    }
                });
            });
            ui.add_space(6.0);
            theme::search(ui, &mut search, "Search reagents, lots, locations");
            ui.add_space(6.0);

            theme::tabs(
                ui,
                &mut filter,
                &[
                    (InventoryFilter::All, "All"),
                    (InventoryFilter::Low, "Low stock"),
                    (InventoryFilter::Expiring, "Expiring"),
                ],
            );
            ui.add_space(6.0);

            let needle = search.trim().to_lowercase();
            let mut reagents: Vec<&Reagent> = lab
                .reagents
                .iter()
                .filter(|r| match filter {
                    InventoryFilter::All => true,
                    InventoryFilter::Low => r.is_low(),
                    InventoryFilter::Expiring => r.expires_within(30),
                })
                .filter(|r| {
                    needle.is_empty()
                        || r.name.to_lowercase().contains(&needle)
                        || r.vendor.to_lowercase().contains(&needle)
                        || r.lot.to_lowercase().contains(&needle)
                        || r.location.to_lowercase().contains(&needle)
                })
                .collect();
            reagents.sort_by_key(|r| r.name.to_lowercase());

            theme::caption(ui, &format!("{} reagents", reagents.len()));
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if reagents.is_empty() {
                        ui.add_space(10.0);
                        if lab.reagents.is_empty() {
                            if theme::empty_state(
                                ui,
                                "No reagents yet",
                                "Keep lot numbers, locations and expiry dates together so nothing runs out mid-experiment.",
                                "Add a reagent",
                            ) {
                                new_clicked = true;
                            }
                        } else {
                            ui.label(
                                RichText::new("Nothing matches this filter.")
                                    .size(12.0)
                                    .color(theme::palette(ui).muted),
                            );
                        }
                        return;
                    }

                    for reagent in reagents {
                        let p = theme::palette(ui);
                        let tone = if reagent.is_expired() || reagent.is_low() {
                            Tone::Bad
                        } else if reagent.expires_within(30) {
                            Tone::Warn
                        } else {
                            Tone::Neutral
                        };
                        let quantity = format!("{} {}", trim_float(reagent.quantity), reagent.unit);
                        let meta = if reagent.lot.trim().is_empty() {
                            reagent.location.clone()
                        } else {
                            format!("Lot {} · {}", reagent.lot, reagent.location)
                        };
                        let response = theme::list_item(
                            ui,
                            ("reagent", reagent.id),
                            reagent.display_name(),
                            &meta,
                            Some((&quantity, theme::tone_fg(&p, tone))),
                            wanted == Some(reagent.id),
                        );
                        if response.clicked() {
                            wanted = Some(reagent.id);
                        }
                        let name = reagent.display_name().to_owned();
                        response.context_menu(|ui| {
                            ui.set_min_width(180.0);
                            if ui.button("Open reagent").clicked() {
                                wanted = Some(reagent.id);
                                ui.close();
                            }
                            if ui.button("Copy name").clicked() {
                                ui.ctx().copy_text(name.clone());
                                ui.close();
                            }
                            ui.separator();
                            if ui.button("Remove reagent").clicked() {
                                row_delete = Some(reagent.id);
                                ui.close();
                            }
                        });
                    }
                });
        });

    st.search = search;
    st.inventory_filter = filter;
    st.selected_reagent = wanted;
    if new_clicked {
        actions::new_reagent(lab, st);
        *dirty = true;
    }
    if let Some(id) = row_delete {
        st.confirm_reagent = Some(id);
    }

    let Some(id) = st.selected_reagent else {
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(28, 24))
            .show(ui, |ui| {
                theme::empty_state(
                    ui,
                    "No reagent selected",
                    "Choose a reagent from the list, or add a new lot.",
                    "Add a reagent",
                );
            });
        return;
    };

    let mut delete_requested = false;
    let mut request_focus = st.focus_title == Some(id);

    egui::Frame::NONE
        .fill(theme::palette(ui).bg)
        .inner_margin(egui::Margin::symmetric(28, 20))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    theme::cap_content(ui, 780.0);
                    let p = theme::palette(ui);
                    let Some(index) = lab.reagents.iter().position(|r| r.id == id) else {
                        return;
                    };
                    let reagent = &mut lab.reagents[index];

                    let title = ui.add(
                        egui::TextEdit::singleline(&mut reagent.name)
                            .font(egui::FontId::proportional(22.0))
                            .frame(egui::Frame::NONE)
                            .desired_width(f32::INFINITY)
                            .hint_text("Reagent name"),
                    );
                    if title.changed() {
                        *dirty = true;
                    }
                    if request_focus {
                        title.request_focus();
                        request_focus = false;
                    }
                    ui.horizontal_wrapped(|ui| {
                        if reagent.is_expired() {
                            theme::badge(ui, "Expired", Tone::Bad);
                        } else if let Some(days) = reagent.days_to_expiry() {
                            theme::badge(
                                ui,
                                &format!("Expires in {} days", days.max(0)),
                                if days <= 30 {
                                    Tone::Warn
                                } else {
                                    Tone::Neutral
                                },
                            );
                        }
                        if reagent.is_low() {
                            theme::badge(ui, "Low stock", Tone::Warn);
                        }
                        theme::badge(
                            ui,
                            &format!("Updated {}", reagent.updated.format("%d %b")),
                            Tone::Neutral,
                        );
                    });

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(10.0);

                    theme::card(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Lot").size(13.0).color(p.text));
                        ui.add_space(6.0);
                        theme::field_row(ui, &[240.0, 180.0, 160.0], 12.0, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(240.0);
                                if theme::text(ui, "Vendor", &mut reagent.vendor) {
                                    *dirty = true;
                                }
                            });
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.set_width(180.0);
                                if theme::text(ui, "Catalogue number", &mut reagent.catalog) {
                                    *dirty = true;
                                }
                            });
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.set_width(160.0);
                                if theme::text(ui, "Lot number", &mut reagent.lot) {
                                    *dirty = true;
                                }
                            });
                        });
                    });

                    ui.add_space(12.0);

                    theme::card(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Stock").size(13.0).color(p.text));
                        ui.add_space(6.0);
                        theme::field_row(ui, &[150.0, 110.0, 150.0], 12.0, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(150.0);
                                ui.label(RichText::new("Quantity").size(11.0).color(p.muted));
                                ui.add_space(1.0);
                                let changed = ui
                                    .add(
                                        egui::DragValue::new(&mut reagent.quantity)
                                            .range(0.0..=1_000_000.0)
                                            .speed(0.5)
                                            .max_decimals(2)
                                            .suffix(format!(" {}", reagent.unit)),
                                    )
                                    .changed();
                                if changed {
                                    reagent.updated = today();
                                    *dirty = true;
                                }
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if ui.small_button("Use 1").clicked() && reagent.quantity > 0.0
                                    {
                                        reagent.quantity = (reagent.quantity - 1.0).max(0.0);
                                        reagent.updated = today();
                                        *dirty = true;
                                    }
                                    if ui.small_button("Mark empty").clicked() {
                                        reagent.quantity = 0.0;
                                        reagent.updated = today();
                                        *dirty = true;
                                    }
                                });
                            });
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.set_width(110.0);
                                if theme::text(ui, "Unit", &mut reagent.unit) {
                                    *dirty = true;
                                }
                            });
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.set_width(150.0);
                                ui.label(RichText::new("Refill at").size(11.0).color(p.muted));
                                ui.add_space(1.0);
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut reagent.min_quantity)
                                            .range(0.0..=100_000.0)
                                            .speed(0.5)
                                            .max_decimals(2)
                                            .suffix(format!(" {}", reagent.unit)),
                                    )
                                    .changed()
                                {
                                    *dirty = true;
                                }
                                theme::caption(ui, "warn at or below");
                            });
                        });
                        if reagent.is_low() {
                            ui.label(
                                RichText::new("At or below the refill threshold.")
                                    .size(11.0)
                                    .color(p.warn),
                            );
                        }
                    });

                    ui.add_space(12.0);

                    theme::card(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Storage").size(13.0).color(p.text));
                        ui.add_space(6.0);
                        theme::field_row(ui, &[260.0, 210.0], 12.0, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(260.0);
                                if theme::text(ui, "Location", &mut reagent.location) {
                                    *dirty = true;
                                }
                            });
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.set_width(210.0);
                                if theme::date_input(
                                    ui,
                                    ("reagent-expiry", reagent.id),
                                    "Expiry date",
                                    &mut reagent.expiry,
                                ) {
                                    *dirty = true;
                                }
                            });
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                ui.add_space(16.0);
                                if ui.button("Copy location").clicked() {
                                    ui.ctx().copy_text(reagent.location.clone());
                                }
                            });
                        });
                    });

                    ui.add_space(12.0);
                    if theme::multiline(ui, "Notes", &mut reagent.notes, 5) {
                        *dirty = true;
                    }

                    ui.add_space(6.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::danger_button(ui, "Delete reagent").clicked() {
                            delete_requested = true;
                        }
                    });
                });
        });

    if st.focus_title == Some(id) {
        st.focus_title = None;
    }
    if delete_requested {
        st.confirm_reagent = Some(id);
    }
    if let Some(reagent_id) = st.confirm_reagent {
        let mut open = true;
        if theme::confirm(
            ui.ctx(),
            "delete-reagent",
            &mut open,
            "Delete this reagent?",
            "Its lot, stock and expiry information will be removed.",
            "Delete reagent",
        ) {
            lab.reagents.retain(|r| r.id != reagent_id);
            st.selected_reagent = None;
            st.confirm_reagent = None;
            *dirty = true;
        } else if !open {
            st.confirm_reagent = None;
        }
    }
}

fn trim_float(value: f32) -> String {
    if (value.fract()).abs() < 0.001 {
        format!("{}", value as i64)
    } else {
        format!("{value:.1}")
    }
}

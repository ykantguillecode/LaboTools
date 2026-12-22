//! Reagent inventory: lots, locations, expiry and low-stock thresholds.

pub mod model;

use crate::actions;
use crate::app::{InventoryFilter, UiState};
use crate::format::{format_quantity, today};
use crate::inventory::model::Reagent;
use crate::lab::Lab;
use crate::theme::{self, SP_SM, Tone};
use crate::widgets;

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

    widgets::list_panel(ui, "inventory-list").show(ui, |ui| {
            new_clicked = widgets::list_header(ui, "Inventory", true);
            widgets::search(ui, &mut search, "Search reagents, lots, locations");
            ui.add_space(SP_SM);

            widgets::tabs(
                ui,
                &mut filter,
                &[
                    (InventoryFilter::All, "All"),
                    (InventoryFilter::Low, "Low stock"),
                    (InventoryFilter::Expiring, "Expiring"),
                ],
            );
            ui.add_space(SP_SM);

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

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if reagents.is_empty() {
                        if lab.reagents.is_empty() {
                            if widgets::empty_state(
                                ui,
                                "No reagents yet",
                                "Keep lot numbers, locations and expiry dates together so nothing runs out mid-experiment.",
                                "Add a reagent",
                            ) {
                                new_clicked = true;
                            }
                        } else {
                            widgets::caption(ui, "Nothing matches this filter.");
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
                        let quantity =
                            format!("{} {}", format_quantity(reagent.quantity), reagent.unit);
                        let meta = if reagent.lot.trim().is_empty() {
                            reagent.location.clone()
                        } else {
                            format!("Lot {} · {}", reagent.lot, reagent.location)
                        };
                        let response = widgets::list_item(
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
        widgets::detail(ui, |ui| {
            if widgets::empty_state(
                ui,
                "No reagent selected",
                "Choose a reagent from the list, or add a new lot.",
                "Add a reagent",
            ) {
                actions::new_reagent(lab, st);
                *dirty = true;
            }
        });
        return;
    };

    let mut delete_requested = false;
    let focus = st.focus_title == Some(id);

    widgets::detail(ui, |ui| {
        let Some(reagent) = lab.reagents.iter_mut().find(|r| r.id == id) else {
            return;
        };

        *dirty |= widgets::record_header(ui, &mut reagent.name, "Reagent name", focus, |ui| {
            delete_requested = widgets::more_menu(ui, "Delete reagent");
        });
        let mut facts = Vec::new();
        if reagent.is_expired() {
            facts.push(("Expired".to_owned(), Tone::Bad));
        } else if let Some(days) = reagent.days_to_expiry() {
            facts.push((
                format!("Expires in {} days", days.max(0)),
                if days <= 30 {
                    Tone::Warn
                } else {
                    Tone::Neutral
                },
            ));
        }
        if reagent.is_low() {
            facts.push(("At or below the refill threshold".to_owned(), Tone::Warn));
        }
        facts.push((
            format!("Updated {}", reagent.updated.format("%d %b")),
            Tone::Neutral,
        ));
        widgets::meta(ui, &facts);

        widgets::section(ui, "Lot");
        *dirty |= widgets::pair(
            ui,
            |ui| widgets::text(ui, "Vendor", &mut reagent.vendor),
            |ui| widgets::text(ui, "Catalogue number", &mut reagent.catalog),
        );
        *dirty |= widgets::pair(
            ui,
            |ui| widgets::text(ui, "Lot number", &mut reagent.lot),
            |_| false,
        );

        widgets::section(ui, "Stock");
        let unit = format!(" {}", reagent.unit);
        *dirty |= widgets::pair(
            ui,
            |ui| {
                let mut edited = false;
                widgets::field(ui, "Quantity", |ui| {
                    ui.horizontal(|ui| {
                        let mut changed = ui
                            .add(
                                egui::DragValue::new(&mut reagent.quantity)
                                    .range(0.0..=1_000_000.0)
                                    .speed(0.5)
                                    .max_decimals(2)
                                    .suffix(unit.clone()),
                            )
                            .changed();
                        if ui.button("Use 1").clicked() && reagent.quantity > 0.0 {
                            reagent.quantity = (reagent.quantity - 1.0).max(0.0);
                            changed = true;
                        }
                        if ui.button("Mark empty").clicked() {
                            reagent.quantity = 0.0;
                            changed = true;
                        }
                        if changed {
                            reagent.updated = today();
                            edited = true;
                        }
                    });
                });
                edited
            },
            |ui| widgets::text(ui, "Unit", &mut reagent.unit),
        );
        widgets::field(ui, "Refill at or below", |ui| {
            *dirty |= ui
                .add(
                    egui::DragValue::new(&mut reagent.min_quantity)
                        .range(0.0..=100_000.0)
                        .speed(0.5)
                        .max_decimals(2)
                        .suffix(format!(" {}", reagent.unit)),
                )
                .changed();
        });

        widgets::section(ui, "Storage");
        *dirty |= widgets::pair(
            ui,
            |ui| widgets::text(ui, "Location", &mut reagent.location),
            |ui| {
                widgets::date_input(
                    ui,
                    ("reagent-expiry", reagent.id),
                    "Expiry date",
                    &mut reagent.expiry,
                )
            },
        );
        if ui.button("Copy location").clicked() {
            ui.ctx().copy_text(reagent.location.clone());
        }

        widgets::section(ui, "Notes");
        *dirty |= widgets::multiline(ui, "Handling and opening date", &mut reagent.notes, 4);
    });

    if st.focus_title == Some(id) {
        st.focus_title = None;
    }
    if delete_requested {
        st.confirm_reagent = Some(id);
    }
    if let Some(reagent_id) = st.confirm_reagent
        && let Some(confirmed) = widgets::confirm(
            ui.ctx(),
            "delete-reagent",
            "Delete this reagent?",
            "Its lot, stock and expiry information will be removed.",
            "Delete reagent",
        )
    {
        if confirmed {
            lab.reagents.retain(|r| r.id != reagent_id);
            st.selected_reagent = None;
            *dirty = true;
        }
        st.confirm_reagent = None;
    }
}

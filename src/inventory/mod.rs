//! Reagent inventory: lots, locations, expiry and low-stock thresholds.

pub mod model;

use crate::actions;
use crate::app::{InventoryFilter, UiState};
use crate::format::{format_quantity, today};
use crate::inventory::model::Reagent;
use crate::lab::Lab;
use crate::theme::{self, SP_SM, Tone};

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

    theme::list_panel(ui, "inventory-list").show(ui, |ui| {
            new_clicked = theme::list_header(ui, "Inventory", true);
            theme::search(ui, &mut search, "Search reagents, lots, locations");
            ui.add_space(SP_SM);

            theme::tabs(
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
                            if theme::empty_state(
                                ui,
                                "No reagents yet",
                                "Keep lot numbers, locations and expiry dates together so nothing runs out mid-experiment.",
                                "Add a reagent",
                            ) {
                                new_clicked = true;
                            }
                        } else {
                            theme::caption(ui, "Nothing matches this filter.");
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
        theme::detail(ui, |ui| {
            if theme::empty_state(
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

    theme::detail(ui, |ui| {
        let Some(reagent) = lab.reagents.iter_mut().find(|r| r.id == id) else {
            return;
        };

        *dirty |= theme::record_header(ui, &mut reagent.name, "Reagent name", focus, |ui| {
            delete_requested = theme::more_menu(ui, "Delete reagent");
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
        theme::meta(ui, &facts);

        theme::section(ui, "Lot");
        theme::pair(ui, |cols| {
            let last = cols.len() - 1;
            *dirty |= theme::text(&mut cols[0], "Vendor", &mut reagent.vendor);
            *dirty |= theme::text(&mut cols[last], "Catalogue number", &mut reagent.catalog);
        });
        theme::pair(ui, |cols| {
            *dirty |= theme::text(&mut cols[0], "Lot number", &mut reagent.lot);
        });

        theme::section(ui, "Stock");
        theme::pair(ui, |cols| {
            let last = cols.len() - 1;
            let unit = format!(" {}", reagent.unit);
            theme::field(&mut cols[0], "Quantity", |ui| {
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
                        *dirty = true;
                    }
                });
            });
            *dirty |= theme::text(&mut cols[last], "Unit", &mut reagent.unit);
        });
        theme::field(ui, "Refill at or below", |ui| {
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

        theme::section(ui, "Storage");
        theme::pair(ui, |cols| {
            let last = cols.len() - 1;
            *dirty |= theme::text(&mut cols[0], "Location", &mut reagent.location);
            *dirty |= theme::date_input(
                &mut cols[last],
                ("reagent-expiry", reagent.id),
                "Expiry date",
                &mut reagent.expiry,
            );
        });
        if ui.button("Copy location").clicked() {
            ui.ctx().copy_text(reagent.location.clone());
        }

        theme::section(ui, "Notes");
        *dirty |= theme::multiline(ui, "Handling and opening date", &mut reagent.notes, 4);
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

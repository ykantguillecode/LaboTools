//! Reagent inventory: lots, locations, expiry and low-stock thresholds.

pub use severo_core::inventory::model;

use crate::format::{format_quantity, short_date, today};
use crate::inventory::model::{Antibody, AntibodyRole, Reagent};
use crate::lab::{Id, Lab};
use crate::theme::{self, SP_SM, Tone};
use crate::ui_state::{UiState, View};
use crate::widgets;
use crate::widgets::{Needle, RowAction};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InventoryFilter {
    #[default]
    All,
    Low,
    Expiring,
    Antibodies,
}

/// Never saved.
#[derive(Default)]
pub struct State {
    selected: Option<Id>,
    filter: InventoryFilter,
    confirm_delete: Option<Id>,
}

impl State {
    pub fn modal_open(&self) -> bool {
        self.confirm_delete.is_some()
    }

    pub fn clear_selection(&mut self) {
        self.selected = None;
        self.confirm_delete = None;
    }
}

pub fn open(st: &mut UiState, id: Id) {
    st.view = View::Inventory;
    st.inventory.selected = Some(id);
}

pub fn create(lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let id = lab.new_id();
    lab.reagents.push(Reagent {
        id,
        ..Reagent::default()
    });
    open(st, id);
    st.created(id);
    *dirty = true;
}

/// Western blot details, folded away until the reagent is an antibody.
fn antibody_fields(ui: &mut egui::Ui, reagent: &mut Reagent) -> bool {
    let mut changed = false;
    let id = reagent.id;
    ui.add_space(SP_SM);
    egui::CollapsingHeader::new("Antibody")
        .id_salt(("reagent-antibody", id))
        .show(ui, |ui| {
            let mut is_antibody = reagent.antibody.is_some();
            if ui
                .checkbox(&mut is_antibody, "This reagent is an antibody")
                .changed()
            {
                reagent.antibody = is_antibody.then(Antibody::default);
                changed = true;
            }
            let Some(a) = reagent.antibody.as_mut() else {
                return;
            };
            changed |= widgets::combo(
                ui,
                "Role",
                ("antibody-role", id),
                &mut a.role,
                &[
                    (AntibodyRole::Primary, "Primary"),
                    (AntibodyRole::Secondary, "Secondary"),
                ],
            );
            let target = if a.role == AntibodyRole::Primary {
                "Target protein"
            } else {
                "Recognises (species)"
            };
            changed |= labelled_text(ui, target, &mut a.target);
            changed |= widgets::pair(
                ui,
                |ui| labelled_text(ui, "Host species", &mut a.host),
                |ui| labelled_text(ui, "Conjugate", &mut a.conjugate),
            );
            widgets::caption(ui, "Recommended dilution (1 : N)");
            changed |= ui
                .add(
                    egui::DragValue::new(&mut a.dilution)
                        .range(0.0..=1_000_000.0)
                        .speed(10.0)
                        .max_decimals(0)
                        .prefix("1 : "),
                )
                .changed();
        });
    changed
}

/// A text field whose caption names it for assistive tools.
fn labelled_text(ui: &mut egui::Ui, label: &str, value: &mut String) -> bool {
    let caption = widgets::small(ui, label, theme::palette(ui).muted);
    let changed = ui
        .add(
            egui::TextEdit::singleline(value)
                .desired_width(f32::INFINITY)
                .hint_text("—"),
        )
        .labelled_by(caption.id)
        .changed();
    ui.add_space(SP_SM);
    changed
}

pub fn show(ui: &mut egui::Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    widgets::ensure_selected(
        &mut st.inventory.selected,
        |id| lab.reagents.iter().any(|r| r.id == id),
        || lab.reagents.first().map(|r| r.id),
    );

    let mut new_clicked = false;

    widgets::list_panel(ui, "inventory-list").show(ui, |ui| {
            new_clicked = widgets::list_header(ui, "Inventory", true);
            widgets::search(ui, &mut st.search, "Search reagents, lots, locations");
            ui.add_space(SP_SM);

            widgets::tabs(
                ui,
                &mut st.inventory.filter,
                &[
                    (InventoryFilter::All, "All"),
                    (InventoryFilter::Low, "Low stock"),
                    (InventoryFilter::Expiring, "Expiring"),
                    (InventoryFilter::Antibodies, "Antibodies"),
                ],
            );
            ui.add_space(SP_SM);

            let needle = Needle::new(&st.search);
            let mut reagents: Vec<&Reagent> = lab
                .reagents
                .iter()
                .filter(|r| match st.inventory.filter {
                    InventoryFilter::All => true,
                    InventoryFilter::Low => r.is_low(),
                    InventoryFilter::Expiring => r.expires_soon(),
                    InventoryFilter::Antibodies => r.antibody.is_some(),
                })
                .filter(|r| {
                    let target = r.antibody.as_ref().map_or("", |a| a.target.as_str());
                    needle.matches(&[&r.name, &r.vendor, &r.lot, &r.location, target])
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
                        } else if reagent.expires_soon() {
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
                            st.inventory.selected == Some(reagent.id),
                        );
                        let mut action = None;
                        if response.clicked() {
                            action = Some(RowAction::Open);
                        }
                        response.context_menu(|ui| {
                            ui.set_min_width(180.0);
                            action = widgets::record_menu(
                                ui,
                                "Open reagent",
                                "Copy name",
                                reagent.display_name(),
                                "Remove reagent",
                            )
                            .or(action);
                        });
                        match action {
                            Some(RowAction::Open) => st.inventory.selected = Some(reagent.id),
                            Some(RowAction::Delete) => {
                                st.inventory.confirm_delete = Some(reagent.id)
                            }
                            None => {}
                        }
                    }
                });
        });

    if new_clicked {
        create(lab, st, dirty);
    }

    let Some(id) = st.inventory.selected else {
        widgets::detail(ui, |ui| {
            if widgets::empty_state(
                ui,
                "No reagent selected",
                "Choose a reagent from the list, or add a new lot.",
                "Add a reagent",
            ) {
                create(lab, st, dirty);
            }
        });
        return;
    };

    let focus = st.take_focus(id);

    widgets::detail(ui, |ui| {
        let Some(reagent) = lab.reagents.iter_mut().find(|r| r.id == id) else {
            return;
        };

        *dirty |= widgets::record_header(ui, &mut reagent.name, "Reagent name", focus, |ui| {
            if widgets::more_menu(ui, "Delete reagent") {
                st.inventory.confirm_delete = Some(id);
            }
        });
        let mut facts = Vec::new();
        if reagent.is_expired() {
            facts.push(("Expired".to_owned(), Tone::Bad));
        } else if let Some(days) = reagent.days_to_expiry() {
            facts.push((
                format!("Expires in {} days", days.max(0)),
                if reagent.expires_soon() {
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
            format!("Updated {}", short_date(reagent.updated)),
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

        *dirty |= antibody_fields(ui, reagent);

        widgets::section(ui, "Notes");
        *dirty |= widgets::multiline(ui, "Handling and opening date", &mut reagent.notes, 4);
    });

    if let Some(reagent_id) = st.inventory.confirm_delete
        && let Some(confirmed) = widgets::confirm(
            ui.ctx(),
            "delete-reagent",
            "Delete this reagent?",
            "Its lot, stock and expiry information will be removed.",
            "Delete reagent",
        )
    {
        if confirmed {
            lab.delete_reagent(reagent_id);
            st.inventory.selected = None;
            *dirty = true;
        }
        st.inventory.confirm_delete = None;
    }
}

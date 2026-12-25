//! Plasmids, strains, viruses and frozen cell lines.

pub use severo_core::stocks::model;

use crate::lab::{Id, Lab};
use crate::stocks::model::{Stock, StockKind};
use crate::theme::{self, SP_SM};
use crate::ui_state::{UiState, View};
use crate::widgets;
use crate::widgets::{Needle, RowAction};

/// Never saved.
#[derive(Default)]
pub struct State {
    selected: Option<Id>,
    kind: Option<StockKind>,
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
    st.view = View::Stocks;
    st.stocks.selected = Some(id);
}

pub fn create(lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let id = lab.new_id();
    lab.stocks.push(Stock {
        id,
        ..Stock::default()
    });
    open(st, id);
    st.created(id);
    *dirty = true;
}

pub fn show(ui: &mut egui::Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    widgets::ensure_selected(
        &mut st.stocks.selected,
        |id| lab.stocks.iter().any(|s| s.id == id),
        || lab.stocks.first().map(|s| s.id),
    );

    let mut new_clicked = false;

    widgets::list_panel(ui, "stock-list").show(ui, |ui| {
            new_clicked = widgets::list_header(ui, "Strains & stocks", true);
            widgets::search(ui, &mut st.search, "Search plasmids, strains, boxes");
            ui.add_space(SP_SM);

            widgets::filter_combo(
                ui,
                "stock-kind-filter",
                "All types",
                &mut st.stocks.kind,
                &StockKind::ALL.map(|k| (k, k.label())),
            );
            ui.add_space(SP_SM);

            let needle = Needle::new(&st.search);
            let mut stocks: Vec<&Stock> = lab
                .stocks
                .iter()
                .filter(|s| st.stocks.kind.is_none_or(|kind| s.kind == kind))
                .filter(|s| {
                    needle.matches(&[&s.name, &s.genotype, &s.resistance, &s.host, &s.location()])
                })
                .collect();
            stocks.sort_by_key(|s| s.name.to_lowercase());

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if stocks.is_empty() {
                        if lab.stocks.is_empty() {
                            if widgets::empty_state(
                                ui,
                                "No stocks yet",
                                "Record where each plasmid, strain or vial lives so the next person can find it.",
                                "Add a stock",
                            ) {
                                new_clicked = true;
                            }
                        } else {
                            widgets::caption(ui, "Nothing matches this filter.");
                        }
                        return;
                    }

                    for stock in stocks {
                        let p = theme::palette(ui);
                        let meta = if stock.location().is_empty() {
                            stock.genotype.clone()
                        } else {
                            stock.location()
                        };
                        let response = widgets::list_item(
                            ui,
                            ("stock", stock.id),
                            stock.display_name(),
                            &meta,
                            Some((stock.kind.label(), p.muted)),
                            st.stocks.selected == Some(stock.id),
                        );
                        let mut action = None;
                        if response.clicked() {
                            action = Some(RowAction::Open);
                        }
                        response.context_menu(|ui| {
                            ui.set_min_width(180.0);
                            action = widgets::record_menu(
                                ui,
                                "Open stock",
                                "Copy name",
                                stock.display_name(),
                                "Remove stock",
                            )
                            .or(action);
                        });
                        match action {
                            Some(RowAction::Open) => st.stocks.selected = Some(stock.id),
                            Some(RowAction::Delete) => st.stocks.confirm_delete = Some(stock.id),
                            None => {}
                        }
                    }
                });
        });

    if new_clicked {
        create(lab, st, dirty);
    }

    let Some(id) = st.stocks.selected else {
        widgets::detail(ui, |ui| {
            if widgets::empty_state(
                ui,
                "No stock selected",
                "Choose a stock from the list, or record a new one.",
                "Add a stock",
            ) {
                create(lab, st, dirty);
            }
        });
        return;
    };

    let focus = st.take_focus(id);

    widgets::detail(ui, |ui| {
        let Some(stock) = lab.stocks.iter_mut().find(|s| s.id == id) else {
            return;
        };

        *dirty |= widgets::record_header(
            ui,
            &mut stock.name,
            "Plasmid, strain or vial",
            focus,
            |ui| {
                if widgets::more_menu(ui, "Delete stock") {
                    st.stocks.confirm_delete = Some(id);
                }
            },
        );

        widgets::section(ui, "Identity");
        *dirty |= widgets::pair(
            ui,
            |ui| {
                widgets::combo(
                    ui,
                    "Type",
                    ("stock-kind", stock.id),
                    &mut stock.kind,
                    &StockKind::ALL.map(|k| (k, k.label())),
                )
            },
            |ui| widgets::text(ui, "Resistance", &mut stock.resistance),
        );
        *dirty |= widgets::pair(
            ui,
            |ui| widgets::text(ui, "Host", &mut stock.host),
            |_| false,
        );
        *dirty |= widgets::multiline(ui, "Genotype or insert", &mut stock.genotype, 2);

        widgets::section(ui, "Freezer location");
        *dirty |= widgets::pair(
            ui,
            |ui| widgets::text(ui, "Freezer", &mut stock.freezer),
            |ui| widgets::text(ui, "Box", &mut stock.box_name),
        );
        *dirty |= widgets::pair(
            ui,
            |ui| widgets::text(ui, "Position", &mut stock.position),
            |ui| {
                widgets::date_required(
                    ui,
                    ("stock-stored", stock.id),
                    "Stored on",
                    &mut stock.stored,
                )
            },
        );
        if ui.button("Copy location").clicked() {
            ui.ctx().copy_text(stock.location());
        }

        widgets::section(ui, "Notes");
        *dirty |= widgets::multiline(ui, "Provenance, sequencing, cautions", &mut stock.notes, 4);
    });

    if let Some(stock_id) = st.stocks.confirm_delete
        && let Some(confirmed) = widgets::confirm(
            ui.ctx(),
            "delete-stock",
            "Delete this stock?",
            "The freezer location and identity record will be removed.",
            "Delete stock",
        )
    {
        if confirmed {
            lab.stocks.retain(|s| s.id != stock_id);
            st.stocks.selected = None;
            *dirty = true;
        }
        st.stocks.confirm_delete = None;
    }
}

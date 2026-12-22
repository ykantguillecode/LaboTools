//! Plasmids, strains, viruses and frozen cell lines.

pub mod model;

use crate::actions;
use crate::app::UiState;
use crate::lab::Lab;
use crate::stocks::model::{Stock, StockKind};
use crate::theme::{self, SP_SM};

pub fn show(ui: &mut egui::Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    if st
        .selected_stock
        .is_some_and(|id| lab.stocks.iter().all(|s| s.id != id))
    {
        st.selected_stock = None;
    }
    if st.selected_stock.is_none() {
        st.selected_stock = lab.stocks.first().map(|s| s.id);
    }

    let mut wanted = st.selected_stock;
    let mut search = st.search.clone();
    let mut kind_filter = st.stock_kind;
    let mut new_clicked = false;
    let mut row_delete = None;

    theme::list_panel(ui, "stock-list").show(ui, |ui| {
            new_clicked = theme::list_header(ui, "Strains & stocks", true);
            theme::search(ui, &mut search, "Search plasmids, strains, boxes");
            ui.add_space(SP_SM);

            let current = kind_filter.map(StockKind::label).unwrap_or("All types");
            egui::ComboBox::from_id_salt("stock-kind-filter")
                .selected_text(current)
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    if ui.selectable_label(kind_filter.is_none(), "All types").clicked() {
                        kind_filter = None;
                    }
                    for kind in StockKind::ALL {
                        if ui
                            .selectable_label(kind_filter == Some(kind), kind.label())
                            .clicked()
                        {
                            kind_filter = Some(kind);
                        }
                    }
                });
            ui.add_space(SP_SM);

            let needle = search.trim().to_lowercase();
            let mut stocks: Vec<&Stock> = lab
                .stocks
                .iter()
                .filter(|s| kind_filter.is_none_or(|kind| s.kind == kind))
                .filter(|s| {
                    needle.is_empty()
                        || s.name.to_lowercase().contains(&needle)
                        || s.genotype.to_lowercase().contains(&needle)
                        || s.resistance.to_lowercase().contains(&needle)
                        || s.host.to_lowercase().contains(&needle)
                        || s.location().to_lowercase().contains(&needle)
                })
                .collect();
            stocks.sort_by_key(|s| s.name.to_lowercase());

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if stocks.is_empty() {
                        if lab.stocks.is_empty() {
                            if theme::empty_state(
                                ui,
                                "No stocks yet",
                                "Record where each plasmid, strain or vial lives so the next person can find it.",
                                "Add a stock",
                            ) {
                                new_clicked = true;
                            }
                        } else {
                            theme::caption(ui, "Nothing matches this filter.");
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
                        let response = theme::list_item(
                            ui,
                            ("stock", stock.id),
                            stock.display_name(),
                            &meta,
                            Some((stock.kind.label(), p.muted)),
                            wanted == Some(stock.id),
                        );
                        if response.clicked() {
                            wanted = Some(stock.id);
                        }
                        let name = stock.display_name().to_owned();
                        response.context_menu(|ui| {
                            ui.set_min_width(180.0);
                            if ui.button("Open stock").clicked() {
                                wanted = Some(stock.id);
                                ui.close();
                            }
                            if ui.button("Copy name").clicked() {
                                ui.ctx().copy_text(name.clone());
                                ui.close();
                            }
                            ui.separator();
                            if ui.button("Remove stock").clicked() {
                                row_delete = Some(stock.id);
                                ui.close();
                            }
                        });
                    }
                });
        });

    st.search = search;
    st.stock_kind = kind_filter;
    st.selected_stock = wanted;
    if new_clicked {
        actions::new_stock(lab, st);
        *dirty = true;
    }
    if let Some(id) = row_delete {
        st.confirm_stock = Some(id);
    }

    let Some(id) = st.selected_stock else {
        theme::detail(ui, |ui| {
            if theme::empty_state(
                ui,
                "No stock selected",
                "Choose a stock from the list, or record a new one.",
                "Add a stock",
            ) {
                actions::new_stock(lab, st);
                *dirty = true;
            }
        });
        return;
    };

    let mut delete_requested = false;
    let focus = st.focus_title == Some(id);

    theme::detail(ui, |ui| {
        let Some(stock) = lab.stocks.iter_mut().find(|s| s.id == id) else {
            return;
        };

        *dirty |= theme::record_header(
            ui,
            &mut stock.name,
            "Plasmid, strain or vial",
            focus,
            |ui| delete_requested = theme::more_menu(ui, "Delete stock"),
        );

        theme::section(ui, "Identity");
        theme::pair(ui, |cols| {
            let last = cols.len() - 1;
            *dirty |= theme::combo(
                &mut cols[0],
                "Type",
                ("stock-kind", stock.id),
                &mut stock.kind,
                &StockKind::ALL.map(|k| (k, k.label())),
            );
            *dirty |= theme::text(&mut cols[last], "Resistance", &mut stock.resistance);
        });
        theme::pair(ui, |cols| {
            *dirty |= theme::text(&mut cols[0], "Host", &mut stock.host);
        });
        *dirty |= theme::multiline(ui, "Genotype or insert", &mut stock.genotype, 2);

        theme::section(ui, "Freezer location");
        theme::pair(ui, |cols| {
            let last = cols.len() - 1;
            *dirty |= theme::text(&mut cols[0], "Freezer", &mut stock.freezer);
            *dirty |= theme::text(&mut cols[last], "Box", &mut stock.box_name);
        });
        theme::pair(ui, |cols| {
            let last = cols.len() - 1;
            *dirty |= theme::text(&mut cols[0], "Position", &mut stock.position);
            *dirty |= theme::date_required(
                &mut cols[last],
                ("stock-stored", stock.id),
                "Stored on",
                &mut stock.stored,
            );
        });
        if ui.button("Copy location").clicked() {
            ui.ctx().copy_text(stock.location());
        }

        theme::section(ui, "Notes");
        *dirty |= theme::multiline(ui, "Provenance, sequencing, cautions", &mut stock.notes, 4);
    });

    if st.focus_title == Some(id) {
        st.focus_title = None;
    }
    if delete_requested {
        st.confirm_stock = Some(id);
    }
    if let Some(stock_id) = st.confirm_stock {
        let mut open = true;
        if theme::confirm(
            ui.ctx(),
            "delete-stock",
            &mut open,
            "Delete this stock?",
            "The freezer location and identity record will be removed.",
            "Delete stock",
        ) {
            lab.stocks.retain(|s| s.id != stock_id);
            st.selected_stock = None;
            st.confirm_stock = None;
            *dirty = true;
        } else if !open {
            st.confirm_stock = None;
        }
    }
}

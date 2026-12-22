//! Plasmids, strains, viruses and frozen cell lines.

use egui::RichText;

use crate::actions;
use crate::app::UiState;
use crate::model::{Lab, Stock, StockKind};
use crate::theme::{self, Tone};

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

    egui::Panel::left("stock-list")
        .resizable(true)
        .default_size(306.0)
        .size_range(250.0..=420.0)
        .frame(theme::list_frame(ui))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Strains & stocks")
                        .size(19.0)
                        .color(theme::palette(ui).text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::primary_button(ui, "New").clicked() {
                        new_clicked = true;
                    }
                });
            });
            ui.add_space(6.0);
            theme::search(ui, &mut search, "Search plasmids, strains, boxes");
            ui.add_space(6.0);

            let current = kind_filter.map(StockKind::label).unwrap_or("All types");
            egui::ComboBox::from_id_salt("stock-kind-filter")
                .selected_text(RichText::new(current).size(11.5))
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
            ui.add_space(8.0);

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

            theme::caption(ui, &format!("{} stocks", stocks.len()));
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if stocks.is_empty() {
                        ui.add_space(10.0);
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
                            ui.label(
                                RichText::new("Nothing matches this filter.")
                                    .size(12.0)
                                    .color(theme::palette(ui).muted),
                            );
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
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(28, 24))
            .show(ui, |ui| {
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
                    let Some(index) = lab.stocks.iter().position(|s| s.id == id) else {
                        return;
                    };
                    let stock = &mut lab.stocks[index];

                    let title = ui.add(
                        egui::TextEdit::singleline(&mut stock.name)
                            .font(egui::FontId::proportional(22.0))
                            .frame(egui::Frame::NONE)
                            .desired_width(f32::INFINITY)
                            .hint_text("Plasmid, strain or vial"),
                    );
                    if title.changed() {
                        *dirty = true;
                    }
                    if request_focus {
                        title.request_focus();
                        request_focus = false;
                    }
                    ui.horizontal_wrapped(|ui| {
                        theme::badge(ui, stock.kind.label(), Tone::Neutral);
                        if let Some(kind) = stock.location().split(" · ").next()
                            && !kind.is_empty()
                        {
                            theme::badge(ui, kind, Tone::Neutral);
                        }
                    });

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(10.0);

                    theme::card(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Identity").size(13.0).color(p.text));
                        ui.add_space(6.0);
                        theme::field_row(ui, &[200.0, 240.0, 180.0], 12.0, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(200.0);
                                if theme::combo(
                                    ui,
                                    "Type",
                                    ("stock-kind", stock.id),
                                    &mut stock.kind,
                                    &StockKind::ALL.map(|k| (k, k.label())),
                                ) {
                                    *dirty = true;
                                }
                            });
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.set_width(240.0);
                                if theme::text(ui, "Resistance", &mut stock.resistance) {
                                    *dirty = true;
                                }
                            });
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.set_width(180.0);
                                if theme::text(ui, "Host", &mut stock.host) {
                                    *dirty = true;
                                }
                            });
                        });
                        if theme::multiline(ui, "Genotype or insert", &mut stock.genotype, 2) {
                            *dirty = true;
                        }
                    });

                    ui.add_space(12.0);

                    theme::card(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Freezer location").size(13.0).color(p.text));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button("Copy").clicked() {
                                        ui.ctx().copy_text(stock.location());
                                    }
                                },
                            );
                        });
                        ui.add_space(6.0);
                        theme::field_row(ui, &[210.0, 200.0, 100.0], 12.0, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(210.0);
                                if theme::text(ui, "Freezer", &mut stock.freezer) {
                                    *dirty = true;
                                }
                            });
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.set_width(200.0);
                                if theme::text(ui, "Box", &mut stock.box_name) {
                                    *dirty = true;
                                }
                            });
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.set_width(100.0);
                                if theme::text(ui, "Position", &mut stock.position) {
                                    *dirty = true;
                                }
                            });
                        });
                        if theme::date_required(
                            ui,
                            ("stock-stored", stock.id),
                            "Stored on",
                            &mut stock.stored,
                        ) {
                            *dirty = true;
                        }
                    });

                    ui.add_space(12.0);
                    if theme::multiline(ui, "Notes", &mut stock.notes, 5) {
                        *dirty = true;
                    }

                    ui.add_space(6.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::danger_button(ui, "Delete stock").clicked() {
                            delete_requested = true;
                        }
                    });
                });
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

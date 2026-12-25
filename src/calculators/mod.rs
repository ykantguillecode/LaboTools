//! Bench calculations. Inputs are kept in memory, results are computed live.

mod centrifuge;
mod dilution;
mod ligation;
mod molarity;
mod nucleic;
mod parts;
mod pcr;
mod primer;
mod seeding;
mod serial;

use egui::Ui;

use crate::theme::{SP_LG, SP_MD, SP_SM};
use crate::widgets;
use centrifuge::Centrifuge;
use dilution::Dilution;
use ligation::Ligation;
use molarity::Molarity;
use nucleic::Nucleic;
use pcr::Pcr;
use primer::Primer;
use seeding::Seeding;
use serial::Serial;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CalcTab {
    #[default]
    Molarity,
    Dilution,
    Serial,
    Nucleic,
    Primer,
    Pcr,
    Ligation,
    Seeding,
    Centrifuge,
}
impl CalcTab {
    /// The list, under its headings.
    const GROUPS: [(&str, &[Self]); 4] = [
        ("Solutions", &[Self::Molarity, Self::Dilution, Self::Serial]),
        (
            "Nucleic acids",
            &[Self::Nucleic, Self::Primer, Self::Pcr, Self::Ligation],
        ),
        ("Cells", &[Self::Seeding]),
        ("Equipment", &[Self::Centrifuge]),
    ];

    /// Every calculator, in list order.
    pub fn all() -> impl Iterator<Item = Self> {
        Self::GROUPS
            .into_iter()
            .flat_map(|(_, tabs)| tabs.iter().copied())
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Molarity => "Molarity",
            Self::Dilution => "Dilution",
            Self::Serial => "Serial dilution",
            Self::Nucleic => "Quantification",
            Self::Primer => "Primer Tm",
            Self::Pcr => "PCR mix",
            Self::Ligation => "Ligation",
            Self::Seeding => "Seeding",
            Self::Centrifuge => "Centrifuge",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CalcState {
    pub tab: CalcTab,
    pub molarity: Molarity,
    pub dilution: Dilution,
    pub nucleic: Nucleic,
    pub primer: Primer,
    pub pcr: Pcr,
    pub ligation: Ligation,
    pub seeding: Seeding,
    pub centrifuge: Centrifuge,
    pub serial: Serial,
}

pub fn show(ui: &mut Ui, st: &mut CalcState) {
    let narrow = ui.available_width() < 640.0;
    if !narrow {
        egui::Panel::left("calculator-list")
            .resizable(false)
            .exact_size(170.0)
            .frame(widgets::list_frame(ui))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| list(ui, &mut st.tab));
            });
    }

    widgets::page(ui, 760.0, |ui| {
        let title = st.tab.label();
        widgets::page_header(ui, title, "Inputs are not written to the lab file.", |_| {});

        if narrow {
            egui::ComboBox::from_id_salt("calculator-pick")
                .selected_text(title)
                .show_ui(ui, |ui| list(ui, &mut st.tab));
            ui.add_space(SP_MD);
        }

        match st.tab {
            CalcTab::Molarity => molarity::show(ui, &mut st.molarity),
            CalcTab::Dilution => dilution::show(ui, &mut st.dilution),
            CalcTab::Serial => serial::show(ui, &mut st.serial),
            CalcTab::Nucleic => nucleic::show(ui, &mut st.nucleic),
            CalcTab::Primer => primer::show(ui, &mut st.primer),
            CalcTab::Pcr => pcr::show(ui, &mut st.pcr),
            CalcTab::Ligation => ligation::show(ui, &mut st.ligation),
            CalcTab::Seeding => seeding::show(ui, &mut st.seeding),
            CalcTab::Centrifuge => centrifuge::show(ui, &mut st.centrifuge),
        }

        ui.add_space(SP_LG);
        widgets::caption(
            ui,
            "Double-check unit conventions and stock concentrations before you weigh or pipette.",
        );
    });
}

/// The calculators under their headings.
fn list(ui: &mut Ui, current: &mut CalcTab) {
    for (heading, tabs) in CalcTab::GROUPS {
        widgets::caption(ui, heading);
        for &tab in tabs {
            ui.selectable_value(current, tab, tab.label());
        }
        ui.add_space(SP_SM);
    }
}

#[cfg(test)]
mod testing {
    use crate::theme;
    use egui::vec2;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// The texts on screen after drawing one calculator.
    pub fn draw<T: 'static>(state: T, show: fn(&mut egui::Ui, &mut T)) -> Harness<'static, T> {
        let mut themed = false;
        let mut h = Harness::builder()
            .with_size(vec2(1000.0, 900.0))
            // The number inputs have no accessible name yet.
            .with_accessibility_check(false)
            .build_ui_state(
                move |ui, state| {
                    // The app fonts hold the arrows the calculators use; they
                    // are only available from the frame after `apply`.
                    if themed {
                        show(ui, state);
                    } else {
                        theme::apply(
                            ui.ctx(),
                            &crate::lab::Settings {
                                theme: crate::lab::ThemeChoice::Light,
                                ..Default::default()
                            },
                        );
                        themed = true;
                    }
                },
                state,
            );
        h.run_steps(4);
        h
    }

    pub fn count<T>(h: &Harness<'_, T>, text: &str) -> usize {
        h.query_all_by_label_contains(text).count()
    }
}

#[cfg(test)]
mod tests {
    use crate::calculators::CalcTab;
    use crate::test_window::{click, exists, headless, keys};
    use egui::Key;

    #[test]
    fn the_calculators_menu_offers_every_calculator() {
        let mut h = headless();
        click(&mut h, "Tools", 0);
        click(&mut h, "Calculators", 0);
        for tab in CalcTab::all() {
            let label = tab.label();
            assert!(exists(&h, label), "the Tools menu is missing {label}");
        }
        click(&mut h, "Serial dilution", 0);
        assert!(exists(&h, "Dilution series"));
    }

    #[test]
    fn every_calculator_opens_from_the_list() {
        // One text per calculator that no other one shows.
        let shown = [
            "Mass to weigh",
            "Stock to add",
            "Dilution series",
            "Sample type",
            "Melting temperature, nearest-neighbour",
            "Reaction",
            "Keep a vector-only tube as the background control.",
            "Cell suspension per well",
            "Rotor radius",
        ];
        let mut h = headless();
        keys(&mut h, Key::Num9);
        for (index, tab) in CalcTab::all().enumerate() {
            click(&mut h, tab.label(), 0);
            for (other, text) in shown.into_iter().enumerate() {
                assert_eq!(exists(&h, text), other == index, "{}: {text}", tab.label());
            }
        }
    }
}

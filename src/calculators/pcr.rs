//! PCR master mix.

use egui::{RichText, Ui, vec2};

use super::parts::{
    TOO_SMALL, fmt, input_group, layout, non_negative, number, positive, short, snap, too_small,
    verdict,
};
use crate::theme::{self, SP_LG, SP_SM, T_LABEL, T_READOUT};
use crate::widgets;

#[derive(Clone, Debug)]
pub struct Pcr {
    pub reactions: u32,
    pub total_volume: f64,
    pub overage_percent: f64,
    pub buffer: f64,
    pub dntp: f64,
    pub forward: f64,
    pub reverse: f64,
    pub template: f64,
    pub polymerase: f64,
}

impl Default for Pcr {
    fn default() -> Self {
        Self {
            reactions: 10,
            total_volume: 20.0,
            overage_percent: 10.0,
            buffer: 2.0,
            dntp: 0.4,
            forward: 0.5,
            reverse: 0.5,
            template: 1.0,
            polymerase: 0.2,
        }
    }
}

impl Pcr {
    fn components(&self) -> [(&'static str, f64); 6] {
        [
            ("Buffer", self.buffer),
            ("dNTP mix", self.dntp),
            ("Forward primer", self.forward),
            ("Reverse primer", self.reverse),
            ("Template", self.template),
            ("Polymerase", self.polymerase),
        ]
    }

    fn volumes(&self) -> [f64; 6] {
        self.components().map(|(_, volume)| volume)
    }

    fn error(&self) -> Option<&'static str> {
        let valid = positive(&[self.total_volume])
            && non_negative(&[self.overage_percent])
            && non_negative(&self.volumes());
        (!valid).then_some(
            "Volumes and overage cannot be negative; the reaction volume must be above zero.",
        )
    }

    /// Reactions to mix for, overage included.
    fn scale(&self) -> f64 {
        self.reactions as f64 * (1.0 + self.overage_percent / 100.0)
    }

    fn water(&self) -> f64 {
        if self.error().is_some() {
            return f64::NAN;
        }
        snap(self.total_volume - self.volumes().iter().sum::<f64>())
    }

    /// µL of master mix in all.
    fn total_mix(&self) -> f64 {
        if self.error().is_some() {
            return f64::NAN;
        }
        self.total_volume * self.scale()
    }

    /// Each component with its µL per reaction and in the master mix.
    fn rows(&self) -> [(&'static str, f64, f64); 7] {
        let valid = self.error().is_none();
        let [a, b, c, d, e, f] = self.components();
        let components = [a, b, c, d, e, f, ("Water", self.water())];
        components.map(|(name, volume)| {
            let volume = if valid { volume } else { f64::NAN };
            (name, volume, volume * self.scale())
        })
    }

    fn warning(&self) -> Option<&'static str> {
        if self.water() < 0.0 {
            Some("Components exceed the reaction volume. Lower a volume or raise the total.")
        } else if self.rows().iter().any(|&(_, _, mix)| too_small(mix)) {
            Some(TOO_SMALL)
        } else {
            None
        }
    }
}

pub fn show(ui: &mut Ui, state: &mut Pcr) {
    layout(
        ui,
        state,
        |ui, state| {
            input_group(ui, "Reaction", |ui| {
                widgets::field(ui, "Reactions", |ui| {
                    short(
                        ui,
                        egui::DragValue::new(&mut state.reactions).range(1..=384),
                    );
                });
                number(ui, "Volume each", &mut state.total_volume, 0.5, " µL");
                number(ui, "Overage", &mut state.overage_percent, 1.0, " %");
                ui.add_space(SP_SM);
                widgets::caption(ui, "Per reaction");
                number(ui, "Buffer", &mut state.buffer, 0.1, " µL");
                number(ui, "dNTP mix", &mut state.dntp, 0.05, " µL");
                number(ui, "Forward primer", &mut state.forward, 0.05, " µL");
                number(ui, "Reverse primer", &mut state.reverse, 0.05, " µL");
                number(ui, "Template", &mut state.template, 0.1, " µL");
                number(ui, "Polymerase", &mut state.polymerase, 0.05, " µL");
                widgets::caption(
                    ui,
                    &format!(
                        "Water fills the remainder: {} µL per reaction.",
                        fmt(state.water(), 2)
                    ),
                );
            });
        },
        |ui, state| {
            let p = theme::palette(ui);
            widgets::card(ui, |ui| {
                ui.set_width(ui.available_width());
                widgets::caption(ui, "Master mix");
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(fmt(state.total_mix(), 1))
                            .size(T_READOUT)
                            .monospace()
                            .color(p.text),
                    );
                    widgets::caption(ui, "µL total");
                });
                ui.add_space(SP_SM);

                egui::Grid::new("pcr-table")
                    .num_columns(3)
                    .spacing(vec2(SP_LG, SP_SM))
                    .show(ui, |ui| {
                        widgets::small(ui, "Component", p.muted);
                        widgets::small(ui, "Per rxn", p.muted);
                        widgets::small(ui, "Master mix", p.muted);
                        ui.end_row();
                        for (name, volume, mix) in state.rows() {
                            widgets::small(ui, name, p.text);
                            ui.label(
                                RichText::new(format!("{} µL", fmt(volume, 2)))
                                    .size(T_LABEL)
                                    .monospace()
                                    .color(p.muted),
                            );
                            ui.label(
                                RichText::new(format!("{} µL", fmt(mix, 1)))
                                    .size(T_LABEL)
                                    .monospace()
                                    .color(p.text),
                            );
                            ui.end_row();
                        }
                    });

                ui.add_space(SP_SM);
                verdict(
                    ui,
                    "Template is included above. Add it separately if you pool the master mix without it.",
                    state.error().or_else(|| state.warning()),
                );
            });
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calculators::testing::{count, draw};

    #[test]
    fn a_full_pcr_reaction_has_zero_water() {
        let state = Pcr {
            total_volume: 4.6,
            ..Pcr::default()
        };
        assert_eq!(state.water().to_string(), "0");
        let h = draw(state, show);
        assert_eq!(count(&h, "exceed"), 0);
        assert_eq!(count(&h, "-0.00"), 0);
    }

    #[test]
    fn pcr_rejects_negative_volumes() {
        let state = Pcr {
            overage_percent: -5.0,
            ..Pcr::default()
        };
        let h = draw(state, show);
        assert_eq!(count(&h, "cannot be negative"), 1);
        assert_eq!(count(&h, "— µL total"), 0);
        assert!(count(&h, "— µL") >= 14);
    }
}

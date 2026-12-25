//! Pure western blot calculations: loading, antibody volumes, gel recipe, warnings and
//! densitometry normalisation. No I/O and no UI. Errors are user-facing messages.

use crate::blots::model::{Blot, Lane, Probe};
use crate::inventory::model::Reagent;
use crate::lab::Id;

/// Rough guide only: (upper kDa bound, gel %). Above the last bound use `GEL_TABLE_FALLBACK`.
pub const GEL_TABLE: [(f64, f64); 4] = [(20.0, 15.0), (40.0, 12.0), (100.0, 10.0), (200.0, 8.0)];
pub const GEL_TABLE_FALLBACK: f64 = 6.0;

/// Suggested gel percentage for a protein size. Bounds are exclusive on the upper side
/// (20 kDa -> 12%).
pub fn suggested_gel_percent(kda: f64) -> f64 {
    GEL_TABLE
        .iter()
        .find(|(max, _)| kda < *max)
        .map_or(GEL_TABLE_FALLBACK, |(_, pct)| *pct)
}

#[derive(Clone, Debug, PartialEq)]
pub struct LaneLoad {
    pub sample_ul: f64,
    pub buffer_ul: f64,
    pub water_ul: f64,
}

/// Mix for one lane. `buffer_x` is the stock concentration of the loading buffer (4 -> 4x).
pub fn lane_load(
    load_ug: f64,
    ug_per_ul: f64,
    well_ul: f64,
    buffer_x: f64,
) -> Result<LaneLoad, String> {
    if ug_per_ul <= 0.0 {
        return Err("Sample concentration must be greater than 0".into());
    }
    if well_ul <= 0.0 || buffer_x <= 0.0 {
        return Err("Well volume and buffer concentration must be greater than 0".into());
    }
    let sample_ul = load_ug / ug_per_ul;
    let buffer_ul = well_ul / buffer_x;
    let water_ul = well_ul - sample_ul - buffer_ul;
    // Tolerance absorbs float noise when the lane fills the well exactly.
    if water_ul < -1e-9 {
        let max_ug = ((well_ul - buffer_ul) * ug_per_ul).max(0.0);
        return Err(format!(
            "Does not fit: at most {max_ug:.1} ug can be loaded in this lane"
        ));
    }
    Ok(LaneLoad {
        sample_ul,
        buffer_ul,
        water_ul: water_ul.max(0.0),
    })
}

/// Loading mix per lane of the blot; ladder lanes are `None`.
pub fn blot_loads(blot: &Blot) -> Vec<Option<Result<LaneLoad, String>>> {
    blot.lanes
        .iter()
        .map(|l| {
            (!l.ladder).then(|| lane_load(blot.load_ug, l.ug_per_ul, blot.well_ul, blot.buffer_x))
        })
        .collect()
}

/// Volume of antibody stock for a dilution given as denominator (1000 -> 1:1000).
pub fn antibody_ul(volume_ml: f64, dilution: f64) -> Result<f64, String> {
    if dilution <= 0.0 {
        return Err("Dilution must be greater than 0".into());
    }
    Ok(volume_ml * 1000.0 / dilution)
}

#[derive(Clone, Debug, PartialEq)]
pub struct AntibodyUse {
    pub reagent_id: Id,
    /// Reagent name and lot when the reagent still exists.
    pub name: Option<String>,
    pub lot: Option<String>,
    pub dilution: f64,
    pub ul: Result<f64, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProbeSummary {
    pub probe_id: Id,
    pub target: String,
    pub primary: Option<AntibodyUse>,
    pub secondary: Option<AntibodyUse>,
}

fn antibody_use(
    id: Option<Id>,
    dilution: f64,
    volume_ml: f64,
    reagents: &[Reagent],
) -> Option<AntibodyUse> {
    let reagent_id = id?;
    let r = reagents.iter().find(|r| r.id == reagent_id);
    Some(AntibodyUse {
        reagent_id,
        name: r.map(|r| r.display_name().to_owned()),
        lot: r.map(|r| r.lot.clone()),
        dilution,
        ul: antibody_ul(volume_ml, dilution),
    })
}

pub fn probe_summaries(blot: &Blot, reagents: &[Reagent]) -> Vec<ProbeSummary> {
    blot.probes
        .iter()
        .map(|p| ProbeSummary {
            probe_id: p.id,
            target: p.target.clone(),
            primary: antibody_use(p.primary, p.primary_dilution, p.volume_ml, reagents),
            secondary: antibody_use(p.secondary, p.secondary_dilution, p.volume_ml, reagents),
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct GelRecipe {
    pub percent: f64,
    /// (component, mL); the components add up to the total volume.
    pub resolving: Vec<(&'static str, f64)>,
    pub stacking: Vec<(&'static str, f64)>,
}

/// Standard Laemmli recipe from 30% acrylamide/bis stock, as fractions of the total volume.
/// Resolving: 1.5 M Tris pH 8.8 at 25%; stacking (5%): 1.0 M Tris pH 6.8 at 12.5%.
fn laemmli(
    acrylamide_pct: f64,
    tris: (&'static str, f64),
    total_ml: f64,
) -> Vec<(&'static str, f64)> {
    let mut parts = vec![
        ("30% acrylamide/bis", total_ml * acrylamide_pct / 30.0),
        (tris.0, total_ml * tris.1),
        ("10% SDS", total_ml * 0.01),
        ("10% APS", total_ml * 0.01),
        ("TEMED", total_ml * 0.001),
    ];
    let used: f64 = parts.iter().map(|(_, v)| v).sum();
    parts.push(("Water", total_ml - used));
    parts
}

/// Recipe for the given volumes (mL) of resolving and stacking gel.
pub fn gel_recipe(percent: f64, resolving_ml: f64, stacking_ml: f64) -> Result<GelRecipe, String> {
    if !(percent > 0.0 && percent <= 30.0) || resolving_ml <= 0.0 || stacking_ml <= 0.0 {
        return Err("Gel percentage must be in (0, 30] and volumes greater than 0".into());
    }
    Ok(GelRecipe {
        percent,
        resolving: laemmli(percent, ("1.5 M Tris pH 8.8", 0.25), resolving_ml),
        stacking: laemmli(5.0, ("1.0 M Tris pH 6.8", 0.125), stacking_ml),
    })
}

fn norm(s: &str) -> String {
    s.trim().to_lowercase()
}

/// Blot-level warnings, in plain language.
pub fn warnings(blot: &Blot, reagents: &[Reagent]) -> Vec<String> {
    let mut out = Vec::new();
    let find = |id: Option<Id>| id.and_then(|id| reagents.iter().find(|r| r.id == id));
    let mut hosts: Vec<(String, &Probe)> = Vec::new();
    for p in &blot.probes {
        let primary = find(p.primary).and_then(|r| r.antibody.as_ref());
        let secondary = find(p.secondary).and_then(|r| r.antibody.as_ref());
        let host = primary.map(|a| norm(&a.host)).filter(|h| !h.is_empty());
        if let (Some(host), Some(sec)) = (&host, secondary) {
            let target = norm(&sec.target);
            if !target.is_empty() && &target != host {
                out.push(format!(
                    "{}: secondary recognises {}, but the primary was raised in {}",
                    p.target,
                    sec.target.trim(),
                    host
                ));
            }
        }
        if let Some(h) = host {
            hosts.push((h, p));
        }
    }
    for (i, (h, a)) in hosts.iter().enumerate() {
        for (h2, b) in &hosts[i + 1..] {
            if h == h2 {
                out.push(format!(
                    "{} and {}: primaries from the same species ({h}) risk co-detection",
                    a.target, b.target
                ));
            }
        }
    }
    let controls = blot.probes.iter().filter(|p| p.loading_control);
    for c in controls {
        for p in blot.probes.iter().filter(|p| !p.loading_control) {
            let max = p.kda.max(c.kda);
            if p.kda > 0.0 && c.kda > 0.0 && (p.kda - c.kda).abs() < 0.1 * max {
                out.push(format!(
                    "{} ({} kDa) and loading control {} ({} kDa) have similar sizes",
                    p.target, p.kda, c.target, c.kda
                ));
            }
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct LaneResult {
    pub lane: usize,
    /// Signal / loading-control signal. `None` when either is missing or the control is 0.
    pub normalized: Option<f64>,
    /// `normalized` over the mean of the control lanes. `None` when unavailable.
    pub fold: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProbeResult {
    pub probe_id: Id,
    pub target: String,
    pub lanes: Vec<LaneResult>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Analysis {
    pub probes: Vec<ProbeResult>,
    pub warnings: Vec<String>,
}

fn is_control_lane(lane: &Lane, control: &str) -> bool {
    let c = norm(control);
    !c.is_empty() && (norm(&lane.sample) == c || norm(&lane.condition) == c)
}

/// Normalises each non-loading-control probe to the loading control per lane, then to the
/// mean of the control lanes (lanes whose sample or condition equals `blot.control`).
/// Ladder lanes are skipped. The first probe flagged `loading_control` is used.
pub fn analyze(blot: &Blot) -> Analysis {
    let mut a = Analysis::default();
    let Some(lc) = blot.probes.iter().find(|p| p.loading_control) else {
        a.warnings
            .push("No loading control probe: nothing to normalise to".into());
        return a;
    };
    if blot.control.trim().is_empty() {
        a.warnings
            .push("No control sample set: fold change unavailable".into());
    }
    for p in blot.probes.iter().filter(|p| !p.loading_control) {
        let mut lanes: Vec<(usize, Option<f64>)> = Vec::new();
        for (i, lane) in blot.lanes.iter().enumerate().filter(|(_, l)| !l.ladder) {
            let n = match (lane.signals.get(&p.id), lane.signals.get(&lc.id)) {
                (Some(s), Some(l)) if *l > 0.0 => Some(s / l),
                _ => None,
            };
            lanes.push((i, n));
        }
        let ctrl: Vec<f64> = lanes
            .iter()
            .filter(|(i, _)| is_control_lane(&blot.lanes[*i], &blot.control))
            .filter_map(|(_, n)| *n)
            .collect();
        let mean = (!ctrl.is_empty()).then(|| ctrl.iter().sum::<f64>() / ctrl.len() as f64);
        if !blot.control.trim().is_empty() && mean.is_none_or(|m| m <= 0.0) {
            a.warnings
                .push(format!("{}: control lanes have no usable signal", p.target));
        }
        a.probes.push(ProbeResult {
            probe_id: p.id,
            target: p.target.clone(),
            lanes: lanes
                .into_iter()
                .map(|(lane, normalized)| LaneResult {
                    lane,
                    normalized,
                    fold: normalized
                        .zip(mean)
                        .and_then(|(n, m)| (m > 0.0).then(|| n / m)),
                })
                .collect(),
        });
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::model::{Antibody, AntibodyRole};

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn load_fits_and_fills_with_water() {
        // 20 ug at 2 ug/uL = 10 uL sample, 20/4 = 5 uL buffer, 5 uL water.
        let l = lane_load(20.0, 2.0, 20.0, 4.0).unwrap();
        assert!(close(l.sample_ul, 10.0) && close(l.buffer_ul, 5.0) && close(l.water_ul, 5.0));
    }

    #[test]
    fn load_that_does_not_fit_reports_maximum() {
        // Room for 15 uL of sample at 1 ug/uL.
        let e = lane_load(40.0, 1.0, 20.0, 4.0).unwrap_err();
        assert!(e.contains("15.0 ug"), "{e}");
    }

    #[test]
    fn zero_concentration_is_an_error() {
        assert!(lane_load(20.0, 0.0, 20.0, 4.0).is_err());
    }

    #[test]
    fn ladder_lanes_are_not_calculated() {
        let blot = Blot {
            lanes: vec![
                Lane {
                    ladder: true,
                    ..Lane::default()
                },
                Lane {
                    ug_per_ul: 2.0,
                    ..Lane::default()
                },
            ],
            ..Blot::default()
        };
        let loads = blot_loads(&blot);
        assert!(loads[0].is_none() && loads[1].as_ref().unwrap().is_ok());
    }

    #[test]
    fn antibody_volume_and_bad_dilution() {
        assert!(close(antibody_ul(10.0, 1000.0).unwrap(), 10.0));
        assert!(antibody_ul(10.0, 0.0).is_err());
    }

    #[test]
    fn gel_table_and_recipe_sum() {
        assert_eq!(suggested_gel_percent(15.0), 15.0);
        assert_eq!(suggested_gel_percent(55.0), 10.0);
        assert_eq!(suggested_gel_percent(250.0), 6.0);
        let r = gel_recipe(12.0, 10.0, 5.0).unwrap();
        assert!(close(r.resolving.iter().map(|c| c.1).sum::<f64>(), 10.0));
        assert!(close(r.stacking.iter().map(|c| c.1).sum::<f64>(), 5.0));
        assert!(close(r.resolving[0].1, 4.0)); // 10 mL * 12/30
        assert!(gel_recipe(0.0, 10.0, 5.0).is_err());
    }

    fn reagent(id: Id, role: AntibodyRole, target: &str, host: &str) -> Reagent {
        Reagent {
            id,
            name: format!("ab{id}"),
            antibody: Some(Antibody {
                role,
                target: target.into(),
                host: host.into(),
                ..Antibody::default()
            }),
            ..Reagent::default()
        }
    }

    #[test]
    fn warns_on_species_mismatch_and_same_host_and_similar_size() {
        let reagents = vec![
            reagent(1, AntibodyRole::Primary, "p53", " Rabbit "),
            reagent(2, AntibodyRole::Secondary, "mouse", "goat"),
            reagent(3, AntibodyRole::Primary, "actin", "rabbit"),
        ];
        let blot = Blot {
            probes: vec![
                Probe {
                    id: 1,
                    target: "p53".into(),
                    kda: 53.0,
                    primary: Some(1),
                    secondary: Some(2),
                    ..Probe::default()
                },
                Probe {
                    id: 2,
                    target: "actin".into(),
                    kda: 50.0,
                    loading_control: true,
                    primary: Some(3),
                    ..Probe::default()
                },
            ],
            ..Blot::default()
        };
        let w = warnings(&blot, &reagents);
        assert!(w.iter().any(|m| m.contains("recognises mouse")), "{w:?}");
        assert!(w.iter().any(|m| m.contains("co-detection")), "{w:?}");
        assert!(w.iter().any(|m| m.contains("similar sizes")), "{w:?}");
    }

    #[test]
    fn matching_species_gives_no_mismatch_warning() {
        let reagents = vec![
            reagent(1, AntibodyRole::Primary, "p53", "Rabbit"),
            reagent(2, AntibodyRole::Secondary, "rabbit ", "goat"),
        ];
        let blot = Blot {
            probes: vec![Probe {
                id: 1,
                primary: Some(1),
                secondary: Some(2),
                ..Probe::default()
            }],
            ..Blot::default()
        };
        assert!(warnings(&blot, &reagents).is_empty());
    }

    fn lane(sample: &str, p: f64, lc: f64) -> Lane {
        Lane {
            sample: sample.into(),
            signals: [(1, p), (2, lc)].into(),
            ..Lane::default()
        }
    }

    #[test]
    fn normalisation_by_hand() {
        // Target p(1) / loading control(2): ctrl 100/50=2 and 60/20=3 (mean 2.5); treated 200/40=5.
        // Fold: ctrl 0.8 and 1.2, treated 2.0.
        let blot = Blot {
            control: "Ctrl".into(),
            probes: vec![
                Probe {
                    id: 1,
                    target: "p53".into(),
                    ..Probe::default()
                },
                Probe {
                    id: 2,
                    target: "actin".into(),
                    loading_control: true,
                    ..Probe::default()
                },
            ],
            lanes: vec![
                lane("ctrl", 100.0, 50.0),
                Lane {
                    ladder: true,
                    ..Lane::default()
                },
                lane("ctrl", 60.0, 20.0),
                lane("treated", 200.0, 40.0),
            ],
            ..Blot::default()
        };
        let a = analyze(&blot);
        assert_eq!(a.probes.len(), 1);
        let l = &a.probes[0].lanes;
        assert_eq!(l.len(), 3); // ladder skipped
        assert!(close(l[0].normalized.unwrap(), 2.0));
        assert!(close(l[0].fold.unwrap(), 0.8));
        assert!(close(l[1].fold.unwrap(), 1.2));
        assert_eq!(l[2].lane, 3);
        assert!(close(l[2].fold.unwrap(), 2.0));
    }

    #[test]
    fn zero_or_missing_loading_control_does_not_divide() {
        let mut blot = Blot {
            control: "ctrl".into(),
            probes: vec![
                Probe {
                    id: 1,
                    target: "p53".into(),
                    ..Probe::default()
                },
                Probe {
                    id: 2,
                    loading_control: true,
                    ..Probe::default()
                },
            ],
            lanes: vec![lane("ctrl", 10.0, 0.0), lane("x", 5.0, 5.0)],
            ..Blot::default()
        };
        let a = analyze(&blot);
        let l = &a.probes[0].lanes;
        assert_eq!(l[0].normalized, None);
        assert_eq!(l[1].normalized, Some(1.0));
        assert_eq!(l[1].fold, None);
        assert!(!a.warnings.is_empty());
        blot.probes.remove(1);
        assert!(analyze(&blot).probes.is_empty());
    }
}

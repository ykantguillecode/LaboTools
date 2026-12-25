//! qPCR calculations: plate design, master mix, standard curve, relative
//! expression (Pfaffl, which is exactly 2^-ΔΔCt at 100% efficiency), warnings
//! and Ct table parsing. Pure functions; the UI decides what to apply.

use crate::plates::model::{
    Plate, PlateFormat, Pos, Qpcr, QpcrMix, WELL_COLOURS, Well, WellTask, well_name,
};

/// Rule-of-thumb thresholds behind the warnings.
pub const EFFICIENCY_MIN: f64 = 0.90;
pub const EFFICIENCY_MAX: f64 = 1.10;
pub const R2_MIN: f64 = 0.98;
/// Largest acceptable SD (in cycles) between technical replicates.
pub const TECHNICAL_SD_MAX: f64 = 0.3;
/// Fewest dilution levels a standard curve needs.
pub const MIN_CURVE_LEVELS: usize = 3;

// ---------------------------------------------------------------- design

pub struct StandardsSpec {
    /// Quantity of the most concentrated level.
    pub top_quantity: f64,
    /// Each level is the previous one divided by this (> 1).
    pub dilution_factor: f64,
    pub levels: usize,
}

pub struct DesignSpec {
    pub samples: Vec<String>,
    pub targets: Vec<String>,
    pub replicates: usize,
    /// One no-template control group per target.
    pub ntc: bool,
    /// One standard curve per target.
    pub standards: Option<StandardsSpec>,
}

/// The wells of an automatic layout: per target, samples, then NTC, then
/// standards. A replicate group is never split across rows. Returns the plan
/// only; it never touches a plate.
pub fn design_layout(spec: &DesignSpec, format: PlateFormat) -> Result<Vec<Well>, String> {
    let (rows, cols) = format.size();
    let reps = spec.replicates;
    if spec.samples.is_empty() || spec.targets.is_empty() {
        return Err("Add at least one sample and one target.".to_owned());
    }
    if reps == 0 {
        return Err("Replicates must be at least 1.".to_owned());
    }
    if reps > usize::from(cols) {
        return Err(format!(
            "{reps} replicates do not fit in one {}-well row ({cols} columns).",
            format.label()
        ));
    }
    if let Some(s) = &spec.standards {
        if s.levels < MIN_CURVE_LEVELS {
            return Err(format!(
                "A standard curve needs at least {MIN_CURVE_LEVELS} levels."
            ));
        }
        if s.top_quantity.is_nan()
            || s.top_quantity <= 0.0
            || s.dilution_factor.is_nan()
            || s.dilution_factor <= 1.0
        {
            return Err("Standards need a top quantity > 0 and a dilution factor > 1.".to_owned());
        }
    }
    // (sample label, task, quantity, colour) per replicate group.
    let mut groups: Vec<(String, WellTask, Option<f64>, u8, &str)> = Vec::new();
    let n = spec.samples.len();
    for target in &spec.targets {
        for (i, sample) in spec.samples.iter().enumerate() {
            groups.push((sample.clone(), WellTask::Unknown, None, i as u8, target));
        }
        if spec.ntc {
            groups.push(("NTC".to_owned(), WellTask::Ntc, None, n as u8, target));
        }
        if let Some(s) = &spec.standards {
            for level in 0..s.levels {
                let q = s.top_quantity / s.dilution_factor.powi(level as i32);
                let label = format!("Std {}", level + 1);
                groups.push((label, WellTask::Standard, Some(q), n as u8 + 1, target));
            }
        }
    }
    let per_row = usize::from(cols) / reps;
    let capacity = per_row * usize::from(rows);
    if groups.len() > capacity {
        return Err(format!(
            "The design needs {} wells ({} groups of {reps}) but a {} plate holds {} \
             whole groups ({} wells).",
            groups.len() * reps,
            groups.len(),
            format.label(),
            capacity,
            capacity * reps
        ));
    }
    let mut wells = Vec::with_capacity(groups.len() * reps);
    for (g, (sample, task, quantity, colour, target)) in groups.into_iter().enumerate() {
        let (row, slot) = (g / per_row, g % per_row);
        for r in 0..reps {
            wells.push(Well {
                row: row as u8,
                col: (slot * reps + r) as u8,
                sample: sample.clone(),
                replicate: Some(r as u32 + 1),
                colour: colour % WELL_COLOURS,
                target: target.to_owned(),
                task,
                quantity,
                ..Well::default()
            });
        }
    }
    Ok(wells)
}

// ------------------------------------------------------------ master mix

pub struct MixComponent {
    pub name: String,
    pub ul: f64,
}

pub struct TargetMix {
    pub target: String,
    /// Real wells of this target, NTC included.
    pub wells: usize,
    /// Master mix to prepare, overage included.
    pub components: Vec<MixComponent>,
    pub total_ul: f64,
    /// Mix to dispense in each well (reaction volume minus the template).
    pub per_well_ul: f64,
    /// Template added to each well separately, not part of the mix.
    pub template_ul: f64,
}

/// Mix for `wells` reactions of one target.
pub fn master_mix(mix: &QpcrMix, target: &str, wells: usize) -> Result<TargetMix, String> {
    let positive = [
        ("reaction volume", mix.reaction_ul),
        ("master mix concentration", mix.master_x),
        ("primer stock", mix.primer_stock_um),
        ("primer final concentration", mix.primer_final_nm),
        ("template volume", mix.template_ul),
    ];
    if let Some((name, _)) = positive.iter().find(|(_, v)| v.is_nan() || *v <= 0.0) {
        return Err(format!("The {name} must be greater than 0."));
    }
    if mix.overage_percent.is_nan() || mix.overage_percent < 0.0 {
        return Err("The overage cannot be negative.".to_owned());
    }
    let master = mix.reaction_ul / mix.master_x;
    // C1·V1 = C2·V2, with the final concentration in nM and the stock in µM.
    let primer = mix.reaction_ul * (mix.primer_final_nm / 1000.0) / mix.primer_stock_um;
    let water = mix.reaction_ul - master - 2.0 * primer - mix.template_ul;
    if water < 0.0 {
        return Err(format!(
            "The components add up to {:.2} µL, more than the {} µL reaction.",
            mix.reaction_ul - water,
            mix.reaction_ul
        ));
    }
    let scale = wells as f64 * (1.0 + mix.overage_percent / 100.0);
    let line = |name: &str, ul: f64| MixComponent {
        name: name.to_owned(),
        ul: ul * scale,
    };
    let components = vec![
        line("Master mix", master),
        line("Forward primer", primer),
        line("Reverse primer", primer),
        line("Water", water),
    ];
    Ok(TargetMix {
        target: target.to_owned(),
        wells,
        total_ul: components.iter().map(|c| c.ul).sum(),
        components,
        per_well_ul: mix.reaction_ul - mix.template_ul,
        template_ul: mix.template_ul,
    })
}

/// One mix per target present on the plate, in first-appearance order.
pub fn master_mixes(plate: &Plate) -> Result<Vec<TargetMix>, String> {
    let qpcr = plate.qpcr.as_ref().ok_or("This is not a qPCR plate.")?;
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for w in plate.wells.iter().filter(|w| !w.target.trim().is_empty()) {
        match counts.iter_mut().find(|(t, _)| *t == w.target) {
            Some((_, n)) => *n += 1,
            None => counts.push((&w.target, 1)),
        }
    }
    counts
        .into_iter()
        .map(|(t, n)| master_mix(&qpcr.mix, t, n))
        .collect()
}

// ----------------------------------------------------------- statistics

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

/// Sample SD (n - 1); `None` below two values.
fn sd(v: &[f64]) -> Option<f64> {
    if v.len() < 2 {
        return None;
    }
    let m = mean(v);
    Some((v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() - 1) as f64).sqrt())
}

/// Wells that count: not excluded, with a Ct.
fn usable(plate: &Plate) -> impl Iterator<Item = (&Well, f64)> {
    plate
        .wells
        .iter()
        .filter(|w| !w.excluded)
        .filter_map(|w| w.ct.filter(|c| c.is_finite()).map(|c| (w, c)))
}

// ------------------------------------------------------- standard curve

#[derive(Clone, Debug, PartialEq)]
pub struct StandardCurve {
    pub target: String,
    pub slope: f64,
    pub intercept: f64,
    pub r2: f64,
    /// Fraction: 1.0 is 100%.
    pub efficiency: f64,
    pub levels: usize,
    pub points: usize,
}

/// Linear fit of Ct against log10(quantity) over the target's usable
/// Standard wells.
pub fn standard_curve(plate: &Plate, target: &str) -> Result<StandardCurve, String> {
    let points: Vec<(f64, f64)> = usable(plate)
        .filter(|(w, _)| w.task == WellTask::Standard && w.target == target)
        .filter_map(|(w, ct)| w.quantity.filter(|q| *q > 0.0).map(|q| (q.log10(), ct)))
        .collect();
    let mut levels: Vec<f64> = points.iter().map(|p| p.0).collect();
    levels.sort_by(f64::total_cmp);
    levels.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    if levels.len() < MIN_CURVE_LEVELS {
        return Err(format!(
            "{target}: the standard curve has {} level(s) with a Ct; at least {MIN_CURVE_LEVELS} are needed.",
            levels.len()
        ));
    }
    let n = points.len() as f64;
    let (mx, my) = (
        points.iter().map(|p| p.0).sum::<f64>() / n,
        points.iter().map(|p| p.1).sum::<f64>() / n,
    );
    let sxx: f64 = points.iter().map(|p| (p.0 - mx).powi(2)).sum();
    let sxy: f64 = points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let syy: f64 = points.iter().map(|p| (p.1 - my).powi(2)).sum();
    let slope = sxy / sxx;
    if slope == 0.0 || !slope.is_finite() {
        return Err(format!("{target}: the standard curve is flat."));
    }
    Ok(StandardCurve {
        target: target.to_owned(),
        slope,
        intercept: my - slope * mx,
        r2: if syy == 0.0 {
            1.0
        } else {
            sxy * sxy / (sxx * syy)
        },
        efficiency: 10f64.powf(-1.0 / slope) - 1.0,
        levels: levels.len(),
        points: points.len(),
    })
}

// ------------------------------------------------------------- warnings

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarningKind {
    Efficiency,
    CurveFit,
    TechnicalSd,
    NtcAmplified,
    Skipped,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Warning {
    pub kind: WarningKind,
    pub message: String,
}

fn warn(kind: WarningKind, message: String) -> Warning {
    Warning { kind, message }
}

/// Per (sample, target): the usable Cts of the non-control wells.
fn technical_groups(plate: &Plate) -> Vec<(&str, &str, Vec<f64>)> {
    let mut groups: Vec<(&str, &str, Vec<f64>)> = Vec::new();
    for (w, ct) in usable(plate).filter(|(w, _)| w.task == WellTask::Unknown) {
        match groups
            .iter_mut()
            .find(|g| g.0 == w.sample && g.1 == w.target)
        {
            Some(g) => g.2.push(ct),
            None => groups.push((&w.sample, &w.target, vec![ct])),
        }
    }
    groups
}

/// Quality warnings for a plate.
pub fn check(plate: &Plate) -> Vec<Warning> {
    let mut out = Vec::new();
    if let Some(q) = &plate.qpcr {
        for e in q.efficiencies.iter().filter(|e| e.efficiency > 0.0) {
            if !(EFFICIENCY_MIN..=EFFICIENCY_MAX).contains(&e.efficiency) {
                out.push(warn(
                    WarningKind::Efficiency,
                    format!(
                        "{}: efficiency {:.0}% is outside {:.0}-{:.0}%.",
                        e.target,
                        e.efficiency * 100.0,
                        EFFICIENCY_MIN * 100.0,
                        EFFICIENCY_MAX * 100.0
                    ),
                ));
            }
        }
    }
    let mut targets: Vec<&str> = Vec::new();
    for w in plate.wells.iter().filter(|w| w.task == WellTask::Standard) {
        if !targets.contains(&w.target.as_str()) {
            targets.push(&w.target);
        }
    }
    for t in targets {
        if let Ok(c) = standard_curve(plate, t) {
            if c.r2 < R2_MIN {
                out.push(warn(
                    WarningKind::CurveFit,
                    format!("{t}: standard curve R² {:.3} is below {R2_MIN}.", c.r2),
                ));
            }
            if !(EFFICIENCY_MIN..=EFFICIENCY_MAX).contains(&c.efficiency) {
                out.push(warn(
                    WarningKind::Efficiency,
                    format!(
                        "{t}: standard curve efficiency {:.0}% is outside {:.0}-{:.0}%.",
                        c.efficiency * 100.0,
                        EFFICIENCY_MIN * 100.0,
                        EFFICIENCY_MAX * 100.0
                    ),
                ));
            }
        }
    }
    for (w, ct) in usable(plate).filter(|(w, _)| w.task == WellTask::Ntc) {
        out.push(warn(
            WarningKind::NtcAmplified,
            format!(
                "{}: the no-template control {} amplified (Ct {ct:.2}).",
                w.target,
                well_name(w.pos())
            ),
        ));
    }
    for (sample, target, cts) in technical_groups(plate) {
        if let Some(s) = sd(&cts).filter(|s| *s > TECHNICAL_SD_MAX) {
            out.push(warn(
                WarningKind::TechnicalSd,
                format!("{sample} / {target}: technical SD {s:.2} is above {TECHNICAL_SD_MAX}."),
            ));
        }
    }
    out
}

// ---------------------------------------------------- relative expression

/// Result for one (group, target). Samples sharing a `condition` are
/// biological replicates of that group; a well with no condition is its own
/// group, named after the sample.
#[derive(Clone, Debug, PartialEq)]
pub struct Expression {
    pub group: String,
    pub target: String,
    /// Geometric mean over biological samples of the normalised RQ.
    pub rq: f64,
    pub log2_rq: f64,
    /// SD of log2(RQ) between biological samples; `None` when n = 1.
    pub sd_log2: Option<f64>,
    /// Biological samples contributing.
    pub n: usize,
}

pub struct Analysis {
    pub results: Vec<Expression>,
    pub warnings: Vec<Warning>,
}

fn efficiency_of(q: &Qpcr, target: &str) -> f64 {
    q.efficiencies
        .iter()
        .find(|e| e.target == target && e.efficiency > 0.0)
        .map_or(1.0, |e| e.efficiency)
}

fn group_of(w: &Well) -> &str {
    if w.condition.trim().is_empty() {
        &w.sample
    } else {
        &w.condition
    }
}

/// Mean Ct of every (group, sample, target): technical replicates first.
fn sample_means(plate: &Plate) -> Vec<(&str, &str, &str, f64)> {
    let mut acc: Vec<(&str, &str, &str, Vec<f64>)> = Vec::new();
    for (w, ct) in usable(plate).filter(|(w, _)| w.task == WellTask::Unknown) {
        let (g, s, t) = (group_of(w), w.sample.as_str(), w.target.as_str());
        match acc.iter_mut().find(|a| (a.0, a.1, a.2) == (g, s, t)) {
            Some(a) => a.3.push(ct),
            None => acc.push((g, s, t, vec![ct])),
        }
    }
    acc.into_iter()
        .map(|(g, s, t, v)| (g, s, t, mean(&v)))
        .collect()
}

/// RQ = (1+E)^(Ct_control - Ct) per target, divided by the geometric mean of
/// the reference targets' RQ of the same sample. `plate.qpcr.control` names
/// the control group.
pub fn analyse(plate: &Plate) -> Result<Analysis, String> {
    let q = plate.qpcr.as_ref().ok_or("This is not a qPCR plate.")?;
    if q.references.is_empty() {
        return Err("Choose at least one reference gene.".to_owned());
    }
    if q.control.trim().is_empty() {
        return Err("Choose the control sample.".to_owned());
    }
    let means = sample_means(plate);
    // Control Ct per target: mean of the control group's sample means.
    let control_ct = |target: &str| {
        let v: Vec<f64> = means
            .iter()
            .filter(|m| m.0 == q.control && m.2 == target)
            .map(|m| m.3)
            .collect();
        (!v.is_empty()).then(|| mean(&v))
    };
    let mut warnings = check(plate);
    let rq = |target: &str, ct: f64, c: f64| (1.0 + efficiency_of(q, target)).powf(c - ct);

    let mut samples: Vec<(&str, &str)> = Vec::new();
    for m in &means {
        if !samples.contains(&(m.0, m.1)) {
            samples.push((m.0, m.1));
        }
    }
    let mut results: Vec<Expression> = Vec::new();
    let mut per_group: Vec<(&str, &str, Vec<f64>)> = Vec::new();
    for &(group, sample) in &samples {
        let ct_of = |t: &str| {
            means
                .iter()
                .find(|m| m.1 == sample && m.0 == group && m.2 == t)
                .map(|m| m.3)
        };
        let mut ref_rqs = Vec::new();
        for r in &q.references {
            if let (Some(ct), Some(c)) = (ct_of(r), control_ct(r)) {
                ref_rqs.push(rq(r, ct, c).ln());
            }
        }
        if ref_rqs.len() < q.references.len() {
            warnings.push(warn(
                WarningKind::Skipped,
                format!("{sample}: a reference gene has no Ct (or none in the control); skipped."),
            ));
            continue;
        }
        let ref_geo = mean(&ref_rqs);
        for m in means.iter().filter(|m| m.1 == sample && m.0 == group) {
            let t = m.2;
            if q.references.iter().any(|r| r == t) {
                continue;
            }
            let Some(c) = control_ct(t) else {
                warnings.push(warn(
                    WarningKind::Skipped,
                    format!("{t}: no Ct in the control sample; skipped."),
                ));
                continue;
            };
            let log2 = (rq(t, m.3, c).ln() - ref_geo) / std::f64::consts::LN_2;
            match per_group.iter_mut().find(|p| p.0 == group && p.1 == t) {
                Some(p) => p.2.push(log2),
                None => per_group.push((group, t, vec![log2])),
            }
        }
    }
    for (group, target, logs) in per_group {
        let log2_rq = mean(&logs);
        results.push(Expression {
            group: group.to_owned(),
            target: target.to_owned(),
            rq: log2_rq.exp2(),
            log2_rq,
            sd_log2: sd(&logs),
            n: logs.len(),
        });
    }
    warnings.dedup();
    Ok(Analysis { results, warnings })
}

// ------------------------------------------------------------ Ct paste

#[derive(Debug, PartialEq)]
pub struct Rejected {
    /// 1-based line number in the pasted text.
    pub line: usize,
    pub text: String,
    pub reason: String,
}

#[derive(Debug, Default, PartialEq)]
pub struct ParsedCt {
    /// `None` is "Undetermined" or empty: no Ct.
    pub rows: Vec<(Pos, Option<f64>)>,
    pub rejected: Vec<Rejected>,
}

/// "A1" or "A01" in `format`.
pub fn parse_well(text: &str, format: PlateFormat) -> Option<Pos> {
    let text = text.trim();
    let letter = text.chars().next()?.to_ascii_uppercase();
    let number: u32 = text[1..].parse().ok()?;
    if !letter.is_ascii_uppercase() || number == 0 {
        return None;
    }
    let pos = (letter as u8 - b'A', u8::try_from(number - 1).ok()?);
    format.contains(pos).then_some(pos)
}

/// Parses a pasted Well/Ct table. Separator: tab, else `;`, else `,`. Decimal
/// commas are accepted unless `,` is the separator. A header row with Well and
/// Ct (or Cq) columns picks the columns, skipping any lines above it;
/// without one, the first two columns are used.
pub fn parse_ct_table(text: &str, format: PlateFormat) -> ParsedCt {
    let sep = ['\t', ';']
        .into_iter()
        .find(|s| text.contains(*s))
        .unwrap_or(',');
    let mut cols: Option<(usize, usize)> = None;
    let mut out = ParsedCt::default();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let cells: Vec<&str> = line
            .split(sep)
            .map(|c| c.trim().trim_matches('"').trim())
            .collect();
        let find = |names: &[&str]| {
            cells
                .iter()
                .position(|c| names.iter().any(|n| c.eq_ignore_ascii_case(n)))
        };
        if let (Some(w), Some(c)) = (
            find(&["well position"]).or_else(|| find(&["well"])),
            find(&["ct", "cq"]),
        ) {
            // Lines above the header were instrument metadata.
            out = ParsedCt::default();
            cols = Some((w, c));
            continue;
        }
        let (wi, ci) = cols.unwrap_or((0, 1));
        let mut reject = |reason: &str| {
            out.rejected.push(Rejected {
                line: i + 1,
                text: line.to_owned(),
                reason: reason.to_owned(),
            });
        };
        let (Some(well), Some(ct)) = (cells.get(wi), cells.get(ci)) else {
            reject("missing well or Ct column");
            continue;
        };
        let Some(pos) = parse_well(well, format) else {
            reject(&format!(
                "'{well}' is not a well of a {} plate",
                format.label()
            ));
            continue;
        };
        if out.rows.iter().any(|r| r.0 == pos) {
            reject("well appears more than once");
            continue;
        }
        let ct = if ct.is_empty() || ct.eq_ignore_ascii_case("undetermined") {
            None
        } else {
            let t = if sep == ',' {
                ct.to_string()
            } else {
                ct.replace(',', ".")
            };
            match t.parse::<f64>().ok().filter(|v| v.is_finite()) {
                Some(v) => Some(v),
                None => {
                    reject(&format!("'{ct}' is not a number"));
                    continue;
                }
            }
        };
        out.rows.push((pos, ct));
    }
    out
}

/// Writes the planned wells over the plate; wells elsewhere stay as they are.
pub fn apply_layout(plate: &mut Plate, wells: Vec<Well>) {
    plate
        .wells
        .retain(|w| !wells.iter().any(|n| n.pos() == w.pos()));
    plate.wells.extend(wells);
    plate.wells.sort_by_key(Well::pos);
}

/// Sets the Ct of the wells in `parsed` and nothing else (an "Undetermined"
/// row clears it). Returns the applied count and the positions that have no
/// sample, which are left alone.
pub fn apply_ct(plate: &mut Plate, parsed: &ParsedCt) -> (usize, Vec<Pos>) {
    let mut applied = 0;
    let mut unassigned = Vec::new();
    for &(pos, ct) in &parsed.rows {
        match plate.wells.iter_mut().find(|w| w.pos() == pos) {
            Some(w) => {
                w.ct = ct;
                applied += 1;
            }
            None => unassigned.push(pos),
        }
    }
    (applied, unassigned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plates::model::TargetEfficiency;

    fn well(sample: &str, condition: &str, target: &str, ct: f64) -> Well {
        Well {
            sample: sample.to_owned(),
            condition: condition.to_owned(),
            target: target.to_owned(),
            ct: Some(ct),
            ..Well::default()
        }
    }

    fn plate(wells: Vec<Well>, efficiencies: Vec<(&str, f64)>) -> Plate {
        let mut wells = wells;
        for (i, w) in wells.iter_mut().enumerate() {
            (w.row, w.col) = ((i / 12) as u8, (i % 12) as u8);
        }
        Plate {
            wells,
            qpcr: Some(Qpcr {
                references: vec!["GAPDH".to_owned()],
                control: "Ctrl".to_owned(),
                efficiencies: efficiencies
                    .into_iter()
                    .map(|(t, e)| TargetEfficiency {
                        target: t.to_owned(),
                        efficiency: e,
                    })
                    .collect(),
                ..Qpcr::default()
            }),
            ..Plate::default()
        }
    }

    /// Ctrl: GAPDH 18, MYC 26 (two replicates 25.9 and 26.1 average to 26).
    /// Treated: GAPDH 18.5, MYC 24 (+ an excluded outlier 30 that must be ignored).
    fn two_samples(eff: Vec<(&str, f64)>) -> Plate {
        let mut outlier = well("Treated", "", "MYC", 30.0);
        outlier.excluded = true;
        plate(
            vec![
                well("Ctrl", "", "GAPDH", 18.0),
                well("Ctrl", "", "MYC", 25.9),
                well("Ctrl", "", "MYC", 26.1),
                well("Treated", "", "GAPDH", 18.5),
                well("Treated", "", "MYC", 24.0),
                outlier,
            ],
            eff,
        )
    }

    #[test]
    fn hand_computed_with_unequal_efficiencies() {
        // E_MYC = 0.9, E_GAPDH = 1.0.
        // RQ_MYC = 1.9^(26 - 24) = 3.61; RQ_GAPDH = 2^(18 - 18.5) = 2^-0.5 = 0.70711.
        // Normalised = 3.61 / 0.70711 = 5.1054.
        let a = analyse(&two_samples(vec![("MYC", 0.9)])).unwrap();
        let r = a
            .results
            .iter()
            .find(|r| r.group == "Treated" && r.target == "MYC")
            .unwrap();
        assert!((r.rq - 3.61 / 2f64.powf(-0.5)).abs() < 1e-9, "{}", r.rq);
        assert!((r.rq - 5.1054).abs() < 1e-3);
        assert_eq!((r.n, r.sd_log2), (1, None));
    }

    #[test]
    fn full_efficiency_is_the_classic_ddct() {
        // dCt_treated = 24 - 18.5 = 5.5; dCt_ctrl = 26 - 18 = 8; ddCt = -2.5.
        let a = analyse(&two_samples(vec![])).unwrap();
        let r = a.results.iter().find(|r| r.group == "Treated").unwrap();
        assert!((r.rq - 2f64.powf(2.5)).abs() < 1e-9);
        let c = a.results.iter().find(|r| r.group == "Ctrl").unwrap();
        assert!((c.rq - 1.0).abs() < 1e-9);
    }

    #[test]
    fn biological_replicates_give_sd_in_log2() {
        // Control group "Ctrl" has samples c1, c2; treated group t1, t2.
        // Reference equal everywhere, so RQ = 2^(Cctrl - Ct) with Cctrl = mean(26, 26) = 26.
        // t1: 24 -> log2 = 2; t2: 23 -> log2 = 3. mean 2.5, SD = 0.7071.
        let p = plate(
            vec![
                well("c1", "Ctrl", "GAPDH", 18.0),
                well("c1", "Ctrl", "MYC", 26.0),
                well("c2", "Ctrl", "GAPDH", 18.0),
                well("c2", "Ctrl", "MYC", 26.0),
                well("t1", "Treated", "GAPDH", 18.0),
                well("t1", "Treated", "MYC", 24.0),
                well("t2", "Treated", "GAPDH", 18.0),
                well("t2", "Treated", "MYC", 23.0),
            ],
            vec![],
        );
        let a = analyse(&p).unwrap();
        let r = a.results.iter().find(|r| r.group == "Treated").unwrap();
        assert_eq!(r.n, 2);
        assert!((r.log2_rq - 2.5).abs() < 1e-9);
        assert!((r.sd_log2.unwrap() - 0.5f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn excluded_wells_are_ignored() {
        let with = analyse(&two_samples(vec![])).unwrap();
        let mut p = two_samples(vec![]);
        p.wells.pop(); // drop the outlier entirely
        let without = analyse(&p).unwrap();
        assert_eq!(with.results, without.results);
    }

    #[test]
    fn a_perfect_curve_has_100_percent_efficiency() {
        let wells = (0..4)
            .flat_map(|i| {
                let q = 1000.0 / 10f64.powi(i);
                (0..2).map(move |_| Well {
                    task: WellTask::Standard,
                    target: "MYC".to_owned(),
                    quantity: Some(q),
                    ct: Some(-3.32 * q.log10() + 38.0),
                    ..Well::default()
                })
            })
            .collect();
        let p = plate(wells, vec![]);
        let c = standard_curve(&p, "MYC").unwrap();
        assert!((c.efficiency - 1.0).abs() < 0.01, "{}", c.efficiency);
        assert!((c.slope + 3.32).abs() < 1e-9 && (c.intercept - 38.0).abs() < 1e-9);
        assert!((c.r2 - 1.0).abs() < 1e-9);
        assert_eq!((c.levels, c.points), (4, 8));
        assert!(check(&p).is_empty());
    }

    #[test]
    fn a_curve_needs_three_levels() {
        let wells = (0..2)
            .map(|i| Well {
                task: WellTask::Standard,
                target: "MYC".to_owned(),
                quantity: Some(10f64.powi(i)),
                ct: Some(20.0 + f64::from(i)),
                ..Well::default()
            })
            .collect();
        assert!(standard_curve(&plate(wells, vec![]), "MYC").is_err());
    }

    #[test]
    fn warnings_cover_ntc_efficiency_and_technical_sd() {
        let mut ntc = well("NTC", "", "MYC", 35.0);
        ntc.task = WellTask::Ntc;
        let p = plate(
            vec![ntc, well("a", "", "MYC", 20.0), well("a", "", "MYC", 21.0)],
            vec![("MYC", 0.8)],
        );
        let kinds: Vec<_> = check(&p).iter().map(|w| w.kind).collect();
        for k in [
            WarningKind::NtcAmplified,
            WarningKind::Efficiency,
            WarningKind::TechnicalSd,
        ] {
            assert!(kinds.contains(&k), "{k:?} in {kinds:?}");
        }
        // The demo-like case: an NTC without Ct raises nothing.
        let mut quiet = well("NTC", "", "MYC", 0.0);
        (quiet.task, quiet.ct) = (WellTask::Ntc, None);
        assert!(check(&plate(vec![quiet], vec![])).is_empty());
    }

    #[test]
    fn master_mix_volumes() {
        // 20 µL, 2x master -> 10 µL; primers 20 * 0.4 / 10 = 0.8 µL each;
        // template 2 -> water 20 - 10 - 1.6 - 2 = 6.4. 10 wells + 10% = x11.
        let m = master_mix(&QpcrMix::default(), "MYC", 10).unwrap();
        let ul: Vec<f64> = m.components.iter().map(|c| c.ul).collect();
        for (got, want) in ul.iter().zip([110.0, 8.8, 8.8, 70.4]) {
            assert!((got - want).abs() < 1e-9, "{ul:?}");
        }
        assert!((m.per_well_ul - 18.0).abs() < 1e-9);
        let bad = QpcrMix {
            template_ul: 15.0,
            ..QpcrMix::default()
        };
        assert!(master_mix(&bad, "MYC", 1).is_err());
        let zero = QpcrMix {
            master_x: 0.0,
            ..QpcrMix::default()
        };
        assert!(master_mix(&zero, "MYC", 1).is_err());
    }

    #[test]
    fn master_mixes_count_ntc_wells_per_target() {
        let mut ntc = well("NTC", "", "MYC", 0.0);
        ntc.task = WellTask::Ntc;
        let p = plate(
            vec![
                well("a", "", "MYC", 20.0),
                ntc,
                well("a", "", "GAPDH", 18.0),
            ],
            vec![],
        );
        let mixes = master_mixes(&p).unwrap();
        assert_eq!(
            mixes
                .iter()
                .map(|m| (m.target.as_str(), m.wells))
                .collect::<Vec<_>>(),
            [("MYC", 2), ("GAPDH", 1)]
        );
    }

    #[test]
    fn layout_keeps_replicate_groups_in_a_row() {
        let spec = DesignSpec {
            samples: vec!["a".into(), "b".into(), "c".into(), "d".into(), "e".into()],
            targets: vec!["MYC".into(), "GAPDH".into()],
            replicates: 3,
            ntc: true,
            standards: Some(StandardsSpec {
                top_quantity: 1000.0,
                dilution_factor: 10.0,
                levels: 4,
            }),
        };
        // 2 targets x (5 + 1 + 4) groups = 20 groups of 3; a 96-well row holds 4.
        let wells = design_layout(&spec, PlateFormat::W96).unwrap();
        assert_eq!(wells.len(), 60);
        for g in wells.chunks(3) {
            assert!(g.iter().all(|w| w.row == g[0].row));
            assert_eq!(g[2].col, g[0].col + 2);
        }
        assert!(wells.iter().all(|w| w.col < 12 && w.row < 8));
        let std2 = wells.iter().find(|w| w.sample == "Std 2").unwrap();
        assert_eq!(std2.quantity, Some(100.0));
    }

    #[test]
    fn a_full_plate_is_an_error() {
        let spec = DesignSpec {
            samples: (0..20).map(|i| format!("s{i}")).collect(),
            targets: vec!["MYC".into(), "GAPDH".into()],
            replicates: 3,
            ntc: true,
            standards: None,
        };
        let err = design_layout(&spec, PlateFormat::W96).unwrap_err();
        assert!(err.contains("126 wells"), "{err}");
        // 6 replicates in a 4-column row can never fit.
        let wide = DesignSpec {
            replicates: 5,
            ..spec
        };
        assert!(design_layout(&wide, PlateFormat::W24).is_err());
    }

    #[test]
    fn pasted_tables_accept_header_names_wells_and_decimal_commas() {
        let text = "Block Type\t96\nWell\tWell Position\tCt\nignored\n1\tA01\t24,5\n2\tB2\tUndetermined\n3\tZ99\t20\n4\tA01\t21\n5\tC3\tx";
        let p = parse_ct_table(text, PlateFormat::W96);
        assert_eq!(p.rows, [((0, 0), Some(24.5)), ((1, 1), None)]);
        // "Well" header at column 0 is the index here, so the plain columns case:
        let simple = parse_ct_table("Well;Ct\nA1;19,25\nH12;Undetermined", PlateFormat::W96);
        assert_eq!(simple.rows, [((0, 0), Some(19.25)), ((7, 11), None)]);
        assert!(simple.rejected.is_empty());
        let csv = parse_ct_table("Well,Ct\nA1,19.25", PlateFormat::W96);
        assert_eq!(csv.rows, [((0, 0), Some(19.25))]);
        assert!(p.rejected.len() >= 3, "{:?}", p.rejected);
    }

    #[test]
    fn applying_ct_touches_only_the_pasted_wells() {
        let mut p = plate(
            vec![well("a", "", "T", 20.0), well("b", "", "T", 21.0)],
            vec![],
        );
        let parsed = parse_ct_table("A2\tUndetermined\nA5\t30\n", p.format);
        let (applied, unassigned) = apply_ct(&mut p, &parsed);
        assert_eq!((applied, unassigned), (1, vec![(0, 4)]));
        assert_eq!((p.wells[0].ct, p.wells[1].ct), (Some(20.0), None));
    }
}

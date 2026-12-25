//! The example lab.

use chrono::Local;

use crate::blots::model::{Blot, Lane, Probe};
use crate::culture::model::{Culture, CultureStatus, FreezeBatch, Thaw};
use crate::inventory::model::{Antibody, AntibodyRole, Reagent};
use crate::lab::Lab;
use crate::notebook::model::{Attachment, Note, NoteStatus};
use crate::plates::model::{Plate, Qpcr, TargetEfficiency, WellEdit, WellTask, rectangle};
use crate::protocols::model::{Protocol, ProtocolStep};
use crate::stocks::model::{Stock, StockKind};
use crate::timers::model::BenchTimer;

pub fn lab() -> Lab {
    let now = Local::now();
    let day = now.date_naive();
    let ago = |d: i64| day - chrono::Duration::days(d);
    let mut lab = Lab {
        name: "Cell Biology Lab".to_owned(),
        ..Lab::default()
    };

    let passage_protocol = lab.new_id();
    lab.protocols.push(Protocol {
        id: passage_protocol,
        name: "Passage adherent cells".to_owned(),
        category: "Cell culture".to_owned(),
        description:
            "Split a confluent adherent monolayer into fresh flasks. Times assume a 25 cm² flask; scale volumes by surface area."
                .to_owned(),
        updated: now,
        steps: vec![
            step("Warm reagents", "Media, PBS and trypsin-EDTA to 37 °C. Wipe the hood with 70% ethanol.", 15),
            step("Wash the monolayer", "Aspirate spent medium and rinse once with PBS (2 mL per 25 cm²).", 2),
            step("Detach cells", "Add 1 mL trypsin-EDTA per 25 cm². Incubate at 37 °C until cells round up, usually 3–5 min.", 4),
            step("Neutralise", "Add 2 volumes of complete medium, pipette gently against the surface, collect in a tube.", 2),
            step("Centrifuge", "300 × g for 5 min at room temperature. Aspirate the supernatant without disturbing the pellet.", 5),
            step("Resuspend and seed", "Resuspend in 5 mL medium, split 1:4 into labelled flasks, top up to working volume. Record the passage under Cell culture.", 3),
        ],
        run: None,
    });

    let transfection_protocol = lab.new_id();
    lab.protocols.push(Protocol {
        id: transfection_protocol,
        name: "Lipofectamine 3000 transfection".to_owned(),
        category: "Molecular biology".to_owned(),
        description: "Transient transfection of HEK293T cells in a 6-well format. Scale DNA and reagent volumes with well area.".to_owned(),
        updated: ago(3).and_hms_opt(16, 20, 0).unwrap().and_local_timezone(Local).unwrap(),
        steps: vec![
            step("Seed cells", "4 × 10⁵ HEK293T per well in 2 mL complete DMEM. Incubate overnight to 70–80% confluency.", 10),
            step("Prepare DNA mix", "1.5 µg plasmid + 3 µL P3000 reagent in 125 µL Opti-MEM per well.", 5),
            step("Prepare lipid mix", "4 µL Lipofectamine 3000 in 125 µL Opti-MEM per well.", 5),
            step("Complex", "Combine DNA and lipid mixes, incubate 15 min at room temperature.", 15),
            step("Transfect", "Add 250 µL complex dropwise per well. Swirl gently. Incubate 24–48 h before imaging.", 2),
        ],
        run: None,
    });

    let transformation = lab.new_id();
    lab.protocols.push(Protocol {
        id: transformation,
        name: "Bacterial heat-shock transformation".to_owned(),
        category: "Microbiology".to_owned(),
        description: "Transform 50 µL chemically competent E. coli with 1–100 ng plasmid DNA.".to_owned(),
        updated: ago(11).and_hms_opt(9, 5, 0).unwrap().and_local_timezone(Local).unwrap(),
        steps: vec![
            step("Thaw cells", "Thaw a 50 µL aliquot of competent cells on ice. Do not vortex.", 10),
            step("Add DNA", "Add 1–5 µL plasmid (1–100 ng), flick gently, incubate 30 min on ice.", 30),
            step("Heat shock", "42 °C water bath for 45 s, then 2 min on ice.", 3),
            step("Recover", "Add 950 µL SOC, shake at 37 °C for 1 h.", 60),
            step("Plate", "Plate 100 µL on LB agar with the selecting antibiotic. Incubate overnight at 37 °C.", 5),
        ],
        run: None,
    });

    push_note(&mut lab, Note { id: 0,
        created: now - chrono::Duration::hours(3),
        date: day,
        title: "HEK293T transfection — pEGFP-N1".to_owned(),
        body: "Seeded 4 × 10⁵ cells per well in a 6-well plate (2 mL DMEM + 10% FBS).\n\nAt roughly 70% confluency: 1.5 µg pEGFP-N1 + 3 µL P3000 in 125 µL Opti-MEM; 4 µL Lipofectamine 3000 in 125 µL Opti-MEM. Combined and incubated 15 min.\n\nImaging at 24 h: ~60% GFP-positive, no obvious toxicity. Keep one well for a 48 h timepoint.\n\nNext: quantify with ImageJ, same exposure across wells.".to_owned(),
        tags: "transfection, HEK293T, fluorescence".to_owned(),
        status: NoteStatus::Running,
        experiment: "EXP-024 GFP localisation".to_owned(),
        protocol_id: Some(transfection_protocol),
        attachments: vec![Attachment {
            file: "gfp-24h.png".to_owned(),
            name: "GFP at 24 h".to_owned(),
        }],
    });

    push_note(&mut lab, Note { id: 0,
        created: ago(1).and_hms_opt(17, 10, 0).unwrap().and_local_timezone(Local).unwrap(),
        date: ago(1),
        title: "HeLa passage P14".to_owned(),
        body: "Split 1:4 from a 75 cm² flask at ~80% confluency. Trypsin 0.05% for 4 min; neutralised with 2 volumes DMEM + 10% FBS.\n\nNew flasks: 12 mL medium each. Passage recorded as P14.\n\nObservation: cells looked slightly elongated, medium was not yellow. No contamination visible.".to_owned(),
        tags: "cell culture, HeLa".to_owned(),
        status: NoteStatus::Completed,
        experiment: String::new(),
        protocol_id: Some(passage_protocol),
        attachments: Vec::new(),
    });

    push_note(&mut lab, Note { id: 0,
        created: ago(2).and_hms_opt(11, 30, 0).unwrap().and_local_timezone(Local).unwrap(),
        date: day,
        title: "qPCR primer validation — GAPDH, ACTB".to_owned(),
        body: "Plan: 10-fold dilution series of cDNA (1:10 to 1:10⁵), three technical replicates.\n\nAcceptance criteria: single melt peak, no signal in no-template control, efficiency 90–110%.\n\nPrimers are in Box 2, positions A3 and A5.".to_owned(),
        tags: "qPCR, primers".to_owned(),
        status: NoteStatus::Planned,
        experiment: "EXP-025 expression panel".to_owned(),
        protocol_id: None,
        attachments: Vec::new(),
    });

    push_culture(
        &mut lab,
        Culture {
            id: 0,
            line: "HeLa".to_owned(),
            origin: "Human cervical carcinoma".to_owned(),
            medium: "DMEM, high glucose".to_owned(),
            supplement: "10% FBS, 1% pen-strep".to_owned(),
            passage: 14,
            confluency: 65,
            vessel: "T75 flask".to_owned(),
            incubator: "Incubator 2 · 5% CO₂".to_owned(),
            last_split: ago(3),
            last_feed: ago(1),
            mycoplasma: Some(ago(21)),
            status: CultureStatus::Growing,
            notes: "Mycoplasma negative on the last test. Keep below P20 for imaging experiments."
                .to_owned(),
        },
    );

    push_culture(&mut lab, Culture { id: 0,
        line: "HEK293T".to_owned(),
        origin: "Human embryonic kidney, SV40 large T".to_owned(),
        medium: "DMEM, high glucose".to_owned(),
        supplement: "10% FBS, 1% pen-strep".to_owned(),
        passage: 22,
        confluency: 92,
        vessel: "6-well plate".to_owned(),
        incubator: "Incubator 1 · 5% CO₂".to_owned(),
        last_split: ago(5),
        last_feed: ago(2),
        mycoplasma: Some(ago(30)),
        status: CultureStatus::ReadyToSplit,
        notes: "Used for the pEGFP-N1 transfection. Do not let the monolayer overgrow — detaches easily.".to_owned(),
    });

    push_culture(
        &mut lab,
        Culture {
            id: 0,
            line: "HUVEC".to_owned(),
            origin: "Human umbilical vein endothelial cells".to_owned(),
            medium: "EGM-2".to_owned(),
            supplement: "EGM-2 SingleQuots".to_owned(),
            passage: 4,
            confluency: 40,
            vessel: "T25 flask".to_owned(),
            incubator: "Incubator 2 · 5% CO₂".to_owned(),
            last_split: ago(4),
            last_feed: ago(2),
            mycoplasma: None,
            status: CultureStatus::Growing,
            notes: "Low passage. Coat flasks with 0.1% gelatin. Do not split beyond P8.".to_owned(),
        },
    );

    push_reagent(
        &mut lab,
        Reagent {
            id: 0,
            name: "DMEM, high glucose".to_owned(),
            vendor: "Gibco".to_owned(),
            catalog: "11965092".to_owned(),
            lot: "2456789".to_owned(),
            quantity: 500.0,
            unit: "mL".to_owned(),
            min_quantity: 100.0,
            location: "Cold room · shelf B2".to_owned(),
            expiry: Some(day + chrono::Duration::days(120)),
            notes: "Opened 12 Nov. Store at 4 °C, protect from light.".to_owned(),
            updated: ago(1),
            antibody: None,
        },
    );

    push_reagent(
        &mut lab,
        Reagent {
            id: 0,
            name: "Fetal bovine serum".to_owned(),
            vendor: "Gibco".to_owned(),
            catalog: "10270106".to_owned(),
            lot: "FBS-2411".to_owned(),
            quantity: 45.0,
            unit: "mL".to_owned(),
            min_quantity: 100.0,
            location: "Freezer B · Box 4".to_owned(),
            expiry: Some(day + chrono::Duration::days(180)),
            notes: "Heat-inactivated 30 min at 56 °C. Aliquot to avoid freeze-thaw.".to_owned(),
            updated: ago(6),
            antibody: None,
        },
    );

    push_reagent(
        &mut lab,
        Reagent {
            id: 0,
            name: "Trypsin-EDTA 0.05%".to_owned(),
            vendor: "Gibco".to_owned(),
            catalog: "25300054".to_owned(),
            lot: "TRY-1120".to_owned(),
            quantity: 100.0,
            unit: "mL".to_owned(),
            min_quantity: 20.0,
            location: "Cold room · shelf B3".to_owned(),
            expiry: Some(day + chrono::Duration::days(60)),
            notes: String::new(),
            updated: ago(2),
            antibody: None,
        },
    );

    push_reagent(
        &mut lab,
        Reagent {
            id: 0,
            name: "Lipofectamine 3000".to_owned(),
            vendor: "Invitrogen".to_owned(),
            catalog: "L3000008".to_owned(),
            lot: "LF-2409".to_owned(),
            quantity: 0.3,
            unit: "mL".to_owned(),
            min_quantity: 0.5,
            location: "Fridge · drawer 2".to_owned(),
            expiry: Some(day + chrono::Duration::days(75)),
            notes: "Two more transfections left. Reorder before the end of the month.".to_owned(),
            updated: ago(1),
            antibody: None,
        },
    );

    push_reagent(
        &mut lab,
        Reagent {
            id: 0,
            name: "DAPI 1 mg/mL".to_owned(),
            vendor: "Sigma".to_owned(),
            catalog: "D9542".to_owned(),
            lot: "DAPI-2312".to_owned(),
            quantity: 1.0,
            unit: "mL".to_owned(),
            min_quantity: 0.2,
            location: "Fridge · drawer 1".to_owned(),
            expiry: Some(day + chrono::Duration::days(9)),
            notes: "Aliquot 10 µL, avoid repeated freeze-thaw.".to_owned(),
            updated: ago(12),
            antibody: None,
        },
    );

    push_reagent(
        &mut lab,
        Reagent {
            id: 0,
            name: "Penicillin-streptomycin 100×".to_owned(),
            vendor: "Gibco".to_owned(),
            catalog: "15140122".to_owned(),
            lot: "PS-2410".to_owned(),
            quantity: 100.0,
            unit: "mL".to_owned(),
            min_quantity: 20.0,
            location: "Cold room · shelf A1".to_owned(),
            expiry: Some(day + chrono::Duration::days(45)),
            notes: String::new(),
            updated: ago(9),
            antibody: None,
        },
    );

    push_stock(
        &mut lab,
        Stock {
            id: 0,
            name: "pEGFP-N1".to_owned(),
            kind: StockKind::Plasmid,
            genotype: "EGFP under CMV promoter".to_owned(),
            resistance: "Kanamycin".to_owned(),
            host: "DH5α".to_owned(),
            freezer: "-80 °C freezer A".to_owned(),
            box_name: "Box 3 · plasmids".to_owned(),
            position: "A4".to_owned(),
            stored: ago(140),
            notes: "Midiprep concentration 420 ng/µL. Working aliquot at 4 °C.".to_owned(),
        },
    );

    push_stock(
        &mut lab,
        Stock {
            id: 0,
            name: "BL21(DE3)".to_owned(),
            kind: StockKind::Bacteria,
            genotype: "F– ompT hsdSB(rB– mB–) gal dcm (DE3)".to_owned(),
            resistance: "None".to_owned(),
            host: String::new(),
            freezer: "-80 °C freezer A".to_owned(),
            box_name: "Box 1 · strains".to_owned(),
            position: "C2".to_owned(),
            stored: ago(200),
            notes: "Glycerol stock 20%. Competent cells prepared monthly.".to_owned(),
        },
    );

    push_stock(
        &mut lab,
        Stock {
            id: 0,
            name: "BY4741".to_owned(),
            kind: StockKind::Yeast,
            genotype: "MATa his3Δ1 leu2Δ0 met15Δ0 ura3Δ0".to_owned(),
            resistance: "None".to_owned(),
            host: String::new(),
            freezer: "-80 °C freezer A".to_owned(),
            box_name: "Box 1 · strains".to_owned(),
            position: "D5".to_owned(),
            stored: ago(260),
            notes: String::new(),
        },
    );

    push_stock(
        &mut lab,
        Stock {
            id: 0,
            name: "HeLa working stock".to_owned(),
            kind: StockKind::CellLine,
            genotype: "Cervical carcinoma".to_owned(),
            resistance: String::new(),
            host: String::new(),
            freezer: "-80 °C freezer B".to_owned(),
            box_name: "Box 5 · cell lines".to_owned(),
            position: "A1".to_owned(),
            stored: ago(90),
            notes: "P12, 1 × 10⁶ cells per vial, 10% DMSO, slow freeze.".to_owned(),
        },
    );

    push_timer(
        &mut lab,
        BenchTimer {
            label: "Blocking — 5% milk".to_owned(),
            duration_secs: 3600,
            paused_secs: 3600,
            ends_at: Some(now + chrono::Duration::minutes(34)),
            ..BenchTimer::default()
        },
    );
    push_timer(
        &mut lab,
        BenchTimer {
            label: "Gel run".to_owned(),
            duration_secs: 2100,
            paused_secs: 2100,
            ..BenchTimer::default()
        },
    );

    let note_id = lab.notebook.first().map(|n| n.id);
    let mut plate = Plate {
        id: lab.new_id(),
        name: "siRNA screen 1".to_owned(),
        date: day,
        note_id,
        ..Plate::default()
    };
    for (row, sample) in ["siCtrl", "siGAPDH", "siPLK1"].into_iter().enumerate() {
        for (first_col, condition) in [(0, "24 h"), (3, "48 h")] {
            let row = row as u8;
            plate.assign(
                &rectangle((row, first_col), (row, first_col + 2)),
                &WellEdit {
                    sample: Some(sample.to_owned()),
                    condition: Some(condition.to_owned()),
                    number: true,
                    ..WellEdit::default()
                },
            );
        }
    }
    lab.plates.push(plate);

    let qpcr_note = lab
        .notebook
        .iter()
        .find(|n| n.title.starts_with("qPCR"))
        .map(|n| n.id);
    lab.plates.push(demo_qpcr(lab.next_id, day, qpcr_note));
    lab.next_id += 1;

    let blot = demo_blot(&mut lab, day, note_id);
    lab.blots.push(blot);

    for (line, passage, frozen, location, viability, thawed) in [
        (
            "HeLa",
            12,
            ago(90),
            "LN2 tank · rack 2, box A",
            Some(92.0),
            2,
        ),
        ("HEK293T", 18, ago(30), "LN2 tank · rack 1, box C", None, 0),
    ] {
        let id = lab.new_id();
        let culture_id = lab.cultures.iter().find(|c| c.line == line).map(|c| c.id);
        let mut batch = FreezeBatch {
            id,
            line: line.to_owned(),
            culture_id,
            passage,
            frozen,
            vials: 6,
            location: location.to_owned(),
            viability,
            ..FreezeBatch::default()
        };
        if thawed > 0 {
            batch.thaw(Thaw {
                date: ago(14),
                vials: thawed,
                ..Thaw::default()
            });
        }
        lab.freezes.push(batch);
    }

    let mut next = lab.next_id;
    for protocol in &mut lab.protocols {
        for step in &mut protocol.steps {
            step.id = next;
            next += 1;
        }
    }
    lab.next_id = next;

    lab
}

/// 2 targets (GAPDH is the reference) x control, treated and NTC, in triplicate.
fn demo_qpcr(id: u64, day: chrono::NaiveDate, note_id: Option<u64>) -> Plate {
    let mut plate = Plate {
        id,
        name: "MYC expression qPCR".to_owned(),
        date: day,
        note_id,
        qpcr: Some(Qpcr {
            references: vec!["GAPDH".to_owned()],
            control: "Ctrl".to_owned(),
            efficiencies: vec![
                TargetEfficiency {
                    target: "GAPDH".to_owned(),
                    efficiency: 0.98,
                },
                TargetEfficiency {
                    target: "MYC".to_owned(),
                    efficiency: 1.0,
                },
            ],
            ..Qpcr::default()
        }),
        ..Plate::default()
    };
    for (row, target, ctrl_ct, treated_ct) in [(0u8, "GAPDH", 18.2, 18.4), (1, "MYC", 26.0, 24.1)] {
        for (col, sample, ct) in [
            (0u8, "Ctrl", Some(ctrl_ct)),
            (3, "Treated", Some(treated_ct)),
            (6, "NTC", None),
        ] {
            let cols = rectangle((row, col), (row, col + 2));
            plate.assign(
                &cols,
                &WellEdit {
                    sample: Some(sample.to_owned()),
                    number: true,
                    ..WellEdit::default()
                },
            );
            for well in plate.wells.iter_mut().filter(|w| cols.contains(&w.pos())) {
                well.target = target.to_owned();
                if sample == "NTC" {
                    well.task = WellTask::Ntc;
                } else {
                    let rep = f64::from(well.replicate.unwrap_or(1));
                    well.ct = ct.map(|ct| ct + (rep - 2.0) * 0.1);
                }
            }
        }
    }
    // One outlier replicate, left out of the analysis.
    if let Some(well) = plate.wells.iter_mut().find(|w| w.pos() == (1, 5)) {
        well.ct = Some(27.9);
        well.excluded = true;
    }
    plate
}

fn demo_blot(lab: &mut Lab, day: chrono::NaiveDate, note_id: Option<u64>) -> Blot {
    let mut antibody = |name: &str, catalog: &str, role, target: &str, host: &str, dilution| {
        let conjugate = if role == AntibodyRole::Secondary {
            "HRP"
        } else {
            ""
        };
        push_reagent(
            lab,
            Reagent {
                name: name.to_owned(),
                vendor: "Cell Signaling".to_owned(),
                catalog: catalog.to_owned(),
                quantity: 100.0,
                unit: "µL".to_owned(),
                location: "Fridge · antibodies".to_owned(),
                antibody: Some(Antibody {
                    role,
                    target: target.to_owned(),
                    host: host.to_owned(),
                    conjugate: conjugate.to_owned(),
                    dilution,
                }),
                ..Reagent::default()
            },
        );
        lab.reagents.last().map(|r| r.id)
    };
    let myc = antibody(
        "Anti-c-Myc",
        "13987",
        AntibodyRole::Primary,
        "c-Myc",
        "Rabbit",
        1000.0,
    );
    let gapdh = antibody(
        "Anti-GAPDH",
        "97166",
        AntibodyRole::Primary,
        "GAPDH",
        "Mouse",
        5000.0,
    );
    let anti_rabbit = antibody(
        "Anti-rabbit IgG HRP",
        "7074",
        AntibodyRole::Secondary,
        "Rabbit",
        "Goat",
        3000.0,
    );
    let anti_mouse = antibody(
        "Anti-mouse IgG HRP",
        "7076",
        AntibodyRole::Secondary,
        "Mouse",
        "Horse",
        3000.0,
    );

    let probes = [
        ("c-Myc", 57.0, false, myc, 1000.0, anti_rabbit),
        ("GAPDH", 37.0, true, gapdh, 5000.0, anti_mouse),
    ]
    .map(
        |(target, kda, loading_control, primary, primary_dilution, secondary)| Probe {
            id: lab.new_id(),
            target: target.to_owned(),
            kda,
            loading_control,
            primary,
            primary_dilution,
            secondary,
            secondary_dilution: 3000.0,
            volume_ml: 10.0,
        },
    );
    let lanes = [
        ("Ctrl", "rep 1", [1200.0, 5100.0]),
        ("Ctrl", "rep 2", [1350.0, 5300.0]),
        ("Treated", "rep 1", [4100.0, 5000.0]),
        ("Treated", "rep 2", [3900.0, 4800.0]),
    ]
    .map(|(sample, condition, signals)| Lane {
        sample: sample.to_owned(),
        condition: condition.to_owned(),
        ug_per_ul: 2.0,
        ladder: false,
        signals: probes.iter().map(|p| p.id).zip(signals).collect(),
    });
    Blot {
        id: lab.new_id(),
        name: "c-Myc after treatment".to_owned(),
        date: day,
        note_id,
        control: "Ctrl".to_owned(),
        lanes: lanes.to_vec(),
        probes: probes.to_vec(),
        ..Blot::default()
    }
}

fn step(title: &str, detail: &str, minutes: u32) -> ProtocolStep {
    ProtocolStep {
        id: 0,
        title: title.to_owned(),
        detail: detail.to_owned(),
        minutes,
    }
}

fn push_note(lab: &mut Lab, mut note: Note) {
    note.id = lab.new_id();
    lab.notebook.push(note);
}

fn push_culture(lab: &mut Lab, mut culture: Culture) {
    culture.id = lab.new_id();
    lab.cultures.push(culture);
}

fn push_reagent(lab: &mut Lab, mut reagent: Reagent) {
    reagent.id = lab.new_id();
    lab.reagents.push(reagent);
}

fn push_stock(lab: &mut Lab, mut stock: Stock) {
    stock.id = lab.new_id();
    lab.stocks.push(stock);
}

fn push_timer(lab: &mut Lab, mut timer: BenchTimer) {
    timer.id = lab.new_id();
    lab.timers.push(timer);
}

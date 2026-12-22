//! Well plates.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::format::today;
use crate::lab::Id;

/// How many well group colours `colours` defines.
pub const WELL_COLOURS: u8 = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlateFormat {
    W6,
    W12,
    W24,
    W48,
    #[default]
    W96,
}

impl PlateFormat {
    pub const ALL: [Self; 5] = [Self::W6, Self::W12, Self::W24, Self::W48, Self::W96];

    /// (rows, columns)
    pub fn size(self) -> (u8, u8) {
        match self {
            Self::W6 => (2, 3),
            Self::W12 => (3, 4),
            Self::W24 => (4, 6),
            Self::W48 => (6, 8),
            Self::W96 => (8, 12),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::W6 => "6-well",
            Self::W12 => "12-well",
            Self::W24 => "24-well",
            Self::W48 => "48-well",
            Self::W96 => "96-well",
        }
    }

    pub fn contains(self, (row, col): Pos) -> bool {
        let (rows, cols) = self.size();
        row < rows && col < cols
    }

    /// Every position, row by row.
    pub fn positions(self) -> impl Iterator<Item = Pos> {
        let (rows, cols) = self.size();
        (0..rows).flat_map(move |r| (0..cols).map(move |c| (r, c)))
    }
}

/// Zero-based (row, column).
pub type Pos = (u8, u8);

pub fn row_name(row: u8) -> char {
    char::from(b'A' + row.min(25))
}

pub fn well_name((row, col): Pos) -> String {
    format!("{}{}", row_name(row), u32::from(col) + 1)
}

/// Every position in the rectangle spanned by two corners, in any order.
pub fn rectangle(a: Pos, b: Pos) -> std::collections::BTreeSet<Pos> {
    (a.0.min(b.0)..=a.0.max(b.0))
        .flat_map(|r| (a.1.min(b.1)..=a.1.max(b.1)).map(move |c| (r, c)))
        .collect()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Well {
    pub row: u8,
    pub col: u8,
    pub sample: String,
    pub condition: String,
    pub replicate: Option<u32>,
    pub colour: u8,
}

impl Well {
    pub fn pos(&self) -> Pos {
        (self.row, self.col)
    }

    fn is_blank(&self) -> bool {
        self.sample.trim().is_empty()
            && self.condition.trim().is_empty()
            && self.replicate.is_none()
    }

    /// "siCtrl, 24 h, replicate 1", or "empty".
    pub fn describe(&self) -> String {
        let mut parts: Vec<String> = [&self.sample, &self.condition]
            .into_iter()
            .filter(|s| !s.trim().is_empty())
            .cloned()
            .collect();
        if let Some(n) = self.replicate {
            parts.push(format!("replicate {n}"));
        }
        if parts.is_empty() {
            "empty".to_owned()
        } else {
            parts.join(", ")
        }
    }
}

/// The fields one "apply" writes; `None` leaves a well's value alone.
#[derive(Default)]
pub struct WellEdit {
    pub sample: Option<String>,
    pub condition: Option<String>,
    pub replicate: Option<Option<u32>>,
    pub colour: Option<u8>,
    /// Replaces `replicate` with 1..n in row-major order.
    pub number: bool,
}

/// One legend row: a distinct (sample, condition, colour) and its wells.
pub struct Group<'a> {
    pub sample: &'a str,
    pub condition: &'a str,
    pub colour: u8,
    pub wells: Vec<Pos>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Plate {
    pub id: Id,
    pub name: String,
    pub format: PlateFormat,
    pub date: NaiveDate,
    pub note_id: Option<Id>,
    pub notes: String,
    /// Only assigned wells, unique by position, row-major.
    pub wells: Vec<Well>,
}

impl Default for Plate {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            format: PlateFormat::default(),
            date: today(),
            note_id: None,
            notes: String::new(),
            wells: Vec::new(),
        }
    }
}

impl Plate {
    pub fn display_name(&self) -> &str {
        if self.name.trim().is_empty() {
            "Untitled plate"
        } else {
            &self.name
        }
    }

    pub fn well(&self, pos: Pos) -> Option<&Well> {
        self.wells.iter().find(|w| w.pos() == pos)
    }

    /// Whether every assigned well exists in `format`.
    pub fn fits(&self, format: PlateFormat) -> bool {
        self.wells.iter().all(|w| format.contains(w.pos()))
    }

    /// The colour a (sample, condition) pair already has, or the first unused one.
    fn colour_for(&self, sample: &str, condition: &str) -> u8 {
        if let Some(well) = self
            .wells
            .iter()
            .find(|w| w.sample == sample && w.condition == condition)
        {
            return well.colour % WELL_COLOURS;
        }
        (0..WELL_COLOURS)
            .find(|c| self.wells.iter().all(|w| w.colour % WELL_COLOURS != *c))
            // All taken: cycle, so neighbouring new groups still differ.
            .unwrap_or_else(|| (self.legend().len() % usize::from(WELL_COLOURS)) as u8)
    }

    pub fn assign(&mut self, targets: &std::collections::BTreeSet<Pos>, edit: &WellEdit) {
        let mut recolour = Vec::new();
        // A `BTreeSet` of (row, column) iterates row-major, which numbering needs.
        for (index, &pos) in targets.iter().enumerate() {
            let old = self
                .wells
                .iter()
                .position(|w| w.pos() == pos)
                .map(|i| self.wells.remove(i));
            let mut well = old.clone().unwrap_or(Well {
                row: pos.0,
                col: pos.1,
                ..Well::default()
            });
            if let Some(sample) = &edit.sample {
                well.sample = sample.trim().to_owned();
            }
            if let Some(condition) = &edit.condition {
                well.condition = condition.trim().to_owned();
            }
            if let Some(replicate) = edit.replicate {
                well.replicate = replicate;
            }
            if edit.number {
                well.replicate = Some(index as u32 + 1);
            }
            if well.is_blank() {
                continue;
            }
            let same_pair =
                old.is_some_and(|o| o.sample == well.sample && o.condition == well.condition);
            match edit.colour {
                Some(colour) => well.colour = colour % WELL_COLOURS,
                None if !same_pair => {
                    recolour.push(well);
                    continue;
                }
                None => {}
            }
            self.wells.push(well);
        }
        // After the wells that keep their colour, so theirs count as taken.
        for mut well in recolour {
            well.colour = self.colour_for(&well.sample, &well.condition);
            self.wells.push(well);
        }
        self.wells.sort_by_key(Well::pos);
    }

    pub fn clear(&mut self, targets: &std::collections::BTreeSet<Pos>) {
        self.wells.retain(|w| !targets.contains(&w.pos()));
    }

    /// Groups of the drawable wells, in first-well order.
    pub fn legend(&self) -> Vec<Group<'_>> {
        let mut groups: Vec<Group<'_>> = Vec::new();
        for well in self.wells.iter().filter(|w| self.format.contains(w.pos())) {
            let colour = well.colour % WELL_COLOURS;
            match groups.iter_mut().find(|g| {
                g.colour == colour && g.sample == well.sample && g.condition == well.condition
            }) {
                Some(group) => group.wells.push(well.pos()),
                None => groups.push(Group {
                    sample: &well.sample,
                    condition: &well.condition,
                    colour,
                    wells: vec![well.pos()],
                }),
            }
        }
        groups
    }

    pub fn duplicate(&self, id: Id) -> Self {
        Self {
            id,
            name: format!("{} (copy)", self.display_name()),
            date: today(),
            note_id: None,
            ..self.clone()
        }
    }

    /// Header plus one row per well of the format, assigned or not.
    fn table(&self) -> Vec<[String; 6]> {
        let header = ["Well", "Row", "Column", "Sample", "Condition", "Replicate"];
        std::iter::once(header.map(str::to_owned))
            .chain(self.format.positions().map(|pos| {
                let well = self.well(pos);
                [
                    well_name(pos),
                    row_name(pos.0).to_string(),
                    (u32::from(pos.1) + 1).to_string(),
                    well.map(|w| w.sample.clone()).unwrap_or_default(),
                    well.map(|w| w.condition.clone()).unwrap_or_default(),
                    well.and_then(|w| w.replicate)
                        .map(|n| n.to_string())
                        .unwrap_or_default(),
                ]
            }))
            .collect()
    }

    pub fn to_tsv(&self) -> String {
        let cell = |v: &String| v.replace(['\t', '\n', '\r'], " ");
        self.table()
            .iter()
            .map(|row| row.iter().map(cell).collect::<Vec<_>>().join("\t") + "\n")
            .collect()
    }

    /// RFC 4180 quoting.
    pub fn to_csv(&self) -> String {
        let cell = |v: &String| {
            if v.contains([',', '"', '\n', '\r']) {
                format!("\"{}\"", v.replace('"', "\"\""))
            } else {
                v.clone()
            }
        };
        self.table()
            .iter()
            .map(|row| row.iter().map(cell).collect::<Vec<_>>().join(",") + "\r\n")
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_edit(sample: &str) -> WellEdit {
        WellEdit {
            sample: Some(sample.to_owned()),
            ..WellEdit::default()
        }
    }

    #[test]
    fn wells_are_named_by_row_letter_and_column_number() {
        assert_eq!(well_name((0, 0)), "A1");
        assert_eq!(well_name((7, 11)), "H12");
    }

    #[test]
    fn a_rectangle_is_the_same_from_any_corner() {
        let expected: Vec<Pos> = vec![(1, 2), (1, 3), (2, 2), (2, 3)];
        for (a, b) in [
            ((1, 2), (2, 3)),
            ((2, 3), (1, 2)),
            ((1, 3), (2, 2)),
            ((2, 2), (1, 3)),
        ] {
            assert!(rectangle(a, b).into_iter().eq(expected.clone()));
        }
    }

    #[test]
    fn a_partial_apply_leaves_other_fields_alone() {
        let mut plate = Plate::default();
        let wells = rectangle((0, 0), (0, 1));
        plate.assign(&wells, &sample_edit("siCtrl"));
        plate.assign(
            &wells,
            &WellEdit {
                condition: Some("24 h".to_owned()),
                ..WellEdit::default()
            },
        );
        let well = plate.well((0, 1)).unwrap();
        assert_eq!(
            (well.sample.as_str(), well.condition.as_str()),
            ("siCtrl", "24 h")
        );
    }

    #[test]
    fn replicates_are_numbered_row_by_row() {
        let mut plate = Plate::default();
        plate.assign(
            &rectangle((0, 0), (1, 1)),
            &WellEdit {
                number: true,
                ..WellEdit::default()
            },
        );
        let numbers: Vec<_> = plate.wells.iter().map(|w| w.replicate.unwrap()).collect();
        assert_eq!(numbers, [1, 2, 3, 4]);
    }

    #[test]
    fn a_new_pair_takes_an_unused_colour_and_a_known_one_reuses_it() {
        let mut plate = Plate::default();
        plate.assign(&rectangle((0, 0), (0, 0)), &sample_edit("a"));
        plate.assign(&rectangle((0, 1), (0, 1)), &sample_edit("b"));
        plate.assign(&rectangle((0, 2), (0, 2)), &sample_edit("a"));
        let colours: Vec<_> = plate.wells.iter().map(|w| w.colour).collect();
        assert_eq!(colours, [0, 1, 0]);
        assert_eq!(plate.legend().len(), 2);
    }

    #[test]
    fn emptying_every_field_unassigns_the_well() {
        let mut plate = Plate::default();
        let wells = rectangle((0, 0), (0, 0));
        plate.assign(&wells, &sample_edit("a"));
        plate.assign(&wells, &sample_edit(""));
        assert!(plate.wells.is_empty());
    }

    #[test]
    fn export_quotes_csv_and_flattens_tsv() {
        let mut plate = Plate::default();
        plate.assign(&rectangle((0, 0), (0, 0)), &sample_edit("a,\"b\""));
        plate.wells[0].condition = "x\ty\nz".to_owned();
        let csv = plate.to_csv();
        assert!(csv.contains("A1,A,1,\"a,\"\"b\"\"\",\"x\ty\nz\","), "{csv}");
        let tsv = plate.to_tsv();
        assert!(tsv.contains("A1\tA\t1\ta,\"b\"\tx y z\t"), "{tsv}");
        assert_eq!(tsv.lines().count(), 97);
    }

    #[test]
    fn a_duplicate_is_a_fresh_unlinked_copy() {
        let mut plate = Plate {
            id: 1,
            name: "Screen".to_owned(),
            note_id: Some(5),
            date: today() - chrono::Duration::days(3),
            ..Plate::default()
        };
        plate.assign(&rectangle((0, 0), (0, 1)), &sample_edit("a"));
        let copy = plate.duplicate(2);
        assert_eq!((copy.id, copy.name.as_str()), (2, "Screen (copy)"));
        assert_eq!((copy.date, copy.note_id), (today(), None));
        assert_eq!(copy.wells, plate.wells);
    }

    #[test]
    fn a_format_that_would_drop_wells_does_not_fit() {
        let mut plate = Plate::default();
        plate.assign(&rectangle((7, 11), (7, 11)), &sample_edit("a"));
        assert!(!plate.fits(PlateFormat::W48));
        assert!(plate.fits(PlateFormat::W96));
    }
}

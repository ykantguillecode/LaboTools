//! Domain model. Everything here is persisted as JSON in one lab file.

use chrono::{DateTime, Datelike, Local, NaiveDate};
use serde::{Deserialize, Serialize};

pub type Id = u64;

/// Highest lab file schema this build can read and write.
/// 2 added plates and freeze batches: builds that only know 1 would drop them on
/// their next save, so they have to refuse the file.
pub const SCHEMA: u32 = 2;

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Follow system",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeChoice,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::System,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Lab {
    pub schema: u32,
    pub name: String,
    pub notebook: Vec<Note>,
    pub protocols: Vec<Protocol>,
    pub cultures: Vec<Culture>,
    pub reagents: Vec<Reagent>,
    pub stocks: Vec<Stock>,
    pub timers: Vec<BenchTimer>,
    pub plates: Vec<Plate>,
    pub freezes: Vec<FreezeBatch>,
    pub next_id: Id,
    pub settings: Settings,
}

impl Default for Lab {
    fn default() -> Self {
        Self {
            schema: SCHEMA,
            name: "My lab".to_owned(),
            notebook: Vec::new(),
            protocols: Vec::new(),
            cultures: Vec::new(),
            reagents: Vec::new(),
            stocks: Vec::new(),
            timers: Vec::new(),
            plates: Vec::new(),
            freezes: Vec::new(),
            next_id: 1,
            settings: Settings::default(),
        }
    }
}

impl Lab {
    pub fn new_id(&mut self) -> Id {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    pub fn display_name(&self) -> &str {
        if self.name.trim().is_empty() {
            "My lab"
        } else {
            &self.name
        }
    }

    pub fn is_empty(&self) -> bool {
        self.notebook.is_empty()
            && self.protocols.is_empty()
            && self.cultures.is_empty()
            && self.reagents.is_empty()
            && self.stocks.is_empty()
            && self.plates.is_empty()
            && self.freezes.is_empty()
    }

    /// Removes a notebook entry and the links that pointed at it.
    pub fn delete_note(&mut self, id: Id) {
        self.notebook.retain(|n| n.id != id);
        for plate in &mut self.plates {
            if plate.note_id == Some(id) {
                plate.note_id = None;
            }
        }
    }

    /// Removes a culture. Its frozen vials are physical, so the batches stay.
    pub fn delete_culture(&mut self, id: Id) {
        self.cultures.retain(|c| c.id != id);
        for batch in &mut self.freezes {
            if batch.culture_id == Some(id) {
                batch.culture_id = None;
            }
        }
    }

    pub fn needs_passage(&self) -> usize {
        self.cultures.iter().filter(|c| c.needs_passage()).count()
    }

    pub fn low_stock(&self) -> usize {
        self.reagents.iter().filter(|r| r.is_low()).count()
    }

    pub fn expiring_soon(&self) -> usize {
        self.reagents
            .iter()
            .filter(|r| r.expires_within(30) && !r.is_expired())
            .count()
    }

    pub fn expired(&self) -> usize {
        self.reagents.iter().filter(|r| r.is_expired()).count()
    }

    pub fn running_protocols(&self) -> usize {
        self.protocols.iter().filter(|p| p.run.is_some()).count()
    }

    pub fn protocol_name(&self, id: Id) -> Option<&str> {
        self.protocols
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.as_str())
    }
}

// ---------------------------------------------------------------------------
// Notebook

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub id: Id,
    pub created: DateTime<Local>,
    pub date: NaiveDate,
    pub title: String,
    pub body: String,
    pub tags: String,
    pub status: NoteStatus,
    pub experiment: String,
    pub protocol_id: Option<Id>,
}

impl Default for Note {
    fn default() -> Self {
        Self {
            id: 0,
            created: Local::now(),
            date: today(),
            title: String::new(),
            body: String::new(),
            tags: String::new(),
            status: NoteStatus::Completed,
            experiment: String::new(),
            protocol_id: None,
        }
    }
}

impl Note {
    pub fn display_title(&self) -> &str {
        if self.title.trim().is_empty() {
            "Untitled entry"
        } else {
            &self.title
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteStatus {
    Planned,
    Running,
    #[default]
    Completed,
    Abandoned,
}

impl NoteStatus {
    pub const ALL: [Self; 4] = [
        Self::Planned,
        Self::Running,
        Self::Completed,
        Self::Abandoned,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Planned => "Planned",
            Self::Running => "Running",
            Self::Completed => "Completed",
            Self::Abandoned => "Abandoned",
        }
    }
}

// ---------------------------------------------------------------------------
// Protocols

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Protocol {
    pub id: Id,
    pub name: String,
    pub category: String,
    pub description: String,
    pub updated: DateTime<Local>,
    pub steps: Vec<ProtocolStep>,
    pub run: Option<Run>,
}

impl Default for Protocol {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            category: String::new(),
            description: String::new(),
            updated: Local::now(),
            steps: Vec::new(),
            run: None,
        }
    }
}

impl Protocol {
    pub fn display_name(&self) -> &str {
        if self.name.trim().is_empty() {
            "Untitled protocol"
        } else {
            &self.name
        }
    }

    pub fn total_minutes(&self) -> u32 {
        self.steps.iter().map(|s| s.minutes).sum()
    }

    pub fn current_step(&self) -> Option<&ProtocolStep> {
        let run = self.run.as_ref()?;
        self.steps.get(run.step)
    }

    pub fn start_run(&mut self, now: DateTime<Local>) {
        self.run = Some(Run {
            step: 0,
            started: now,
            step_started: now,
            done: vec![false; self.steps.len()],
            finished: now,
        });
    }

    pub fn advance_run(&mut self, now: DateTime<Local>) {
        if let Some(run) = &mut self.run {
            if let Some(done) = run.done.get_mut(run.step) {
                *done = true;
            }
            run.step = run.step.saturating_add(1);
            run.step_started = now;
            run.finished = now;
            if run.step >= self.steps.len() {
                self.run = None;
            }
        }
    }

    pub fn add_step(&mut self, step: ProtocolStep) {
        self.steps.push(step);
        if let Some(run) = &mut self.run {
            run.done.resize(self.steps.len(), false);
        }
    }

    /// Keeps a run in progress pointing at the same step, or at the one that
    /// took the removed step's place.
    pub fn remove_step(&mut self, index: usize) {
        if index >= self.steps.len() {
            return;
        }
        self.steps.remove(index);
        let Some(run) = &mut self.run else { return };
        run.done.resize(self.steps.len() + 1, false);
        run.done.remove(index);
        if index < run.step {
            run.step -= 1;
        }
        if run.step >= self.steps.len() {
            self.run = None;
        }
    }

    pub fn elapsed_secs(&self, now: DateTime<Local>) -> i64 {
        self.run
            .as_ref()
            .map(|r| (now - r.started).num_seconds().max(0))
            .unwrap_or(0)
    }

    pub fn step_elapsed_secs(&self, now: DateTime<Local>) -> i64 {
        self.run
            .as_ref()
            .map(|r| (now - r.step_started).num_seconds().max(0))
            .unwrap_or(0)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProtocolStep {
    pub id: Id,
    pub title: String,
    pub detail: String,
    pub minutes: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Run {
    pub step: usize,
    pub started: DateTime<Local>,
    pub step_started: DateTime<Local>,
    pub done: Vec<bool>,
    pub finished: DateTime<Local>,
}

impl Default for Run {
    fn default() -> Self {
        Self {
            step: 0,
            started: Local::now(),
            step_started: Local::now(),
            done: Vec::new(),
            finished: Local::now(),
        }
    }
}

// ---------------------------------------------------------------------------
// Cell culture

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Culture {
    pub id: Id,
    pub line: String,
    pub origin: String,
    pub medium: String,
    pub supplement: String,
    pub passage: u32,
    pub confluency: u8,
    pub vessel: String,
    pub incubator: String,
    pub last_split: NaiveDate,
    pub last_feed: NaiveDate,
    pub mycoplasma: Option<NaiveDate>,
    pub status: CultureStatus,
    pub notes: String,
}

impl Default for Culture {
    fn default() -> Self {
        Self {
            id: 0,
            line: String::new(),
            origin: String::new(),
            medium: String::new(),
            supplement: String::new(),
            passage: 0,
            confluency: 0,
            vessel: String::new(),
            incubator: String::new(),
            last_split: today(),
            last_feed: today(),
            mycoplasma: None,
            status: CultureStatus::Growing,
            notes: String::new(),
        }
    }
}

impl Culture {
    pub fn display_name(&self) -> &str {
        if self.line.trim().is_empty() {
            "New cell line"
        } else {
            &self.line
        }
    }

    pub fn needs_passage(&self) -> bool {
        if matches!(
            self.status,
            CultureStatus::Frozen | CultureStatus::Contaminated
        ) {
            return false;
        }
        self.status == CultureStatus::ReadyToSplit || self.confluency >= 85
    }

    pub fn feed_age_days(&self) -> i64 {
        (today() - self.last_feed).num_days()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CultureStatus {
    #[default]
    Growing,
    ReadyToSplit,
    Starved,
    Frozen,
    Contaminated,
}

impl CultureStatus {
    pub const ALL: [Self; 5] = [
        Self::Growing,
        Self::ReadyToSplit,
        Self::Starved,
        Self::Frozen,
        Self::Contaminated,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Growing => "Growing",
            Self::ReadyToSplit => "Ready to split",
            Self::Starved => "Starved",
            Self::Frozen => "Frozen",
            Self::Contaminated => "Contaminated",
        }
    }
}

// ---------------------------------------------------------------------------
// Reagents

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Reagent {
    pub id: Id,
    pub name: String,
    pub vendor: String,
    pub catalog: String,
    pub lot: String,
    pub quantity: f32,
    pub unit: String,
    pub min_quantity: f32,
    pub location: String,
    pub expiry: Option<NaiveDate>,
    pub notes: String,
    pub updated: NaiveDate,
}

impl Default for Reagent {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            vendor: String::new(),
            catalog: String::new(),
            lot: String::new(),
            quantity: 0.0,
            unit: "mL".to_owned(),
            min_quantity: 0.0,
            location: String::new(),
            expiry: None,
            notes: String::new(),
            updated: today(),
        }
    }
}

impl Reagent {
    pub fn display_name(&self) -> &str {
        if self.name.trim().is_empty() {
            "New reagent"
        } else {
            &self.name
        }
    }

    pub fn is_low(&self) -> bool {
        self.min_quantity > 0.0 && self.quantity <= self.min_quantity
    }

    pub fn days_to_expiry(&self) -> Option<i64> {
        self.expiry.map(|d| (d - today()).num_days())
    }

    pub fn is_expired(&self) -> bool {
        self.days_to_expiry().is_some_and(|d| d < 0)
    }

    pub fn expires_within(&self, days: i64) -> bool {
        self.days_to_expiry().is_some_and(|d| d <= days)
    }
}

// ---------------------------------------------------------------------------
// Strains and freezer stocks

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Stock {
    pub id: Id,
    pub name: String,
    pub kind: StockKind,
    pub genotype: String,
    pub resistance: String,
    pub host: String,
    pub freezer: String,
    pub box_name: String,
    pub position: String,
    pub stored: NaiveDate,
    pub notes: String,
}

impl Default for Stock {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            kind: StockKind::Plasmid,
            genotype: String::new(),
            resistance: String::new(),
            host: String::new(),
            freezer: String::new(),
            box_name: String::new(),
            position: String::new(),
            stored: today(),
            notes: String::new(),
        }
    }
}

impl Stock {
    pub fn display_name(&self) -> &str {
        if self.name.trim().is_empty() {
            "New stock"
        } else {
            &self.name
        }
    }

    pub fn location(&self) -> String {
        [
            self.freezer.as_str(),
            self.box_name.as_str(),
            self.position.as_str(),
        ]
        .iter()
        .filter(|s| !s.trim().is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" · ")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StockKind {
    #[default]
    Plasmid,
    Bacteria,
    Yeast,
    CellLine,
    Virus,
}

impl StockKind {
    pub const ALL: [Self; 5] = [
        Self::Plasmid,
        Self::Bacteria,
        Self::Yeast,
        Self::CellLine,
        Self::Virus,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Plasmid => "Plasmid",
            Self::Bacteria => "Bacterial strain",
            Self::Yeast => "Yeast strain",
            Self::CellLine => "Cell line",
            Self::Virus => "Virus",
        }
    }
}

// ---------------------------------------------------------------------------
// Bench timers

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BenchTimer {
    pub id: Id,
    pub label: String,
    pub duration_secs: u32,
    pub ends_at: Option<DateTime<Local>>,
    pub paused_secs: u32,
    pub done: bool,
    pub acknowledged: bool,
}

impl Default for BenchTimer {
    fn default() -> Self {
        Self {
            id: 0,
            label: String::new(),
            duration_secs: 300,
            ends_at: None,
            paused_secs: 300,
            done: false,
            acknowledged: false,
        }
    }
}

impl BenchTimer {
    pub fn display_label(&self) -> &str {
        if self.label.trim().is_empty() {
            "Timer"
        } else {
            &self.label
        }
    }

    pub fn is_running(&self) -> bool {
        self.ends_at.is_some()
    }

    pub fn remaining_secs(&self, now: DateTime<Local>) -> i64 {
        if self.done {
            return 0;
        }
        if let Some(end) = self.ends_at {
            (end - now).num_seconds().max(0)
        } else {
            self.paused_secs as i64
        }
    }

    pub fn start(&mut self, now: DateTime<Local>) {
        if self.done {
            self.reset();
        }
        let remaining = if self.paused_secs == 0 {
            self.duration_secs
        } else {
            self.paused_secs
        };
        self.paused_secs = remaining;
        self.ends_at = Some(now + chrono::Duration::seconds(remaining as i64));
        self.acknowledged = false;
    }

    pub fn pause(&mut self, now: DateTime<Local>) {
        if let Some(end) = self.ends_at.take() {
            self.paused_secs = (end - now).num_seconds().max(0) as u32;
        }
    }

    pub fn reset(&mut self) {
        self.ends_at = None;
        self.paused_secs = self.duration_secs;
        self.done = false;
        self.acknowledged = false;
    }

    pub fn tick(&mut self, now: DateTime<Local>) -> bool {
        if let Some(end) = self.ends_at
            && now >= end
        {
            self.ends_at = None;
            self.paused_secs = 0;
            self.done = true;
            return true;
        }
        false
    }

    /// Extends the countdown, capped at 24 h in total.
    pub fn add_seconds(&mut self, secs: u32) {
        let longest = self.duration_secs.saturating_add(secs).min(24 * 3600);
        let added = longest.saturating_sub(self.duration_secs);
        self.duration_secs += added;
        if let Some(end) = self.ends_at {
            self.ends_at = Some(end + chrono::Duration::seconds(added.into()));
        } else if !self.done {
            self.paused_secs = self.paused_secs.saturating_add(added);
        }
    }
}

// ---------------------------------------------------------------------------
// Well plates

/// How many well group colours the theme defines.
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

// ---------------------------------------------------------------------------
// Frozen vials

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct FreezeBatch {
    pub id: Id,
    pub line: String,
    pub culture_id: Option<Id>,
    pub passage: u32,
    pub frozen: NaiveDate,
    pub vials: u32,
    pub location: String,
    /// Percent, or `None` when not measured.
    pub viability: Option<f32>,
    pub notes: String,
    pub thaws: Vec<Thaw>,
}

impl Default for FreezeBatch {
    fn default() -> Self {
        Self {
            id: 0,
            line: String::new(),
            culture_id: None,
            passage: 0,
            frozen: today(),
            vials: 0,
            location: String::new(),
            viability: None,
            notes: String::new(),
            thaws: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Thaw {
    pub date: NaiveDate,
    pub vials: u32,
    pub viability: Option<f32>,
    pub note: String,
}

impl Default for Thaw {
    fn default() -> Self {
        Self {
            date: today(),
            vials: 1,
            viability: None,
            note: String::new(),
        }
    }
}

impl FreezeBatch {
    pub fn thawed(&self) -> u32 {
        self.thaws
            .iter()
            .fold(0, |sum, t| sum.saturating_add(t.vials))
    }

    pub fn remaining(&self) -> u32 {
        self.vials.saturating_sub(self.thawed())
    }

    /// Refuses a thaw of nothing or of more vials than are left.
    pub fn thaw(&mut self, thaw: Thaw) -> bool {
        let ok = thaw.vials > 0 && thaw.vials <= self.remaining();
        if ok {
            self.thaws.push(thaw);
        }
        ok
    }

    /// The total cannot drop below what has already been thawed.
    // The freezer log screen (not built yet) is its caller.
    #[cfg_attr(not(test), expect(dead_code))]
    pub fn set_vials(&mut self, vials: u32) {
        self.vials = vials.max(self.thawed());
    }
}

// ---------------------------------------------------------------------------
// Formatting helpers

/// A stock quantity with up to two decimals and no trailing zeros.
pub fn format_quantity(value: f32) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

pub fn format_date(date: NaiveDate) -> String {
    date.format("%d %b %Y").to_string()
}

pub fn short_date(date: NaiveDate) -> String {
    date.format("%d %b").to_string()
}

pub fn format_time(dt: DateTime<Local>) -> String {
    dt.format("%H:%M").to_string()
}

pub fn relative_days(date: NaiveDate) -> String {
    let days = (date - today()).num_days();
    match days {
        0 => "today".to_owned(),
        1 => "tomorrow".to_owned(),
        -1 => "yesterday".to_owned(),
        d if d > 1 => format!("in {d} days"),
        d => format!("{} days ago", -d),
    }
}

pub fn format_duration(secs: i64) -> String {
    let secs = secs.max(0);
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

pub fn weekday_name(date: NaiveDate) -> &'static str {
    match date.weekday() {
        chrono::Weekday::Mon => "Monday",
        chrono::Weekday::Tue => "Tuesday",
        chrono::Weekday::Wed => "Wednesday",
        chrono::Weekday::Thu => "Thursday",
        chrono::Weekday::Fri => "Friday",
        chrono::Weekday::Sat => "Saturday",
        chrono::Weekday::Sun => "Sunday",
    }
}

// ---------------------------------------------------------------------------
// Example lab

impl Lab {
    pub fn demo() -> Self {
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

        let _transformation = lab.new_id();
        lab.protocols.push(Protocol {
            id: _transformation,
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
                notes:
                    "Mycoplasma negative on the last test. Keep below P20 for imaging experiments."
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
                notes: "Low passage. Coat flasks with 0.1% gelatin. Do not split beyond P8."
                    .to_owned(),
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
                notes: "Two more transfections left. Reorder before the end of the month."
                    .to_owned(),
                updated: ago(1),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn paused_timer() -> BenchTimer {
        BenchTimer {
            duration_secs: 300,
            paused_secs: 120,
            ..BenchTimer::default()
        }
    }

    #[test]
    fn extending_a_paused_timer_adds_the_minute_once() {
        let mut timer = paused_timer();
        timer.add_seconds(60);
        assert_eq!((timer.paused_secs, timer.duration_secs), (180, 360));
    }

    #[test]
    fn extending_a_running_timer_moves_its_end() {
        let mut timer = paused_timer();
        let now = Local::now();
        timer.start(now);
        let end = timer.ends_at.unwrap();
        timer.add_seconds(60);
        assert_eq!((timer.ends_at.unwrap() - end).num_seconds(), 60);
    }

    #[test]
    fn a_timer_stops_extending_at_24_hours() {
        let mut timer = paused_timer();
        timer.duration_secs = 24 * 3600 - 10;
        timer.add_seconds(60);
        assert_eq!((timer.paused_secs, timer.duration_secs), (130, 24 * 3600));
    }

    /// Three steps (ids 1, 2, 3), running on the second.
    fn running() -> Protocol {
        let mut protocol = Protocol::default();
        for id in 1..=3 {
            protocol.add_step(ProtocolStep {
                id,
                ..ProtocolStep::default()
            });
        }
        protocol.start_run(Local::now());
        protocol.advance_run(Local::now());
        protocol
    }

    fn state(protocol: &Protocol) -> (u64, Vec<bool>) {
        let done = protocol.run.as_ref().unwrap().done.clone();
        (protocol.current_step().unwrap().id, done)
    }

    #[test]
    fn removing_a_step_keeps_the_run_aligned() {
        for (index, current, done) in [
            (0, 2, vec![false, false]),
            (1, 3, vec![true, false]),
            (2, 2, vec![true, false]),
        ] {
            let mut protocol = running();
            protocol.remove_step(index);
            assert_eq!(state(&protocol), (current, done), "removed {index}");
        }
    }

    #[test]
    fn removing_the_last_remaining_step_ends_the_run() {
        let mut protocol = running();
        protocol.advance_run(Local::now());
        protocol.remove_step(2);
        assert!(protocol.run.is_none());
    }

    #[test]
    fn a_step_added_mid_run_is_completed_like_the_others() {
        let mut protocol = running();
        protocol.add_step(ProtocolStep {
            id: 4,
            ..ProtocolStep::default()
        });
        assert_eq!(state(&protocol), (2, vec![true, false, false, false]));
        protocol.advance_run(Local::now());
        protocol.advance_run(Local::now());
        assert_eq!(state(&protocol), (4, vec![true, true, true, false]));
        protocol.advance_run(Local::now());
        assert!(protocol.run.is_none());
    }

    #[test]
    fn quantities_keep_small_values() {
        for (value, text) in [(0.04, "0.04"), (0.25, "0.25"), (45.0, "45"), (0.3, "0.3")] {
            assert_eq!(format_quantity(value), text);
        }
    }

    #[test]
    fn expired_reagents_do_not_count_as_expiring() {
        let mut lab = Lab::default();
        for days in [-1, 5] {
            lab.reagents.push(Reagent {
                expiry: Some(today() + chrono::Duration::days(days)),
                ..Reagent::default()
            });
        }
        assert_eq!((lab.expiring_soon(), lab.expired()), (1, 1));
    }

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

    #[test]
    fn vials_cannot_be_overdrawn() {
        let mut batch = FreezeBatch {
            vials: 3,
            ..FreezeBatch::default()
        };
        let take = |vials| Thaw {
            vials,
            ..Thaw::default()
        };
        assert!(batch.thaw(take(2)));
        assert!(!batch.thaw(take(2)));
        assert!(!batch.thaw(take(0)));
        assert_eq!(batch.remaining(), 1);
        batch.set_vials(1);
        assert_eq!((batch.vials, batch.remaining()), (2, 0));
    }

    #[test]
    fn deleting_records_unlinks_but_keeps_plates_and_batches() {
        let mut lab = Lab::demo();
        let note = lab.plates[0].note_id.unwrap();
        let culture = lab.freezes[0].culture_id.unwrap();
        lab.delete_note(note);
        lab.delete_culture(culture);
        assert_eq!(
            (lab.plates[0].note_id, lab.freezes[0].culture_id),
            (None, None)
        );
        assert_eq!(lab.freezes.len(), 2);
    }
}

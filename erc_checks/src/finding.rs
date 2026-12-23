//! [`Finding`]: one type for what every check reports, and [`NotRun`] for a check that could not run.

use crate::ctx::Ctx;
use crate::meta::{CheckMeta, Severity};
use crate::project_file::waiver::FindingWaiver;
use erc_model::{Board, Provenance, Subject, natural_cmp};
use serde::{Deserialize, Serialize};
use std::fmt;

/// How sure a finding is
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    /// Every fact it rests on comes from the design or a stated source
    Certain,
    /// It rests on an assumed fact (a default, a designator prefix) or a reconstructed one (a PDF property bound to
    /// its part by position, nets traced from a drawing): the facts name the assumption
    Estimate,
    /// Not a rule: a list for a human or an LLM to judge, never counted as an error
    Candidate,
}

/// What a finding is about, with its display name
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SubjectRef {
    pub subject: Subject,
    /// `part`, `pin`, `net`, `sheet`, `label`, `pad`, `board`, or `item` for a thing drawn on the sheet that has no
    /// id of its own (`R1 Value`, `wire of SDA`): then `subject` is its sheet
    pub kind: String,
    /// `R1`, `R1.2`, `/I2C/SDA`, `/MCU/`
    pub name: String,
}

impl fmt::Display for SubjectRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.kind, self.name)
    }
}

/// A fact a finding rests on, with its source (`SCL pull-up = 10 kΩ`, from the schematic)
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindingFact {
    pub name: String,
    pub value: String,
    pub source: Provenance,
}

/// Where to look in the design files
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Location {
    /// The file, relative to the project directory
    pub file: String,
    /// What is there (`symbol R1`, `label SDA`)
    pub what: String,
    /// The line in the file, when the importer knows it (a KiCad symbol)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    /// Position in millimetres, when known
    pub at: Option<(f64, f64)>,
    /// The related subject this location shows (`part R302`), one of [`Finding::related`]; `None` for the
    /// subjects' own locations and the check's
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub related: Option<String>,
}

impl Location {
    /// The same place: file, what, line and position, whoever it is shown for
    fn same_place(&self, other: &Location) -> bool {
        self.file == other.file
            && self.what == other.what
            && self.line == other.line
            && self.at == other.at
    }
}

/// One thing a check found
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    /// The catalogue id (`I2C-1`)
    pub check: String,
    /// The catalogue's severity, or the project's override
    pub severity: Severity,
    pub confidence: Confidence,
    /// Board name (a design can have several)
    pub board: String,
    pub subjects: Vec<SubjectRef>,
    /// What the message names besides the subjects (the pull-downs beside the pull-ups it is about): an editor
    /// points at these too, but they stay out of the fingerprint, so adding one keeps waivers and short ids
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub related: Vec<SubjectRef>,
    /// The variant it was found in, when the run was for one
    pub variant: Option<String>,
    /// The power state it was found in (NET-8)
    pub state: Option<String>,
    pub message: String,
    pub facts: Vec<FindingFact>,
    /// Check id and the sorted subject names, with `@` and a key hash where a drawn item's UUID or an axis tells it
    /// from another (`DRAW-36:item label A|item label B|sheet /@1f0c9a2e`): stable across re-annotation-free edits, what waivers and baselines
    /// key on
    pub fingerprint: String,
    /// The check page (`docs/checks/i2c/i2c-1.md`); the text is [`crate::explain`]
    pub explain: String,
    /// How to fix it
    pub fix: Option<String>,
    pub locations: Vec<Location>,
    /// Overlapping checks whose findings on the same subjects this one supersedes (`also RAIL-1`)
    pub also: Vec<String>,
    /// The subject sets of narrower findings that this one says too, from [`FindingBuilder::covers`]. The engine
    /// folds those in and empties the list, so a report never has it
    #[serde(skip)]
    pub covers: Vec<Vec<SubjectRef>>,
    /// New or unchanged against the baseline, when the run was compared with one ([`crate::Report::compare`])
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baseline: Option<BaselineState>,
    /// The hash of the inputs the verdict rests on ([`input_hash`]), for checks that judge part data against
    /// requirements: a waiver pinned to it goes stale when any input changes
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_hash: Option<String>,
    /// The project file's waiver that matched it, and whether it applied
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiver: Option<FindingWaiver>,
    /// A few characters that name it in this run (`k3f`, written `#k3f`), from the hash of its board,
    /// fingerprint and state ([`crate::short_id`]); empty until the run assigns it
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub short_id: String,
    /// The severity its own check gave it, where a consequence folded under it is more severe and raised
    /// [`Finding::severity`] ([`crate::cause`])
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_severity: Option<Severity>,
    /// The finding that names the cause of this one, and that a report shows in its place ([`crate::cause`])
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folded_into: Option<FindingRef>,
}

/// Another finding of the same run and board
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindingRef {
    pub check: String,
    pub fingerprint: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub short_id: String,
}

impl FindingRef {
    pub fn to(f: &Finding) -> FindingRef {
        FindingRef {
            check: f.check.clone(),
            fingerprint: f.fingerprint.clone(),
            short_id: f.short_id.clone(),
        }
    }
}

/// A finding against a baseline report, matched by board and fingerprint
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BaselineState {
    /// Not in the baseline
    New,
    /// In the baseline too
    Unchanged,
}

/// The version prefix of [`input_hash`]
pub const INPUT_HASH_VERSION: &str = "in1";

/// 8 hex digits of the SHA-256 of `keys` joined by newlines: a fingerprint's tail for [`FindingBuilder::key`]
fn key_hash(keys: &[String]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(keys.join("\n").as_bytes());
    digest[..4].iter().map(|b| format!("{b:02x}")).collect()
}

/// The hash of what a verdict rests on: `in1:` and 16 hex digits, the first 8 bytes of the SHA-256 of the
/// `name=value` lines sorted by name and joined by `\n`. The same inputs in any order give the same hash; any
/// changed name or value gives another.
pub fn input_hash<N: AsRef<str>, V: AsRef<str>>(inputs: &[(N, V)]) -> String {
    use sha2::{Digest, Sha256};
    let mut lines: Vec<String> = inputs
        .iter()
        .map(|(n, v)| format!("{}={}", n.as_ref(), v.as_ref()))
        .collect();
    lines.sort();
    let digest = Sha256::digest(lines.join("\n").as_bytes());
    let hex: String = digest[..8].iter().map(|b| format!("{b:02x}")).collect();
    format!("{INPUT_HASH_VERSION}:{hex}")
}

impl Finding {
    /// The fingerprint without the key hash that [`FindingBuilder::key`] adds (`@` and 8 hex digits): the check and
    /// the subject names
    pub fn fingerprint_names(&self) -> &str {
        match self.fingerprint.rsplit_once('@') {
            Some((names, key)) if key.len() == 8 && key.bytes().all(|b| b.is_ascii_hexdigit()) => {
                names
            }
            _ => &self.fingerprint,
        }
    }

    /// Whether a waiver of the project file applies to it
    pub fn waived(&self) -> bool {
        self.waiver.as_ref().is_some_and(FindingWaiver::applied)
    }

    /// The severity its own check gave it, whatever is folded under it
    pub fn severity(&self) -> Severity {
        self.own_severity.unwrap_or(self.severity)
    }

    /// Whether it is a consequence folded under `cause`
    pub fn is_folded_into(&self, cause: &Finding) -> bool {
        self.folded_into.as_ref().is_some_and(|r| {
            r.fingerprint == cause.fingerprint
                && self.board == cause.board
                && self.variant == cause.variant
                && self.state == cause.state
        })
    }

    /// Makes it the finding its own check reported, not folded and at its own severity
    pub fn unfold(&mut self) {
        self.folded_into = None;
        self.severity = self.own_severity.take().unwrap_or(self.severity);
    }

    /// The subject names as a sorted set, for comparing findings of different checks
    pub fn subject_names(&self) -> Vec<String> {
        sorted_names(&self.subjects)
    }
}

/// The names of subjects, sorted
pub(crate) fn sorted_names(subjects: &[SubjectRef]) -> Vec<String> {
    let mut v: Vec<String> = subjects.iter().map(|s| s.to_string()).collect();
    v.sort();
    v
}

/// A check that did not run: which need was missing and what would provide it
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotRun {
    pub check: String,
    pub need: String,
    /// Why it is missing and what would enable the check, then what the check page says the check looks at
    pub hint: String,
}

/// Builds a [`Finding`] for a check on the context's board: `cx.finding(&META).net(n).message(..).build()`
pub struct FindingBuilder<'c, 'a> {
    cx: &'c Ctx<'a>,
    meta: &'static CheckMeta,
    subjects: Vec<Subject>,
    related: Vec<Subject>,
    message: String,
    facts: Vec<FindingFact>,
    fix: Option<String>,
    candidate: bool,
    estimate: bool,
    severity: Option<Severity>,
    items: Vec<SubjectRef>,
    locations: Vec<Location>,
    inputs: Vec<(String, String)>,
    /// What tells this finding from another of the check over the same subject names: drawn items' UUIDs, an
    /// axis. Folded into the fingerprint, never shown
    keys: Vec<String>,
    /// What [`Finding::covers`] names
    covers: Vec<Vec<Subject>>,
}

impl<'c, 'a> FindingBuilder<'c, 'a> {
    pub(crate) fn new(cx: &'c Ctx<'a>, meta: &'static CheckMeta) -> Self {
        FindingBuilder {
            cx,
            meta,
            subjects: Vec::new(),
            related: Vec::new(),
            message: String::new(),
            facts: Vec::new(),
            fix: None,
            candidate: false,
            estimate: false,
            severity: None,
            items: Vec::new(),
            locations: Vec::new(),
            inputs: Vec::new(),
            keys: Vec::new(),
            covers: Vec::new(),
        }
    }

    pub fn subject(mut self, s: Subject) -> Self {
        if !self.subjects.contains(&s) {
            self.subjects.push(s);
        }
        self
    }

    pub fn part(self, p: erc_model::PartId) -> Self {
        let b = self.cx.board_id;
        self.subject(Subject::Part(b, p))
    }

    pub fn parts(self, parts: impl IntoIterator<Item = erc_model::PartId>) -> Self {
        parts.into_iter().fold(self, |f, p| f.part(p))
    }

    pub fn net(self, n: erc_model::NetId) -> Self {
        let b = self.cx.board_id;
        self.subject(Subject::Net(b, n))
    }

    pub fn nets(self, nets: impl IntoIterator<Item = erc_model::NetId>) -> Self {
        nets.into_iter().fold(self, |f, n| f.net(n))
    }

    pub fn pin(self, p: erc_model::PinId) -> Self {
        let b = self.cx.board_id;
        self.subject(Subject::Pin(b, p))
    }

    pub fn pins(self, pins: impl IntoIterator<Item = erc_model::PinId>) -> Self {
        pins.into_iter().fold(self, |f, p| f.pin(p))
    }

    /// Something the message names that the finding is not about (a pull-down beside the pull-ups, the GPIO that
    /// drives a rail): [`Finding::related`], out of the fingerprint. A subject already among the subjects is left out
    pub fn related(mut self, s: Subject) -> Self {
        if !self.related.contains(&s) {
            self.related.push(s);
        }
        self
    }

    /// [`FindingBuilder::related`] for parts of the context's board
    pub fn related_parts(self, parts: impl IntoIterator<Item = erc_model::PartId>) -> Self {
        let b = self.cx.board_id;
        parts
            .into_iter()
            .fold(self, |f, p| f.related(Subject::Part(b, p)))
    }

    /// [`FindingBuilder::related`] for pins of the context's board
    pub fn related_pins(self, pins: impl IntoIterator<Item = erc_model::PinId>) -> Self {
        let b = self.cx.board_id;
        pins.into_iter()
            .fold(self, |f, p| f.related(Subject::Pin(b, p)))
    }

    /// [`FindingBuilder::related`] for nets of the context's board
    pub fn related_nets(self, nets: impl IntoIterator<Item = erc_model::NetId>) -> Self {
        let b = self.cx.board_id;
        nets.into_iter()
            .fold(self, |f, n| f.related(Subject::Net(b, n)))
    }

    /// A thing drawn on `sheet` that has no id: a subject by name, in the fingerprint like any other. The caller
    /// says where it is with [`FindingBuilder::location`]
    pub fn item(mut self, sheet: Subject, name: impl Into<String>) -> Self {
        let item = SubjectRef {
            subject: sheet,
            kind: "item".to_string(),
            name: name.into(),
        };
        if !self.items.contains(&item) {
            self.items.push(item);
        }
        self
    }

    /// A drawn item of a sheet's scene: [`FindingBuilder::item`] by its name, told apart from another of the same
    /// name (two labels `SDA` on one sheet) by its file UUID
    pub fn scene_item(self, sheet: Subject, item: &erc_analysis::scene::Item) -> Self {
        self.item(sheet, item.name.clone()).key(item.uuid.clone())
    }

    /// Something that tells this finding from another of the check over the same subject names (two labels of one
    /// name, a column and a row): folded into the fingerprint as a short hash, never shown
    pub fn key(mut self, key: impl Into<String>) -> Self {
        let key = key.into();
        if !key.is_empty() && !self.keys.contains(&key) {
            self.keys.push(key);
        }
        self
    }

    /// The subjects of a finding of an overlapping check that this one says too, one call for each: a finding on a
    /// group of lines covers the other check's finding on each line. Only a check in this one's `overlaps` is folded
    /// in, on exactly these subjects, and never a more severe finding. Out of the fingerprint.
    pub fn covers(mut self, subjects: impl IntoIterator<Item = Subject>) -> Self {
        self.covers.push(subjects.into_iter().collect());
        self
    }

    /// Where to look, besides what the subjects say
    pub fn location(mut self, l: Location) -> Self {
        self.locations.push(l);
        self
    }

    pub fn message(mut self, m: impl Into<String>) -> Self {
        self.message = m.into();
        self
    }

    /// A fact the finding rests on; an assumed or reconstructed one ([`Provenance::is_estimate`]) makes the finding
    /// an estimate
    pub fn fact(
        mut self,
        name: impl Into<String>,
        value: impl fmt::Display,
        source: Provenance,
    ) -> Self {
        if source.is_estimate() {
            self.estimate = true;
        }
        self.facts.push(FindingFact {
            name: name.into(),
            value: value.to_string(),
            source,
        });
        self
    }

    /// An input of the verdict for [`Finding::input_hash`] (`C4.Vworking = 3.3`, `Mpn1.rated_voltage = 6.3`,
    /// `derating.ceramic_capacitor_v = 1.5`): name every value the verdict rests on, so a change to any of them
    /// makes a waiver of the finding stale
    pub fn input(mut self, name: impl Into<String>, value: impl fmt::Display) -> Self {
        self.inputs.push((name.into(), value.to_string()));
        self
    }

    pub fn fix(mut self, f: impl Into<String>) -> Self {
        self.fix = Some(f.into());
        self
    }

    /// A severity other than the catalogue's for this finding, where the check page says so (`PIN-3`: a
    /// polyfuse-only output one level lower); the project's override still wins
    pub fn severity(mut self, s: Severity) -> Self {
        self.severity = Some(s);
        self
    }

    /// A candidate for a human or an LLM to judge, not a rule's verdict
    pub fn candidate(mut self) -> Self {
        self.candidate = true;
        self
    }

    pub fn build(self) -> Finding {
        let board = self.cx.board();
        let mut subjects: Vec<SubjectRef> = self
            .subjects
            .iter()
            .map(|s| subject_ref(board, *s))
            .chain(self.items)
            .collect();
        sort_refs(&mut subjects);
        let mut names: Vec<String> = subjects.iter().map(|s| s.to_string()).collect();
        names.sort();
        let mut fingerprint = format!("{}:{}", self.meta.id, names.join("|"));
        if !self.keys.is_empty() {
            let mut keys = self.keys;
            keys.sort();
            fingerprint.push('@');
            fingerprint.push_str(&key_hash(&keys));
        }
        let related: Vec<Subject> = self
            .related
            .into_iter()
            .filter(|s| !self.subjects.contains(s))
            .collect();
        let mut related_refs: Vec<SubjectRef> =
            related.iter().map(|s| subject_ref(board, *s)).collect();
        sort_refs(&mut related_refs);
        let mut locations: Vec<Location> = self
            .subjects
            .iter()
            .flat_map(|s| locations(board, *s))
            .chain(self.locations)
            .collect();
        // A related subject's locations the subjects do not already show (a related pin of a subject part)
        for s in &related {
            let name = subject_ref(board, *s).to_string();
            for mut l in self::locations(board, *s) {
                if !locations.iter().any(|o| o.same_place(&l)) {
                    l.related = Some(name.clone());
                    locations.push(l);
                }
            }
        }
        sort_locations(&mut locations);
        Finding {
            check: self.meta.id.to_string(),
            severity: self.cx.severity_or(self.meta, self.severity),
            confidence: if self.candidate {
                Confidence::Candidate
            } else if self.estimate
                || board
                    .source
                    .connectivity
                    .as_ref()
                    .is_some_and(Provenance::is_estimate)
            {
                // A board whose nets were traced from a drawing: every finding on it is as sure as the tracing
                Confidence::Estimate
            } else {
                Confidence::Certain
            },
            board: board.name.clone(),
            subjects,
            related: related_refs,
            variant: self
                .cx
                .variant
                .map(|v| board.variants[v.index()].name.clone()),
            state: None,
            message: self.message,
            facts: self.facts,
            fingerprint,
            explain: self.meta.doc_link(),
            fix: self.fix,
            locations,
            also: Vec::new(),
            covers: self
                .covers
                .iter()
                .map(|set| set.iter().map(|s| subject_ref(board, *s)).collect())
                .collect(),
            baseline: None,
            input_hash: (!self.inputs.is_empty()).then(|| input_hash(&self.inputs)),
            waiver: None,
            short_id: String::new(),
            own_severity: None,
            folded_into: None,
        }
    }
}

/// Locations by file, then by what is there, in natural order, without repeats
pub(crate) fn sort_locations(locations: &mut Vec<Location>) {
    locations
        .sort_by(|a, b| natural_cmp(&a.file, &b.file).then_with(|| natural_cmp(&a.what, &b.what)));
    locations.dedup();
}

/// Subjects by kind (board, sheet, net, part, pin, ...), then by name in natural order
fn sort_refs(refs: &mut [SubjectRef]) {
    refs.sort_by(|a, b| {
        kind_order(&a.kind)
            .cmp(&kind_order(&b.kind))
            .then_with(|| natural_cmp(&a.name, &b.name))
    });
}

fn kind_order(kind: &str) -> usize {
    ["board", "sheet", "net", "part", "pin", "label", "pad"]
        .iter()
        .position(|k| *k == kind)
        .unwrap_or(usize::MAX)
}

/// The display name of a subject
pub fn subject_ref(board: &Board, s: Subject) -> SubjectRef {
    let (kind, name) = match s {
        Subject::Board(_) => ("board", board.name.clone()),
        Subject::Part(_, p) => ("part", board.part(p).designator.clone()),
        Subject::Pin(_, p) => ("pin", board.pin_name(p)),
        Subject::Net(_, n) => ("net", board.net(n).name.clone()),
        Subject::Sheet(_, s) => ("sheet", board.sheet_path(s)),
        Subject::Label(_, l) => ("label", board.label(l).text.clone()),
        Subject::Pad(_, p) => (
            "pad",
            board.layout.as_ref().map_or_else(
                || format!("#{}", p.0),
                |lay| {
                    let pad = lay.pad(p);
                    format!(
                        "{}.{}",
                        lay.footprints[pad.footprint.index()].reference,
                        pad.number
                    )
                },
            ),
        ),
    };
    SubjectRef {
        subject: s,
        kind: kind.to_string(),
        name,
    }
}

fn mm(p: erc_model::Pt) -> (f64, f64) {
    (p.x as f64 / 1e6, p.y as f64 / 1e6)
}

/// Where a subject is drawn: a part's placed units, a pin's part, a net's labels
pub(crate) fn locations(board: &Board, s: Subject) -> Vec<Location> {
    // A board read from a PDF: its sheets are pages of that file, the sheet files it names are not there
    let pdf = match &board.source.connectivity {
        Some(Provenance::Pdf { file, .. }) => Some(file.as_str()),
        _ => None,
    };
    let sheet_file = |s: erc_model::SheetId| match pdf {
        Some(f) => f.to_string(),
        None => board.sheet(s).file.clone(),
    };
    // ` on page 3 (MCU.SchDoc)` for a PDF, nothing otherwise
    let on_page = |s: erc_model::SheetId| {
        let sheet = board.sheet(s);
        match (pdf, &sheet.page) {
            (Some(_), Some(page)) if sheet.file.is_empty() => format!(" on page {page}"),
            (Some(_), Some(page)) => format!(" on page {page} ({})", sheet.file),
            _ => String::new(),
        }
    };
    let part_locations = |p: erc_model::PartId| {
        let part = board.part(p);
        part.units
            .iter()
            .map(|u| Location {
                file: sheet_file(u.sheet),
                what: format!("symbol {}{}", part.designator, on_page(u.sheet)),
                line: u.line,
                at: u.at.map(|a| mm(a.at)),
                related: None,
            })
            .collect::<Vec<_>>()
    };
    match s {
        Subject::Part(_, p) => part_locations(p),
        Subject::Pin(_, p) => part_locations(board.pin(p).part),
        Subject::Net(_, n) => board
            .net(n)
            .labels
            .iter()
            .map(|l| board.label(*l))
            .filter(|l| !l.kind.is_power())
            .take(5)
            .map(|l| Location {
                file: sheet_file(l.sheet),
                what: format!("{} label {}{}", l.kind.name(), l.text, on_page(l.sheet)),
                line: None,
                at: l.at.map(mm),
                related: None,
            })
            .collect(),
        Subject::Sheet(_, s) => vec![Location {
            file: sheet_file(s),
            what: format!("sheet {}{}", board.sheet_path(s), on_page(s)),
            line: None,
            at: None,
            related: None,
        }],
        Subject::Label(_, l) => {
            let l = board.label(l);
            vec![Location {
                file: sheet_file(l.sheet),
                what: format!("{} label {}{}", l.kind.name(), l.text, on_page(l.sheet)),
                line: None,
                at: l.at.map(mm),
                related: None,
            }]
        }
        Subject::Board(_) | Subject::Pad(..) => Vec::new(),
    }
}

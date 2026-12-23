//! A run: work out what data each board has, run every check whose needs are there (in parallel, over one
//! shared context per board), report the others as not run with what would enable them, fold overlapping
//! findings and those with one [cause](crate::cause), order the result.

use crate::catalogue::{catalogue, needs_text, order_key};
use crate::cause;
use crate::ctx::{Availability, Config, Ctx};
use crate::finding::{Confidence, Finding, NotRun, sorted_names};
use crate::libraries::Libraries;
use crate::meta::{Check, Need, Scope, Severity, registered};
use crate::report::{BoardSummary, CheckStatus, Note, Report, Status, Summary, Timing};
use crate::short_id;
use erc_model::{BoardId, Design, Imported, NoteKind};
use erc_parts::PartsLock;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;
use std::time::Instant;

/// What to run
#[derive(Clone, Debug, Default)]
pub struct RunOptions {
    /// The variant to check, by name; `None` for the base design
    pub variant: Option<String>,
    /// Only these check ids or categories (`I2C-3`, `BOM`); empty for all. A `#id` entry keeps only the findings
    /// whose id starts with it ([`crate::short_id`]), and selects no check
    pub only: Vec<String>,
    pub config: Config,
    /// The project's parts snapshot (CFG-9)
    pub parts: Option<Arc<PartsLock>>,
    /// The libraries behind the design's own boards, when they are to be read ([`crate::libraries`])
    pub libraries: Option<Arc<dyn Libraries>>,
}

/// Why a run could not start
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunError {
    /// No board of the design has this variant
    UnknownVariant(String),
    /// Neither a registered check id nor a category
    UnknownCheck(String),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::UnknownVariant(v) => write!(f, "no variant {v}"),
            RunError::UnknownCheck(c) => write!(f, "no check or category {c}"),
        }
    }
}

impl std::error::Error for RunError {}

/// Runs every registered check on `design`
pub fn run(design: &Design, opts: &RunOptions) -> Result<Report, RunError> {
    run_with(&registered(), design, opts)
}

/// Runs every registered check on an import, with the import's notes in the report
pub fn run_imported(imported: &Imported, opts: &RunOptions) -> Result<Report, RunError> {
    let mut report = run(&imported.design, opts)?;
    let notes = imported.notes.iter().map(|n| Note {
        kind: "import".into(),
        at: format!("{}: {}", n.file, n.at),
        message: format!(
            "{}: {}",
            match n.kind {
                NoteKind::Unknown => "unknown",
                NoteKind::Missing => "missing",
                NoteKind::Invalid => "invalid",
                NoteKind::Ignored => "ignored",
                NoteKind::Conflict => "conflict",
            },
            n.message
        ),
    });
    report.notes.splice(0..0, notes);
    Ok(report)
}

/// The outcome of one check over all boards
#[derive(Default)]
struct Outcome {
    ran: bool,
    findings: Vec<Finding>,
    micros: u64,
    not_run: Option<NotRun>,
}

/// Runs `checks` on `design`
pub fn run_with(
    checks: &[&'static dyn Check],
    design: &Design,
    opts: &RunOptions,
) -> Result<Report, RunError> {
    let start = Instant::now();
    let selected = select(checks, opts)?;
    // Boards linked to the design come after its own
    let own_boards = design.boards.len();
    let (linked, link_notes) = crate::link::apply(design, &opts.config);
    let (placed, needle_notes) = crate::needles::apply(&linked, &opts.config);
    let (design, internals_notes) = crate::internals::apply(&placed, &opts.config);
    let design = &*design;
    let variants: Vec<Option<erc_model::VariantId>> = design
        .boards
        .iter()
        .map(|b| opts.variant.as_ref().and_then(|v| b.variant_by_name(v)))
        .collect();
    if let Some(v) = &opts.variant
        && variants.iter().all(Option::is_none)
    {
        return Err(RunError::UnknownVariant(v.clone()));
    }

    let mut outcomes: BTreeMap<&'static str, Outcome> = selected
        .iter()
        .map(|c| {
            (
                c.meta().id,
                Outcome {
                    ran: false,
                    findings: Vec::new(),
                    micros: 0,
                    not_run: None,
                },
            )
        })
        .collect();
    let note = |kind: &str| {
        let kind = kind.to_owned();
        move |message| Note {
            kind: kind.clone(),
            at: String::new(),
            message,
        }
    };
    let mut notes: Vec<Note> = link_notes
        .into_iter()
        .chain(needle_notes)
        .map(note("link"))
        .collect();
    notes.extend(internals_notes.into_iter().map(note("internals")));
    let checks_start = Instant::now();
    run_boards(
        &selected,
        design,
        own_boards,
        &variants,
        opts,
        &mut outcomes,
        &mut notes,
    );
    let checks_micros = checks_start.elapsed().as_micros() as u64;
    crate::link::locate::add_host_locations(
        design,
        outcomes.values_mut().flat_map(|o| o.findings.iter_mut()),
    );

    let mut all: Vec<Finding> = Vec::new();
    let mut statuses = Vec::new();
    let mut status_of = |o: &mut Outcome| match o.not_run.take() {
        Some(n) if !o.ran => Status::NotRun(n),
        _ => {
            all.append(&mut o.findings);
            Status::Ran {
                findings: 0,
                micros: o.micros,
            }
        }
    };
    for e in &catalogue().entries {
        let status = match outcomes.remove(e.id.as_str()) {
            Some(mut o) => status_of(&mut o),
            // Registered, not selected for this run
            None if checks.iter().any(|c| c.meta().id == e.id) => continue,
            None => Status::Planned,
        };
        statuses.push(CheckStatus {
            id: e.id.clone(),
            title: e.title.clone(),
            severity: e.severity,
            tier: e.tier,
            status,
        });
    }
    // Checks outside the catalogue (the catalogue sync test keeps the registry free of them; tests run their own)
    for (id, mut o) in outcomes {
        let meta = checks
            .iter()
            .find(|c| c.meta().id == id)
            .expect("selected")
            .meta();
        statuses.push(CheckStatus {
            id: id.to_string(),
            title: String::new(),
            severity: meta.severity,
            tier: meta.tier,
            status: status_of(&mut o),
        });
    }
    let mut all = fold_overlaps(checks, all);
    // Ids among every finding of the run, before a waiver or a `#id` selector leaves any out
    short_id::assign(all.iter_mut());
    let (mut candidates, mut findings): (Vec<Finding>, Vec<Finding>) = all
        .into_iter()
        .partition(|f| f.confidence == Confidence::Candidate);
    let wanted: Vec<&String> = opts.only.iter().filter(|o| short_id::is_query(o)).collect();
    if !wanted.is_empty() {
        let picked = |f: &Finding| wanted.iter().any(|q| short_id::matches(f, q));
        // A finding brings the consequences folded under it
        cause::fold(&mut findings);
        let causes: Vec<Finding> = findings.iter().filter(|f| picked(f)).cloned().collect();
        findings.retain(|f| picked(f) || causes.iter().any(|c| f.is_folded_into(c)));
        candidates.retain(picked);
    }
    for s in &mut statuses {
        if let Status::Ran { findings: n, .. } = &mut s.status {
            let all = findings.iter().chain(&candidates);
            *n = all.filter(|f| f.check == s.id).count();
        }
    }
    sort(&mut candidates);

    let count = |of: fn(&Status) -> bool| statuses.iter().filter(|s| of(&s.status)).count();
    let summary = Summary {
        boards: design.boards.iter().map(board_summary).collect(),
        variant: opts.variant.clone(),
        candidates: candidates.len(),
        ran: count(|s| matches!(s, Status::Ran { .. })),
        not_run: count(|s| matches!(s, Status::NotRun(_))),
        planned: count(|s| matches!(s, Status::Planned)),
        ..Summary::default()
    };
    let mut report = Report {
        schema: crate::report::SCHEMA_VERSION,
        tool: format!("better_erc {}", env!("CARGO_PKG_VERSION")),
        summary,
        checks: statuses,
        findings,
        candidates,
        notes,
        timing: Timing {
            checks_micros,
            total_micros: 0,
        },
        baseline: None,
        waivers: Vec::new(),
        needles: crate::needles::tables(design, &opts.config),
    };
    settle(&mut report);
    report.timing.total_micros = start.elapsed().as_micros() as u64;
    Ok(report)
}

/// Folds the findings under their causes, orders them and counts them; again after waivers changed what is a cause
pub(crate) fn settle(report: &mut Report) {
    cause::fold(&mut report.findings);
    sort(&mut report.findings);
    let findings = &report.findings;
    let count = |s: Severity| {
        let shown = findings
            .iter()
            .filter(|f| !f.waived() && f.folded_into.is_none());
        shown.filter(|f| f.severity == s).count()
    };
    let s = &mut report.summary;
    s.errors = count(Severity::Error);
    s.warnings = count(Severity::Warning);
    s.suggestions = count(Severity::Suggestion);
    s.infos = count(Severity::Info);
    s.waived = findings.iter().filter(|f| f.waived()).count();
    let folded = findings.iter().filter(|f| f.folded_into.is_some());
    s.folded = folded.filter(|f| !f.waived()).count();
}

/// Runs `selected` on each board of `design`; with boards joined through connectors, the electrical checks run
/// once on the system as one board and their findings map back to the boards' items (NET-13). The first `own_boards`
/// are the design's, the others linked to it
fn run_boards(
    selected: &[&'static dyn Check],
    design: &Design,
    own_boards: usize,
    variants: &[Option<erc_model::VariantId>],
    opts: &RunOptions,
    outcomes: &mut BTreeMap<&'static str, Outcome>,
    notes: &mut Vec<Note>,
) {
    // Boards joined through connectors: the electrical checks run once on the system as one board (NET-13)
    let system = (!design.links.is_empty()).then(|| erc_model::system::flatten(design));
    for (bi, board) in design.boards.iter().enumerate() {
        // A system check runs once, on the first board's context
        let here: Vec<&'static dyn Check> = selected
            .iter()
            .copied()
            .filter(|c| match system {
                Some(_) => on_each_board(c.meta()) || (bi == 0 && on_links(c.meta())),
                None => c.meta().scope == Scope::Board || bi == 0,
            })
            .collect();
        let cx = Ctx::new(design, BoardId::from_index(bi), variants[bi], &opts.config)
            .with_parts(opts.parts.as_deref())
            // A linked board has a project directory, and libraries, of its own
            .with_libraries(opts.libraries.as_deref().filter(|_| bi < own_boards));
        let found = pass(&cx, &here, &board.name, outcomes, notes);
        add(outcomes, found);
    }
    if let Some(sys) = &system {
        let here: Vec<&'static dyn Check> = selected
            .iter()
            .copied()
            .filter(|c| !on_each_board(c.meta()) && !on_links(c.meta()))
            .collect();
        let mut found = flat_pass(&here, sys, design, opts, outcomes, notes);
        add_orientations(&here, design, opts, &mut found);
        add(outcomes, found);
    }
}

/// Runs `checks` on the flattened system and maps their findings back to the boards' items
fn flat_pass(
    checks: &[&'static dyn Check],
    sys: &erc_model::system::System,
    design: &Design,
    opts: &RunOptions,
    outcomes: &mut BTreeMap<&'static str, Outcome>,
    notes: &mut Vec<Note>,
) -> Found {
    let flat = &sys.design.boards[0];
    let variant = opts.variant.as_ref().and_then(|v| flat.variant_by_name(v));
    let cx =
        Ctx::new(&sys.design, BoardId(0), variant, &opts.config).with_parts(opts.parts.as_deref());
    let mut found = pass(&cx, checks, &flat.name, outcomes, notes);
    for (_, findings, _) in &mut found {
        for f in findings {
            map_back(f, sys, design);
        }
    }
    found
}

/// The findings of the flattened system with each link that mates more than one way (a Type-C plug, an unkeyed
/// header) turned to its other orientations, one link at a time, added to `found` where the system as drawn does
/// not have them; their message names the orientation
fn add_orientations(
    checks: &[&'static dyn Check],
    design: &Design,
    opts: &RunOptions,
    found: &mut Found,
) {
    let key = |id: &str, f: &Finding| {
        let subjects: Vec<_> = f.subjects.iter().map(|s| s.subject).collect();
        (id.to_owned(), subjects)
    };
    let mut seen: BTreeSet<(String, Vec<erc_model::Subject>)> = found
        .iter()
        .flat_map(|(id, fs, _)| fs.iter().map(move |f| key(id, f)))
        .collect();
    for (li, link) in design.links.iter().enumerate() {
        for o in 1..link.orientations() {
            let mut orientations = vec![0; design.links.len()];
            orientations[li] = o;
            let sys = erc_model::system::flatten_oriented(design, &orientations);
            // Coverage, not-run reasons and notes are those of the system as drawn
            let mut scratch = checks
                .iter()
                .map(|c| (c.meta().id, Outcome::default()))
                .collect();
            let turned = flat_pass(checks, &sys, design, opts, &mut scratch, &mut Vec::new());
            let host = &design.board(link.a.0).part(link.a.1).designator;
            let name = link.orientation_name(o).unwrap_or_default();
            for (id, findings, micros) in turned {
                let Some(slot) = found.iter_mut().find(|(i, _, _)| *i == id) else {
                    continue;
                };
                slot.2 += micros;
                for mut f in findings {
                    if seen.insert(key(id, &f)) {
                        f.message = format!("{} ({host}: {name})", f.message);
                        let part = crate::finding::subject_ref(
                            design.board(link.a.0),
                            erc_model::Subject::Part(link.a.0, link.a.1),
                        );
                        if !f.subjects.iter().chain(&f.related).any(|s| *s == part) {
                            f.related.push(part);
                        }
                        slot.1.push(f);
                    }
                }
            }
        }
    }
}

/// What the report says about one board
fn board_summary(b: &erc_model::Board) -> BoardSummary {
    BoardSummary {
        name: b.name.clone(),
        tool: b.source.tool.clone(),
        sheets: b.sheets.len(),
        parts: (0..b.parts.len())
            .filter(|i| b.is_component(erc_model::PartId::from_index(*i)))
            .count(),
        nets: b.nets.len(),
        variants: b.variants.iter().map(|v| v.name.clone()).collect(),
        layout: b.layout.is_some(),
    }
}

/// What one check found on one board, and how long it took
type Found = Vec<(&'static str, Vec<Finding>, u64)>;

/// Runs `checks` on one board's context: a check that misses a need is marked not run in `outcomes`, notes on
/// coverage and the analyses go to `notes`, the rest run in parallel
fn pass(
    cx: &Ctx,
    checks: &[&'static dyn Check],
    board: &str,
    outcomes: &mut BTreeMap<&'static str, Outcome>,
    notes: &mut Vec<Note>,
) -> Found {
    let mut avail: BTreeMap<String, Availability> = BTreeMap::new();
    let mut runnable = Vec::new();
    for c in checks {
        let mut missing = None;
        for need in c.meta().needs {
            let a = avail
                .entry(need.name())
                .or_insert_with(|| cx.availability(*need))
                .clone();
            if let Availability::Missing { why } = a {
                missing = Some((*need, why));
                break;
            }
        }
        match missing {
            Some((need, why)) => {
                let o = outcomes.get_mut(c.meta().id).expect("selected");
                o.not_run
                    .get_or_insert_with(|| not_run(c.meta().id, need, &why));
            }
            None => runnable.push(*c),
        }
    }
    for (need, a) in &avail {
        if let Availability::Partial { have, of, what } = a {
            notes.push(Note {
                kind: "coverage".into(),
                at: board.to_owned(),
                message: format!("{need}: {have} of {of} parts have {what}; checks ran on those"),
            });
        }
    }
    // Here and not by the first check that asks: the STEP mesher works on the thread pool the checks run on, so
    // checks waiting for the models would keep it from finishing them
    let reads_models = |c: &&dyn Check| {
        let needs = c.meta().needs;
        needs.contains(&Need::Libraries) && needs.contains(&Need::Layout)
    };
    if runnable.iter().any(reads_models) {
        cx.footprint_models();
    }
    let found = runnable
        .par_iter()
        .map(|c| {
            let t = Instant::now();
            let f = c.run(cx);
            (c.meta().id, f, t.elapsed().as_micros() as u64)
        })
        .collect();
    notes.extend(cx.notes().into_iter().map(|m| Note {
        kind: "analysis".into(),
        at: board.to_owned(),
        message: m,
    }));
    found
}

/// What a pass found, added to the checks' outcomes
fn add(outcomes: &mut BTreeMap<&'static str, Outcome>, found: Found) {
    for (id, findings, micros) in found {
        let o = outcomes.get_mut(id).expect("selected");
        o.ran = true;
        o.findings.extend(findings);
        o.micros += micros;
    }
}

/// Whether a check reads a board as drawn, named or bought, and so runs on each board of a system, never on the
/// boards joined (NET-13): names, drawing, library, BOM and layout checks, and those that compare net names
fn on_each_board(meta: &crate::meta::CheckMeta) -> bool {
    const CATEGORIES: [&str; 5] = ["BOM", "NAME", "DRAW", "LIB", "LAY"];
    // Net names that differ only in case (WIRE-2), unnamed nets that cross sheets (WIRE-11): the names are each
    // board's own
    const CHECKS: [&str; 2] = ["WIRE-2", "WIRE-11"];
    CATEGORIES.contains(&meta.category)
        || CHECKS.contains(&meta.id)
        || meta.needs.iter().any(|n| {
            matches!(
                n,
                Need::Drawing
                    | Need::Geometry
                    | Need::Layout
                    | Need::ColourTheme
                    | Need::EcadProject
            )
        })
}

/// Whether a check reads the links between boards themselves, and so runs once on the boards as linked, never on
/// the boards joined into one, where a link's two sides are one net (CONN-13, CONN-14)
fn on_links(meta: &crate::meta::CheckMeta) -> bool {
    meta.scope == Scope::System && meta.needs.contains(&Need::MultiBoard)
}

/// A finding on the flattened system pointed back at the boards' own items; it is reported under the board all its
/// subjects are on, else under the host
fn map_back(f: &mut Finding, sys: &erc_model::system::System, design: &Design) {
    let covered = f.covers.iter_mut().flatten();
    for s in f.subjects.iter_mut().chain(&mut f.related).chain(covered) {
        s.subject = sys.map.subject(s.subject);
    }
    let mut boards = f.subjects.iter().map(|s| s.subject.board());
    if let Some(first) = boards.next()
        && boards.all(|b| b == first)
    {
        design.board(first).name.clone_into(&mut f.board);
    }
}

/// The checks `opts` selects: all but the disabled ones, or the ids and categories of `only`
fn select(
    checks: &[&'static dyn Check],
    opts: &RunOptions,
) -> Result<Vec<&'static dyn Check>, RunError> {
    let only: Vec<&String> = opts
        .only
        .iter()
        .filter(|o| !short_id::is_query(o))
        .collect();
    for &o in &only {
        let known = checks
            .iter()
            .any(|c| c.meta().id == o || c.meta().category == o)
            || catalogue().categories.iter().any(|c| &c.id == o);
        if !known {
            return Err(RunError::UnknownCheck(o.clone()));
        }
    }
    Ok(checks
        .iter()
        .copied()
        .filter(|c| !opts.config.disabled.contains(c.meta().id))
        .filter(|c| {
            only.is_empty()
                || only
                    .iter()
                    .any(|o| *o == c.meta().id || *o == c.meta().category)
        })
        .collect())
}

fn not_run(id: &str, need: Need, why: &str) -> NotRun {
    let hint = match needs_text(id) {
        Some(n) => {
            // `The bus, resistor chains.` as a clause: `the bus, resistor chains`
            let n = n.trim_end_matches('.');
            let mut chars = n.chars();
            let first = chars.next().map(|c| c.to_lowercase().collect::<String>());
            format!(
                "{why} (the check looks at: {}{})",
                first.unwrap_or_default(),
                chars.as_str()
            )
        }
        None => why.to_string(),
    };
    NotRun {
        check: id.to_string(),
        need: need.name(),
        hint,
    }
}

/// A finding of a check that overlaps another (`≈`) supersedes that one's finding on the same subjects: the other
/// is dropped and named in `also`, and the finding kept has the higher severity of the two. So is one on subjects that the finding [covers](FindingBuilder::covers), unless it
/// is more severe.
fn fold_overlaps(checks: &[&'static dyn Check], mut all: Vec<Finding>) -> Vec<Finding> {
    let overlaps = |id: &str| -> &'static [&'static str] {
        checks
            .iter()
            .find(|c| c.meta().id == id)
            .map_or(&[], |c| c.meta().overlaps)
    };
    let keys: Vec<(String, Vec<String>)> = all
        .iter()
        .map(|f| (f.check.clone(), f.subject_names()))
        .collect();
    let mut drop = vec![false; all.len()];
    for (i, (check, subjects)) in keys.iter().enumerate() {
        for other in overlaps(check) {
            for (j, (c2, s2)) in keys.iter().enumerate() {
                if !drop[j] && c2 == other && s2 == subjects && all[i].board == all[j].board {
                    drop[j] = true;
                    all[i].severity = all[i].severity.min(all[j].severity);
                    add_also(&mut all[i], other);
                }
            }
        }
    }
    // After the folds on the same subjects, so that a finding dropped there covers nothing
    for (i, (check, _)) in keys.iter().enumerate() {
        let covers: BTreeSet<Vec<String>> = std::mem::take(&mut all[i].covers)
            .iter()
            .map(|subjects| sorted_names(subjects))
            .collect();
        if drop[i] || covers.is_empty() {
            continue;
        }
        for other in overlaps(check) {
            for (j, (c2, s2)) in keys.iter().enumerate() {
                if !drop[j]
                    && c2 == other
                    && covers.contains(s2)
                    && all[i].board == all[j].board
                    && all[i].severity <= all[j].severity
                {
                    drop[j] = true;
                    add_also(&mut all[i], other);
                }
            }
        }
    }
    all.into_iter()
        .zip(drop)
        .filter(|(_, d)| !d)
        .map(|(f, _)| f)
        .collect()
}

fn add_also(f: &mut Finding, check: &str) {
    if !f.also.iter().any(|a| a == check) {
        f.also.push(check.to_string());
    }
}

/// Worst first, then catalogue order (category, number), then the fingerprint (DIAG-4)
fn sort(findings: &mut [Finding]) {
    findings.sort_by(|a, b| {
        a.severity
            .cmp(&b.severity)
            .then_with(|| order_key(&a.check).cmp(&order_key(&b.check)))
            .then_with(|| a.board.cmp(&b.board))
            .then_with(|| a.fingerprint.cmp(&b.fingerprint))
    });
}

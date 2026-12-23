//! A sheet's blocks, buses and a placement to start from, the library side of `berc arrange` (`TOOL-22`): the
//! arrangement of [`erc_checks::arrange`] for every board of a design, as text, JSON or an SVG preview. Nothing is
//! written into the design.

use erc_analysis::scene::mm;
use erc_checks::arrange::{SheetPlan, arrange as arrange_board};
use erc_checks::{CheckError, Config, Ctx, Project};
use erc_model::BoardId;
use serde::Serialize;
use std::fmt::{self, Write as _};
use std::path::Path;

/// What to arrange
#[derive(Clone, Debug, Default)]
pub struct ArrangeOptions {
    /// Only this sheet: its name in the parent sheet or its file, with or without `.kicad_sch`
    pub sheet: Option<String>,
    /// The settings (`drawing.arrange.*`, `drawing.route.*`) over the project file's
    pub config: Config,
}

/// The sheets of one board arranged
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BoardPlans {
    pub board: String,
    pub sheets: Vec<SheetPlan>,
}

/// Why a design could not be arranged
#[derive(Debug)]
pub enum ArrangeError {
    /// The design could not be read
    Open(CheckError),
    /// `--sheet` names no sheet of the design
    NoSheet(String),
}

impl fmt::Display for ArrangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArrangeError::Open(e) => e.fmt(f),
            ArrangeError::NoSheet(s) => write!(f, "no sheet {s}"),
        }
    }
}

impl std::error::Error for ArrangeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ArrangeError::Open(e) => Some(e),
            ArrangeError::NoSheet(_) => None,
        }
    }
}

/// Arranges the sheets of the design at `path` (a directory or a `.kicad_pro`, as [`Project::open`] takes it)
pub fn arrange(path: &Path, opts: &ArrangeOptions) -> Result<Vec<BoardPlans>, ArrangeError> {
    let open = crate::OpenOptions {
        config: opts.config.clone(),
        kicad_font: None,
        font_dirs: Vec::new(),
        boards: None,
    };
    let project = Project::open_with(path, &open, &mut |_| {}).map_err(ArrangeError::Open)?;
    let design = &project.imported.design;
    let config = project.config(&opts.config);
    let mut out = Vec::new();
    for (bi, board) in design.boards.iter().enumerate() {
        let cx = Ctx::new(design, BoardId::from_index(bi), None, &config);
        out.push(BoardPlans {
            board: board.name.clone(),
            sheets: arrange_board(&cx, opts.sheet.as_deref()),
        });
    }
    if let Some(sheet) = &opts.sheet
        && out.iter().all(|b| b.sheets.is_empty())
    {
        return Err(ArrangeError::NoSheet(sheet.clone()));
    }
    Ok(out)
}

/// The arrangement as a table per sheet: the counts, the columns, the buses and the nets the proposal wires
pub fn render(boards: &[BoardPlans]) -> String {
    let mut out = String::new();
    let many = boards.len() > 1;
    for b in boards {
        if many {
            let _ = writeln!(out, "board {}", b.board);
        }
        for s in &b.sheets {
            sheet(&mut out, s);
        }
    }
    out
}

fn sheet(out: &mut String, s: &SheetPlan) {
    let p = &s.proposal;
    let _ = writeln!(
        out,
        "{} ({}): {} blocks, {} nets between them, {} joins by label as drawn, {} proposed ({})",
        s.path,
        s.file,
        s.blocks.len(),
        s.nets.len(),
        s.joins,
        p.joins,
        p.start
    );
    if !p.fits {
        let _ = writeln!(
            out,
            "  does not fit the frame: needs {:.0} x {:.0} mm, the frame is {:.0} x {:.0} mm",
            mm(p.needs.0),
            mm(p.needs.1),
            mm(p.frame.width()),
            mm(p.frame.height())
        );
    }
    if s.nets.is_empty() {
        return;
    }
    let name = |b: &usize| s.blocks[*b].name.clone();
    if !p.columns.is_empty() {
        let cols: Vec<String> = p
            .columns
            .iter()
            .map(|c| format!("[{}]", c.iter().map(name).collect::<Vec<_>>().join(", ")))
            .collect();
        let _ = writeln!(out, "  columns  {}", cols.join(" "));
    }
    if !p.apart.is_empty() {
        let apart: Vec<String> = p.apart.iter().map(name).collect();
        let _ = writeln!(out, "  apart    {}", apart.join(", "));
    }
    for bundle in &s.bundles {
        let mut at: Vec<String> = bundle.blocks.iter().map(name).collect();
        if bundle.ports {
            at.insert(0, "ports".to_owned());
        }
        let drawn = if bundle.on_bus { "a bus" } else { "labels" };
        let _ = writeln!(
            out,
            "  bus      {:<28} {} nets  {}  drawn as {drawn}",
            bundle.name,
            bundle.nets.len(),
            at.join(", ")
        );
    }
    for d in &p.nets {
        let n = &s.nets[d.net];
        let mut at: Vec<String> = n.blocks.iter().map(name).collect();
        if n.ports > 0 {
            at.insert(0, "ports".to_owned());
        }
        let _ = writeln!(
            out,
            "  net      {:<28} {} -> {}  {}",
            n.name,
            n.joins,
            d.joins,
            at.join(", ")
        );
    }
}

/// The SVG preview of each sheet: one when one sheet was arranged, else one per sheet named after it
pub fn svgs(boards: &[BoardPlans], file: &Path) -> Vec<(std::path::PathBuf, String)> {
    let sheets: Vec<&SheetPlan> = boards.iter().flat_map(|b| &b.sheets).collect();
    if let [one] = sheets.as_slice() {
        return vec![(file.to_path_buf(), erc_checks::arrange::svg::render(one))];
    }
    let stem = file
        .file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    sheets
        .iter()
        .map(|s| {
            let sheet = s.file.trim_end_matches(".kicad_sch").replace('/', "_");
            let path = file.with_file_name(format!("{stem}-{sheet}.svg"));
            (path, erc_checks::arrange::svg::render(s))
        })
        .collect()
}

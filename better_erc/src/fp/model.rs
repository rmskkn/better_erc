//! `berc fp model` and the footprint review's 3D view: the 3D models of the footprints of a board, a library or one
//! file, each measured against its footprint ([`erc_checks::model3d`]).

use crate::Severity;
pub use erc_checks::model3d::{
    Analysis, CourtyardFit, Extents, FootprintModels, Leads, ModelCache, ModelFinding,
    ModelOptions, ModelReport, PadLeads, Resolved, SLICE_MM, analyze, board_placement,
    front_pad_copper, placement,
};
use erc_model::LocalFootprint;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// `berc fp model` over a board, a footprint library or one footprint file
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ModelRun {
    /// What was given: the board, the `.pretty` folder or the `.kicad_mod` file
    pub target: PathBuf,
    /// The directory model paths and `KIPRJMOD` are resolved against
    pub project_dir: PathBuf,
    /// By reference on a board, by name in a library
    pub footprints: Vec<FootprintModels>,
}

/// The board of a KiCad project: the `.kicad_pcb` itself, the one beside a `.kicad_pro` or `.kicad_sch`, or the
/// one in a directory (the project's own when there are several)
fn board_of(path: &Path) -> Option<PathBuf> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    if path.is_file() {
        return match ext {
            "kicad_pcb" => Some(path.to_path_buf()),
            "kicad_pro" | "kicad_sch" => {
                Some(path.with_extension("kicad_pcb")).filter(|p| p.is_file())
            }
            _ => None,
        };
    }
    let mut boards: Vec<PathBuf> = std::fs::read_dir(path)
        .ok()?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "kicad_pcb"))
        .collect();
    boards.sort();
    if boards.len() > 1
        && let Some(own) = boards
            .iter()
            .find(|b| b.with_extension("kicad_pro").is_file())
    {
        return Some(own.clone());
    }
    boards.into_iter().next()
}

/// Analyses the models of the footprints at `target`: a KiCad project (a directory, its `.kicad_pro`,
/// `.kicad_sch` or `.kicad_pcb`) with `names` the references to look at, a footprint library (`.pretty`) with
/// `names` the footprints, or one `.kicad_mod`; every footprint when `names` is empty. Model paths are resolved
/// against `project` when given, else the board's directory or the library's parent. `progress` hears each
/// footprint as it starts.
pub fn run(
    target: &Path,
    names: &[String],
    project: Option<&Path>,
    opts: &ModelOptions,
    progress: &mut dyn FnMut(&str),
) -> Result<ModelRun, super::FpError> {
    use super::FpError;
    let parent = |p: &Path| {
        p.parent()
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
    };
    let ext = target.extension().and_then(|e| e.to_str()).unwrap_or("");
    let cache = ModelCache::default();
    // (source, reference, footprint), and the default project directory
    let (items, dir): (Vec<(String, Option<String>, LocalFootprint)>, PathBuf) =
        if ext == "kicad_mod" {
            if !names.is_empty() {
                return Err(FpError::ReferenceOnLibrary(target.to_path_buf()));
            }
            let f = super::read_library(target)?;
            let lib = parent(target);
            let dir = if lib.extension().is_some_and(|e| e == "pretty") {
                parent(&lib)
            } else {
                lib
            };
            (vec![(target.display().to_string(), None, f)], dir)
        } else if ext == "pretty" && target.is_dir() {
            let mut files: Vec<PathBuf> = std::fs::read_dir(target)
                .map_err(|e| FpError::Read(target.to_path_buf(), e))?
                .filter_map(|e| Some(e.ok()?.path()))
                .filter(|p| p.extension().is_some_and(|e| e == "kicad_mod"))
                .collect();
            files.sort();
            let stem = |p: &Path| {
                p.file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default()
            };
            for n in names {
                if !files.iter().any(|f| &stem(f) == n) {
                    return Err(FpError::NoFootprint {
                        board: target.to_path_buf(),
                        reference: n.clone(),
                    });
                }
            }
            let mut items = Vec::new();
            for file in files
                .iter()
                .filter(|f| names.is_empty() || names.contains(&stem(f)))
            {
                items.push((file.display().to_string(), None, super::read_library(file)?));
            }
            (items, parent(target))
        } else {
            let board = board_of(target).ok_or_else(|| FpError::NoBoard(target.to_path_buf()))?;
            let lay = super::read_board(&board)?;
            for n in names {
                if !lay.footprints.iter().any(|f| &f.reference == n) {
                    return Err(FpError::NoFootprint {
                        board: board.clone(),
                        reference: n.clone(),
                    });
                }
            }
            let mut order: Vec<usize> = (0..lay.footprints.len())
                .filter(|i| names.is_empty() || names.contains(&lay.footprints[*i].reference))
                .collect();
            order.sort_by(|a, b| {
                erc_model::natural_cmp(&lay.footprints[*a].reference, &lay.footprints[*b].reference)
            });
            let items = order
                .into_iter()
                .map(|i| {
                    let r = lay.footprints[i].reference.clone();
                    (
                        format!("{r} on {}", board.display()),
                        Some(r),
                        lay.local_footprint(erc_model::layout::FootprintId::from_index(i)),
                    )
                })
                .collect();
            (items, parent(&board))
        };
    let project_dir = project.map_or(dir, Path::to_path_buf);
    let vars = erc_kicad::libtable::KicadVars::new(&project_dir, opts.config.as_deref());
    let var = |n: &str| vars.get(n);
    let mut footprints = Vec::new();
    for (source, reference, f) in items {
        progress(reference.as_deref().unwrap_or(&f.footprint.lib_id));
        footprints.push(analyze(
            source,
            reference,
            &f,
            &project_dir,
            &var,
            &cache,
            opts,
        ));
    }
    Ok(ModelRun {
        target: target.to_path_buf(),
        project_dir,
        footprints,
    })
}

impl ModelRun {
    /// Exit code 1: a warning or an error on any footprint; suggestions (no model, not in mm) do not fail the run
    pub fn is_ok(&self) -> bool {
        self.footprints
            .iter()
            .flat_map(|f| &f.findings)
            .all(|f| !matches!(f.severity, Severity::Error | Severity::Warning))
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("serialises")
    }

    /// A block per footprint: each model's file, what it holds, its size, height and centre, how it sits against
    /// the courtyard and the pads, then the findings; `details`: every pad's coverage and every reader warning
    pub fn to_text_color(&self, details: bool) -> String {
        use anstyle::{AnsiColor, Style};
        use std::fmt::Write as _;
        let dim = Style::new().dimmed();
        let bold = Style::new().bold();
        let sev = |s: Severity| match s {
            Severity::Error => AnsiColor::Red.on_default().bold(),
            Severity::Warning => AnsiColor::Yellow.on_default().bold(),
            Severity::Suggestion => AnsiColor::Cyan.on_default(),
            Severity::Info => Style::new().dimmed(),
        };
        let mut out = String::new();
        let mut counts: HashMap<&'static str, usize> = HashMap::new();
        for f in &self.footprints {
            let name = match &f.reference {
                Some(r) => format!("{r}  {}", f.lib_id),
                None => f.lib_id.clone(),
            };
            let _ = writeln!(out, "{bold}{name}{bold:#}  {dim}{}{dim:#}", f.source);
            if f.models.is_empty() {
                let _ = writeln!(out, "  {dim}no model{dim:#}");
            }
            for (i, m) in f.models.iter().enumerate() {
                let hidden = if m.entry.hide { " (hidden)" } else { "" };
                let _ = writeln!(out, "  model {}{hidden}", m.entry.path);
                let e = &m.entry;
                if e.offset != Default::default()
                    || e.rotate != Default::default()
                    || e.scale != erc_model::layout::Xyz::new(1.0, 1.0, 1.0)
                {
                    let xyz = |v: &erc_model::layout::Xyz| format!("{} {} {}", v.x, v.y, v.z);
                    let _ = writeln!(
                        out,
                        "    {dim}offset{dim:#} {}  {dim}rotate{dim:#} {}  {dim}scale{dim:#} {}",
                        xyz(&e.offset),
                        xyz(&e.rotate),
                        xyz(&e.scale)
                    );
                }
                match &m.resolved {
                    Resolved::Found { path, vars } => {
                        let via = if vars.is_empty() {
                            String::new()
                        } else {
                            format!("  {dim}through {}{dim:#}", vars.join(", "))
                        };
                        let _ = writeln!(out, "    {dim}file{dim:#}      {}{via}", path.display());
                    }
                    Resolved::UnknownVar { var } => {
                        let _ = writeln!(out, "    {dim}file{dim:#}      ${{{var}}} is not set");
                    }
                    Resolved::NotFound { path } => {
                        let _ =
                            writeln!(out, "    {dim}file{dim:#}      none at {}", path.display());
                    }
                }
                if let Some(err) = &m.read_error {
                    let _ = writeln!(out, "    {dim}read{dim:#}      {err}");
                }
                if let Some(a) = &m.analysis {
                    write_analysis(&mut out, a, f.pads_centre, details);
                }
                for x in f.findings.iter().filter(|x| x.model == Some(i)) {
                    let st = sev(x.severity);
                    let _ = writeln!(out, "    {st}{}{st:#} {}", x.check, x.message);
                    *counts.entry(x.check).or_default() += 1;
                }
            }
            for x in f.findings.iter().filter(|x| x.model.is_none()) {
                let st = sev(x.severity);
                let _ = writeln!(out, "  {st}{}{st:#} {}", x.check, x.message);
                *counts.entry(x.check).or_default() += 1;
            }
        }
        let models: usize = self.footprints.iter().map(|f| f.models.len()).sum();
        let _ = write!(
            out,
            "{} footprint{}, {models} model{}",
            self.footprints.len(),
            if self.footprints.len() == 1 { "" } else { "s" },
            if models == 1 { "" } else { "s" }
        );
        let mut counts: Vec<_> = counts.into_iter().collect();
        counts.sort();
        if counts.is_empty() {
            let _ = writeln!(out, ", no findings");
        } else {
            let list: Vec<String> = counts.iter().map(|(c, n)| format!("{c} {n}")).collect();
            let _ = writeln!(out, ", findings: {}", list.join(", "));
        }
        out
    }
}

fn write_analysis(out: &mut String, a: &Analysis, pads_centre: Option<[f64; 2]>, details: bool) {
    use anstyle::Style;
    use std::fmt::Write as _;
    let dim = Style::new().dimmed();
    let unit = if (a.unit_mm - 1.0).abs() < 1e-12 {
        a.unit.clone()
    } else {
        format!("{} ({} mm)", a.unit, a.unit_mm)
    };
    let _ = writeln!(
        out,
        "    {dim}read{dim:#}      {unit}, {} part{}, {} faces ({} meshed), {} triangles",
        a.parts,
        if a.parts == 1 { "" } else { "s" },
        a.faces,
        a.faces_meshed,
        a.triangles
    );
    if !a.warnings.is_empty() {
        if details {
            for w in &a.warnings {
                let _ = writeln!(out, "    {dim}warning{dim:#}   {w}");
            }
        } else {
            let _ = writeln!(
                out,
                "    {dim}warnings{dim:#}  {} (--details lists them)",
                a.warnings.len()
            );
        }
    }
    let Some(e) = &a.extents else {
        let _ = writeln!(out, "    {dim}nothing meshed{dim:#}");
        return;
    };
    let _ = writeln!(
        out,
        "    {dim}size{dim:#}      {} x {} x {} mm  {dim}x {}..{}  y {}..{}  z {}..{} (y up){dim:#}",
        Mm(e.size[0]),
        Mm(e.size[1]),
        Mm(e.size[2]),
        Mm(e.min[0]),
        Mm(e.max[0]),
        Mm(e.min[1]),
        Mm(e.max[1]),
        Mm(e.min[2]),
        Mm(e.max[2])
    );
    let depth = if e.depth >= 0.0005 {
        format!(", {} mm below it", Mm(e.depth))
    } else {
        String::new()
    };
    let _ = writeln!(
        out,
        "    {dim}height{dim:#}    {} mm above the board{depth}",
        Mm(e.height)
    );
    match pads_centre {
        Some(p) => {
            let (dx, dy) = (e.centre[0] - p[0], e.centre[1] - p[1]);
            let _ = writeln!(
                out,
                "    {dim}centre{dim:#}    {}, {}  {dim}the pads' {}, {}: off by {}, {}{dim:#}",
                Mm(e.centre[0]),
                Mm(e.centre[1]),
                Mm(p[0]),
                Mm(p[1]),
                Mm(dx),
                Mm(dy)
            );
        }
        None => {
            let _ = writeln!(
                out,
                "    {dim}centre{dim:#}    {}, {}",
                Mm(e.centre[0]),
                Mm(e.centre[1])
            );
        }
    }
    match &a.courtyard {
        Some(c) if c.overhang > 0.0 => {
            let at = c
                .worst
                .map_or(String::new(), |w| format!(" at {}, {}", Mm(w[0]), Mm(w[1])));
            let _ = writeln!(
                out,
                "    {dim}courtyard{dim:#} {} mm out{at}",
                Mm(c.overhang)
            );
        }
        Some(_) => {
            let _ = writeln!(out, "    {dim}courtyard{dim:#} inside");
        }
        None => {
            let _ = writeln!(out, "    {dim}courtyard{dim:#} none to hold it against");
        }
    }
    if let Some(l) = &a.leads {
        let under = l.pads.iter().filter(|p| p.covered > 0.0).count();
        let _ = writeln!(
            out,
            "    {dim}leads{dim:#}     {under} of {} pads under a lead, {} of {} mm² off the pads  {dim}(the bottom {:.2} mm, z {}..{}){dim:#}",
            l.pads.len(),
            Mm(l.off_pads),
            Mm(l.area),
            l.slice[1] - l.slice[0],
            Mm(l.slice[0]),
            Mm(l.slice[1])
        );
        if details {
            for p in &l.pads {
                let _ = writeln!(
                    out,
                    "      {dim}pad{dim:#} {:<4} {:5.1} % of {} mm² under a lead",
                    p.number,
                    p.fraction() * 100.0,
                    Mm(p.area)
                );
            }
        }
    }
}

/// A length (or an area) to the micrometre, never `-0.000`
struct Mm(f64);

impl std::fmt::Display for Mm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let v = (self.0 * 1000.0).round() / 1000.0;
        write!(f, "{:.3}", if v == 0.0 { 0.0 } else { v })
    }
}

/// The directory a footprint's model paths and `KIPRJMOD` resolve against, as `berc fp model` takes it: a board's
/// directory, a library footprint's project, a `.kicad_mod`'s library's parent (the folder beside a `.pretty`)
pub fn project_dir(source: &super::FootprintSource) -> PathBuf {
    use super::FootprintSource;
    let parent = |p: &Path| {
        p.parent()
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
    };
    match source {
        FootprintSource::File(file) => {
            let lib = parent(file);
            if lib.extension().is_some_and(|e| e == "pretty") {
                parent(&lib)
            } else {
                lib
            }
        }
        FootprintSource::Board { board, .. } => parent(board),
        FootprintSource::Library { project, .. } if project.is_file() => parent(project),
        FootprintSource::Library { project, .. } => project.clone(),
    }
}

/// A footprint's models for a 3D view: the analysis of every entry, and the model each entry read, in the order of
/// [`FootprintModels::models`] (`None` where the file was not found; the error where it did not read). Place a
/// model with [`placement`] of its entry.
pub struct ViewModels {
    pub report: FootprintModels,
    pub models: Vec<Option<Arc<Result<erc_step::Model, String>>>>,
}

/// Reads and analyses the models of `sourced` for a view, paths resolved as [`project_dir`] and `opts.config` say
pub fn for_view(sourced: &super::Sourced, opts: &ModelOptions) -> ViewModels {
    let dir = project_dir(&sourced.source);
    let vars = erc_kicad::libtable::KicadVars::new(&dir, opts.config.as_deref());
    let var = |n: &str| vars.get(n);
    let cache = ModelCache::default();
    let report = analyze(
        sourced.footprint.footprint.lib_id.clone(),
        None,
        &sourced.footprint,
        &dir,
        &var,
        &cache,
        opts,
    );
    let models = report
        .models
        .iter()
        .map(|m| match &m.resolved {
            Resolved::Found { path, .. } => Some(cache.get(path, &opts.read)),
            _ => None,
        })
        .collect();
    ViewModels { report, models }
}

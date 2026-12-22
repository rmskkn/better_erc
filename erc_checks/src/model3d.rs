//! A footprint's 3D models against the footprint, what `berc fp model` and the checks `LIB-22` to `LIB-26` judge by:
//! each `(model ...)` entry's file found ([`erc_kicad::model3d`]), read ([`erc_step`]) and placed as KiCad places it,
//! then measured: its extents and height above the board, its centre against the pads', how far it sticks out of the
//! courtyard, and whether its leads land on the pads.
//!
//! **The frame** is KiCad's 3D frame of the footprint: x right, y up, z up out of the board, the origin at the
//! footprint's origin on the board's surface. It is the frame the model's `offset` is written in. A footprint's own
//! 2D frame has y down, so a pad at `(x, y)` there is at `(x, -y)` here.
//!
//! **KiCad's transform** from the model's frame into the footprint's ([`placement`]): the `scale`, then the
//! rotation about x, y and z, each by the negated `rotate` angle, then the `offset` in mm. On a board
//! ([`board_placement`]) the footprint frame is then flipped about the x axis for a footprint on the back, turned by
//! the footprint's rotation about z, and moved to its position (`(x, -y)` of the board's coordinates) on the
//! board's top or bottom surface. `kicad-cli pcb export step` pins this down in the tests.

use crate::Severity;
use crate::libraries::{OVERHANG_MAX_MM, in_millimetres};
use erc_analysis::outline::{self, Item, Kind, P};
use erc_kicad::model3d::{self, ModelPath};
use erc_model::LocalFootprint;
use erc_model::layout::{Footprint, ModelEntry, Pad, Side};
use erc_step::{Transform, Vec3};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// How thick a slice of the model's bottom counts as its leads, mm
pub const SLICE_MM: f64 = 0.2;

/// The rotation about one axis by `deg` degrees, exact at multiples of 90°
fn sin_cos(deg: f64) -> (f64, f64) {
    let d = deg.rem_euclid(360.0);
    if d.fract() == 0.0 && (d as i64) % 90 == 0 {
        return match d as i64 {
            0 => (0.0, 1.0),
            90 => (1.0, 0.0),
            180 => (0.0, -1.0),
            _ => (-1.0, 0.0),
        };
    }
    d.to_radians().sin_cos()
}

fn linear(rot: [[f64; 3]; 3]) -> Transform {
    Transform {
        rot,
        translation: [0.0; 3],
    }
}

fn rot_x(deg: f64) -> Transform {
    let (s, c) = sin_cos(deg);
    linear([[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]])
}

fn rot_y(deg: f64) -> Transform {
    let (s, c) = sin_cos(deg);
    linear([[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]])
}

fn rot_z(deg: f64) -> Transform {
    let (s, c) = sin_cos(deg);
    linear([[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]])
}

/// KiCad's transform of a model entry: the model's own frame (mm) into the footprint's 3D frame. Not rigid when
/// the scale is other than 1.
pub fn placement(e: &ModelEntry) -> Transform {
    let scale = linear([
        [e.scale.x, 0.0, 0.0],
        [0.0, e.scale.y, 0.0],
        [0.0, 0.0, e.scale.z],
    ]);
    let r = rot_z(-e.rotate.z)
        .compose(&rot_y(-e.rotate.y))
        .compose(&rot_x(-e.rotate.x))
        .compose(&scale);
    Transform {
        translation: [e.offset.x, e.offset.y, e.offset.z],
        ..r
    }
}

/// The footprint's 3D frame into the board's 3D frame of `kicad-cli pcb export step` with the board's origin as
/// the output's (`--user-origin 0x0mm`): x right, y up (the board's y negated), z up. `surface_z` is the board
/// surface the footprint sits on: the top for a footprint on the front, the bottom for one on the back.
pub fn board_placement(f: &Footprint, surface_z: f64) -> Transform {
    let flip = match f.side {
        Side::Front => Transform::IDENTITY,
        Side::Back => rot_x(180.0),
    };
    let r = rot_z(f.rotation).compose(&flip);
    Transform {
        translation: [f.at.x as f64 / 1e6, -(f.at.y as f64) / 1e6, surface_z],
        ..r
    }
}

/// Settings of an analysis
#[derive(Clone, Debug)]
pub struct ModelOptions {
    pub read: erc_step::Options,
    /// KiCad's configuration directory for `kicad_common.json` ([`erc_kicad::libtable::kicad_config_dir`]); `None`:
    /// the process environment, `KIPRJMOD` and the stock directories only
    pub config: Option<PathBuf>,
    /// The bottom slice taken as the leads, mm ([`SLICE_MM`])
    pub slice_mm: f64,
}

impl Default for ModelOptions {
    fn default() -> Self {
        ModelOptions {
            read: erc_step::Options {
                // A tenth of what a land pattern is drawn to is plenty for extents and the leads' footprint
                tolerance_mm: 0.02,
                ..erc_step::Options::default()
            },
            config: erc_kicad::libtable::kicad_config_dir(),
            slice_mm: SLICE_MM,
        }
    }
}

/// Where a model entry's path led
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Resolved {
    /// The file, and the `${VAR}`s substituted to get there
    Found { path: PathBuf, vars: Vec<String> },
    /// A `${VAR}` nothing sets
    UnknownVar { var: String },
    /// No file at the expanded path (nor a `.step` or `.stp` beside a `.wrl`)
    NotFound { path: PathBuf },
}

impl From<ModelPath> for Resolved {
    fn from(p: ModelPath) -> Resolved {
        match p {
            ModelPath::Found { path, vars } => Resolved::Found { path, vars },
            ModelPath::UnknownVar(var) => Resolved::UnknownVar { var },
            ModelPath::NotFound(path) => Resolved::NotFound { path },
        }
    }
}

/// A box in the footprint's 3D frame, mm
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Extents {
    pub min: Vec3,
    pub max: Vec3,
    pub size: Vec3,
    /// How far the model rises above the board surface (its top, 0 when it is all below)
    pub height: f64,
    /// How far it reaches below the board surface (THT leads), 0 when it does not
    pub depth: f64,
    /// The middle of the box in x and y
    pub centre: [f64; 2],
}

/// The model against the courtyard
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CourtyardFit {
    /// How far the model reaches out of the courtyard, mm; 0 when it is all inside
    pub overhang: f64,
    /// The model's point furthest out, in x and y, when it reaches out
    pub worst: Option<[f64; 2]>,
}

/// The model's leads against the pads' copper: its bottom slice; of a model that reaches further below the board than
/// that slice is thick (through-hole leads, a shell's tabs), what is below the board for a pad with a hole and what
/// is at the board's surface for the others
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Leads {
    /// Where the leads are looked for, z from and to (mm in the footprint frame)
    pub slice: [f64; 2],
    /// The model there, seen from below, mm²
    pub area: f64,
    /// Of that, not over any pad, mm²
    pub off_pads: f64,
    /// Each copper pad on the front, in the footprint's order
    pub pads: Vec<PadLeads>,
    /// The size of the grid the areas are counted on, mm
    pub resolution: f64,
}

/// One pad's copper and how much of it the leads cover
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PadLeads {
    pub number: String,
    /// Whether it has a hole
    pub drilled: bool,
    /// The pad's copper, mm²
    pub area: f64,
    /// Of it, under a lead, mm²
    pub covered: f64,
}

impl PadLeads {
    /// The share of the pad under a lead, 0 to 1
    pub fn fraction(&self) -> f64 {
        if self.area > 0.0 {
            self.covered / self.area
        } else {
            0.0
        }
    }
}

/// What a model file holds, placed on its footprint
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Analysis {
    /// The file's length unit and its size in mm
    pub unit: String,
    pub unit_mm: f64,
    pub parts: usize,
    pub faces: usize,
    /// Faces with triangles; the others are in `warnings`
    pub faces_meshed: usize,
    pub triangles: usize,
    /// What the reader could not read as it should, each with its STEP entity
    pub warnings: Vec<String>,
    /// `None` when nothing was meshed
    pub extents: Option<Extents>,
    /// `None` without a courtyard or without a mesh
    pub courtyard: Option<CourtyardFit>,
    /// `None` without a mesh
    pub leads: Option<Leads>,
}

impl Analysis {
    /// How far the model reaches out of the courtyard, mm, when that is more than `max`
    pub fn out_of_courtyard(&self, max: f64) -> Option<f64> {
        self.courtyard
            .as_ref()
            .map(|c| c.overhang)
            .filter(|o| *o > max)
    }
}

/// The numbers of the copper pads that no lead of any shown model is over: a number with several pads (a shell, two
/// land patterns in one footprint) only when all of them are bare. `None` when a shown model was not found or not
/// wholly meshed, or none is shown: nothing to hold the pads against.
pub fn bare_pads(models: &[ModelReport]) -> Option<Vec<&str>> {
    let mut shown = Vec::new();
    for m in models.iter().filter(|m| !m.entry.hide) {
        let a = m.analysis.as_ref()?;
        if a.faces_meshed < a.faces {
            return None;
        }
        shown.push(a.leads.as_ref()?);
    }
    let first = shown.first()?;
    let covered: HashSet<&str> = shown
        .iter()
        .flat_map(|l| &l.pads)
        .filter(|p| p.covered > 0.0 || p.area == 0.0)
        .map(|p| p.number.as_str())
        .collect();
    let mut bare: Vec<&str> = Vec::new();
    for p in &first.pads {
        let number = p.number.as_str();
        if !covered.contains(number) && !bare.contains(&number) {
            bare.push(number);
        }
    }
    Some(bare)
}

/// One `(model ...)` entry of a footprint
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ModelReport {
    pub entry: ModelEntry,
    pub resolved: Resolved,
    /// The analysis, when the file was found and read
    pub analysis: Option<Analysis>,
    /// Why a file found could not be read
    pub read_error: Option<String>,
}

impl ModelReport {
    /// Why the STEP file found could not be read; `None` for one that was, and for a file of another format, which
    /// KiCad shows (VRML) and this reader does not know
    pub fn broken_step(&self) -> Option<&str> {
        let Resolved::Found { path, .. } = &self.resolved else {
            return None;
        };
        let step = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("step") || e.eq_ignore_ascii_case("stp"));
        self.read_error.as_deref().filter(|_| step)
    }
}

/// A finding on a footprint's models, by its catalogue id (`docs/checks.md`)
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ModelFinding {
    pub check: &'static str,
    pub severity: Severity,
    /// The model entry it is about (index into [`FootprintModels::models`]); `None` for the footprint
    pub model: Option<usize>,
    pub message: String,
}

/// A footprint and its models
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FootprintModels {
    /// The footprint's file, or the board and its reference
    pub source: String,
    pub reference: Option<String>,
    pub lib_id: String,
    /// The middle of the pads' copper, x and y in the footprint's 3D frame; `None` without copper pads
    pub pads_centre: Option<[f64; 2]>,
    pub models: Vec<ModelReport>,
    pub findings: Vec<ModelFinding>,
}

/// A model file as read, or why it could not be
pub type ReadModel = Arc<Result<erc_step::Model, String>>;

/// Model files read once per run: footprints of a library or a board share them, from several threads too
#[derive(Default)]
pub struct ModelCache {
    read: Mutex<HashMap<PathBuf, Arc<OnceLock<ReadModel>>>>,
}

impl ModelCache {
    /// The model in the file at `path`, read when first asked for
    pub fn get(&self, path: &Path, opts: &erc_step::Options) -> ReadModel {
        // The lock is held to find the file's slot, not while it is read
        let slot = self
            .read
            .lock()
            .expect("nothing panics while the slots are looked up")
            .entry(path.to_path_buf())
            .or_default()
            .clone();
        slot.get_or_init(|| Arc::new(erc_step::read_file(path, opts).map_err(|e| e.to_string())))
            .clone()
    }
}

/// A point of the footprint's 2D frame (y down) in its 3D frame (y up)
fn up(p: P) -> [f64; 2] {
    [p[0], -p[1]]
}

/// Whether `pad` puts copper on the front: an SMD or plated pad on `F.Cu` or every copper layer, not a hole without
/// copper, not one of the package's vias
fn front_copper(pad: &Pad, pads: &[Pad]) -> bool {
    pad.kind != "np_thru_hole"
        && !outline::is_via(pad, pads)
        && pad
            .layers
            .iter()
            .any(|l| l == "F.Cu" || l == "*.Cu" || l == "F&B.Cu")
}

/// Analyses every model entry of `f`, its paths resolved against `project_dir` with `var` answering each `${VAR}`
pub fn analyze(
    source: String,
    reference: Option<String>,
    f: &LocalFootprint,
    project_dir: &Path,
    var: &dyn Fn(&str) -> Option<String>,
    cache: &ModelCache,
    opts: &ModelOptions,
) -> FootprintModels {
    let pads: Vec<(&Pad, Vec<Vec<[f64; 2]>>)> = f
        .pads
        .iter()
        .filter(|p| front_copper(p, &f.pads))
        .map(|p| {
            let polys = outline::pad_copper(p)
                .into_iter()
                .map(|poly| poly.into_iter().map(up).collect())
                .collect();
            (p, polys)
        })
        .collect();
    let pads_centre = bbox2(pads.iter().flat_map(|(_, polys)| polys.iter().flatten()))
        .map(|(lo, hi)| [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]);
    let courtyard = courtyard_segments(f);
    let mut models = Vec::new();
    for entry in &f.footprint.models {
        let resolved: Resolved = model3d::resolve(&entry.path, project_dir, var).into();
        let (analysis, read_error) = match &resolved {
            Resolved::Found { path, .. } => match &*cache.get(path, &opts.read) {
                Ok(m) => (Some(analyse_one(m, entry, &pads, &courtyard, opts)), None),
                Err(e) => (None, Some(e.clone())),
            },
            _ => (None, None),
        };
        models.push(ModelReport {
            entry: entry.clone(),
            resolved,
            analysis,
            read_error,
        });
    }
    // A logo or a mounting hole needs no model: only a footprint with copper pads that is not board-only
    let wants_model = !pads.is_empty() && !f.footprint.attrs.board_only;
    let findings = findings(&models, wants_model);
    FootprintModels {
        source,
        reference,
        lib_id: f.footprint.lib_id.clone(),
        pads_centre,
        models,
        findings,
    }
}

fn bbox2<'a>(points: impl Iterator<Item = &'a [f64; 2]>) -> Option<([f64; 2], [f64; 2])> {
    let mut b: Option<([f64; 2], [f64; 2])> = None;
    for p in points {
        let (lo, hi) = b.get_or_insert((*p, *p));
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    b
}

/// The courtyard's outline as segments in the footprint's 3D frame: every courtyard shape, each closed one closed
fn courtyard_segments(f: &LocalFootprint) -> Vec<[[f64; 2]; 2]> {
    let mut out = Vec::new();
    for item in outline::items(f, outline::Margins::default()) {
        let (points, closed) = match item {
            Item::Area {
                kind: Kind::Courtyard,
                points,
                ..
            } => (points, true),
            Item::Line {
                kind: Kind::Courtyard,
                points,
                closed,
                ..
            } => (points, closed),
            _ => continue,
        };
        let pts: Vec<[f64; 2]> = points.into_iter().map(up).collect();
        for w in pts.windows(2) {
            out.push([w[0], w[1]]);
        }
        if closed && pts.len() > 2 {
            out.push([pts[pts.len() - 1], pts[0]]);
        }
    }
    out
}

/// The triangles of `m` placed by `entry`, in the footprint's 3D frame
fn placed_triangles(m: &erc_step::Model, entry: &ModelEntry) -> Vec<[Vec3; 3]> {
    let t = placement(entry);
    let mut out = Vec::new();
    for mesh in m
        .parts
        .iter()
        .flat_map(|p| &p.faces)
        .filter_map(|f| f.mesh.as_ref())
    {
        let pts: Vec<Vec3> = mesh.positions.iter().map(|p| t.apply_point(*p)).collect();
        for tri in &mesh.triangles {
            out.push(tri.map(|i| pts[i as usize]));
        }
    }
    out
}

fn analyse_one(
    m: &erc_step::Model,
    entry: &ModelEntry,
    pads: &[(&Pad, Vec<Vec<[f64; 2]>>)],
    courtyard: &[[[f64; 2]; 2]],
    opts: &ModelOptions,
) -> Analysis {
    let tris = placed_triangles(m, entry);
    let extents = extents(&tris);
    let courtyard =
        (!courtyard.is_empty() && !tris.is_empty()).then(|| courtyard_fit(&tris, courtyard));
    let leads = extents.map(|e| leads(&tris, e.min[2], opts.slice_mm, pads));
    Analysis {
        unit: m.unit.name.clone(),
        unit_mm: m.unit.mm,
        parts: m.parts.len(),
        faces: m.face_count(),
        faces_meshed: m
            .parts
            .iter()
            .flat_map(|p| &p.faces)
            .filter(|f| f.mesh.is_some())
            .count(),
        triangles: m.triangle_count(),
        warnings: m.warnings.iter().map(|w| w.to_string()).collect(),
        extents,
        courtyard,
        leads,
    }
}

fn extents(tris: &[[Vec3; 3]]) -> Option<Extents> {
    let first = tris.first()?[0];
    let (mut min, mut max) = (first, first);
    for p in tris.iter().flatten() {
        for k in 0..3 {
            min[k] = min[k].min(p[k]);
            max[k] = max[k].max(p[k]);
        }
    }
    Some(Extents {
        min,
        max,
        size: [max[0] - min[0], max[1] - min[1], max[2] - min[2]],
        height: max[2].max(0.0),
        depth: (-min[2]).max(0.0),
        centre: [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0],
    })
}

/// Even-odd: whether `p` is inside the loops the segments form, whatever order they come in
fn inside(p: [f64; 2], segments: &[[[f64; 2]; 2]]) -> bool {
    let mut odd = false;
    for [a, b] in segments {
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if p[0] < x {
                odd = !odd;
            }
        }
    }
    odd
}

fn segment_distance(p: [f64; 2], [a, b]: &[[f64; 2]; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (qx, qy) = (a[0] + t * dx - p[0], a[1] + t * dy - p[1]);
    (qx * qx + qy * qy).sqrt()
}

/// How far the model's outline seen from above reaches out of the courtyard: the furthest vertex outside it
fn courtyard_fit(tris: &[[Vec3; 3]], courtyard: &[[[f64; 2]; 2]]) -> CourtyardFit {
    let mut worst: Option<([f64; 2], f64)> = None;
    let mut seen = std::collections::HashSet::new();
    for p in tris.iter().flatten() {
        let q = [p[0], p[1]];
        if !seen.insert([q[0].to_bits(), q[1].to_bits()]) || inside(q, courtyard) {
            continue;
        }
        let d = courtyard
            .iter()
            .map(|s| segment_distance(q, s))
            .fold(f64::INFINITY, f64::min);
        // Points on the line itself are in
        if d > 1e-6 && worst.is_none_or(|(_, w)| d > w) {
            worst = Some((q, d));
        }
    }
    CourtyardFit {
        overhang: worst.map_or(0.0, |(_, d)| d),
        worst: worst.map(|(q, _)| q),
    }
}

/// The parts of a triangle with `lo <= z <= hi`, seen from below: a convex polygon in x and y, empty when none
fn clip_slab(tri: &[Vec3; 3], lo: f64, hi: f64) -> Vec<[f64; 2]> {
    fn clip(poly: Vec<Vec3>, keep: impl Fn(&Vec3) -> f64) -> Vec<Vec3> {
        let mut out = Vec::new();
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            let (da, db) = (keep(&a), keep(&b));
            if da >= 0.0 {
                out.push(a);
            }
            if (da >= 0.0) != (db >= 0.0) {
                let t = da / (da - db);
                out.push([0, 1, 2].map(|k| a[k] + t * (b[k] - a[k])));
            }
        }
        out
    }
    let poly = clip(tri.to_vec(), |p| hi - p[2]);
    let poly = clip(poly, |p| p[2] - lo);
    poly.into_iter().map(|p| [p[0], p[1]]).collect()
}

/// Whether `p` is inside the polygon (even-odd)
fn in_polygon(p: [f64; 2], poly: &[[f64; 2]]) -> bool {
    let mut odd = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if p[0] < x {
                odd = !odd;
            }
        }
    }
    odd
}

/// A grid of cells over a box: the leads and the pads are counted on it, each cell by its middle
struct Grid {
    lo: [f64; 2],
    cell: f64,
    w: usize,
    h: usize,
}

impl Grid {
    /// The cells whose middle is inside `poly`
    fn cells(&self, poly: &[[f64; 2]], mut each: impl FnMut(usize)) {
        let Some((lo, hi)) = bbox2(poly.iter()) else {
            return;
        };
        let x0 = (((lo[0] - self.lo[0]) / self.cell) - 0.5).floor().max(0.0) as usize;
        let y0 = (((lo[1] - self.lo[1]) / self.cell) - 0.5).floor().max(0.0) as usize;
        let x1 =
            ((((hi[0] - self.lo[0]) / self.cell) - 0.5).ceil().max(0.0) as usize).min(self.w - 1);
        let y1 =
            ((((hi[1] - self.lo[1]) / self.cell) - 0.5).ceil().max(0.0) as usize).min(self.h - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let c = [
                    self.lo[0] + (x as f64 + 0.5) * self.cell,
                    self.lo[1] + (y as f64 + 0.5) * self.cell,
                ];
                if in_polygon(c, poly) {
                    each(y * self.w + x);
                }
            }
        }
    }
}

/// The shadow of the model between two heights, seen from below: a polygon per triangle in reach
fn shadows(tris: &[[Vec3; 3]], [lo, hi]: [f64; 2]) -> Vec<Vec<[f64; 2]>> {
    tris.iter()
        .map(|t| clip_slab(t, lo, hi))
        .filter(|p| p.len() > 2)
        .collect()
}

/// The model's leads seen from below against each pad's copper: counted on a grid of at most 2000 cells a side
/// (0.005 mm cells for a package up to 10 mm). The leads are the bottom `slice_mm` from `z0`; when the model
/// reaches further than that below the board, they are what is below it for a drilled pad, and what is within
/// `slice_mm` of its surface for the others (the contacts of a receptacle whose shell has tabs through the board).
fn leads(tris: &[[Vec3; 3]], z0: f64, slice_mm: f64, pads: &[(&Pad, Vec<Vec<[f64; 2]>>)]) -> Leads {
    let through = z0 < -slice_mm;
    let slice = [z0, if through { slice_mm } else { z0 + slice_mm }];
    let (at_surface, below) = if through {
        (
            shadows(tris, [-slice_mm, slice_mm]),
            shadows(tris, [z0, -slice_mm]),
        )
    } else {
        (shadows(tris, slice), Vec::new())
    };
    let all = at_surface
        .iter()
        .chain(&below)
        .flatten()
        .chain(pads.iter().flat_map(|(_, polys)| polys.iter().flatten()));
    let Some((lo, hi)) = bbox2(all) else {
        return Leads {
            slice,
            area: 0.0,
            off_pads: 0.0,
            pads: Vec::new(),
            resolution: 0.0,
        };
    };
    let span = (hi[0] - lo[0]).max(hi[1] - lo[1]);
    let cell = (span / 2000.0).max(0.005);
    let grid = Grid {
        lo,
        cell,
        w: ((hi[0] - lo[0]) / cell).ceil() as usize + 1,
        h: ((hi[1] - lo[1]) / cell).ceil() as usize + 1,
    };
    let mask = |shadows: &[Vec<[f64; 2]>]| {
        let mut cells = vec![false; grid.w * grid.h];
        for s in shadows {
            grid.cells(s, |i| cells[i] = true);
        }
        cells
    };
    let (at_surface, below) = (mask(&at_surface), mask(&below));
    let mut on_pad = vec![false; grid.w * grid.h];
    let a = cell * cell;
    let mut out = Vec::new();
    for (pad, polys) in pads {
        let mut mine = std::collections::HashSet::new();
        for poly in polys {
            grid.cells(poly, |i| {
                mine.insert(i);
            });
        }
        let drilled = pad.drill.is_some();
        let lead = if through && drilled {
            &below
        } else {
            &at_surface
        };
        let covered = mine.iter().filter(|i| lead[**i]).count();
        for i in &mine {
            on_pad[*i] = true;
        }
        out.push(PadLeads {
            number: pad.number.clone(),
            drilled,
            area: mine.len() as f64 * a,
            covered: covered as f64 * a,
        });
    }
    let lead = |i: usize| at_surface[i] || below[i];
    let total = (0..on_pad.len()).filter(|i| lead(*i)).count();
    let off = (0..on_pad.len())
        .filter(|i| lead(*i) && !on_pad[*i])
        .count();
    Leads {
        slice,
        area: total as f64 * a,
        off_pads: off as f64 * a,
        pads: out,
        resolution: cell,
    }
}

/// Whether a value is a whole multiple of 90° (to a millionth of a degree)
fn right_angle(deg: f64) -> bool {
    let d = erc_model::footprint::deg360(deg);
    (d / 90.0).fract().abs() < 1e-9
}

/// The findings on a footprint's models (`LIB-22` to `LIB-28`)
fn findings(models: &[ModelReport], wants_model: bool) -> Vec<ModelFinding> {
    let mut out = Vec::new();
    let mut push = |check, severity, model, message: String| {
        out.push(ModelFinding {
            check,
            severity,
            model,
            message,
        })
    };
    if wants_model && models.iter().all(|m| m.entry.hide) {
        let message = if models.is_empty() {
            "no 3D model".to_string()
        } else {
            "every 3D model is hidden".to_string()
        };
        push("LIB-28", Severity::Suggestion, None, message);
    }
    for (i, m) in models.iter().enumerate() {
        let e = &m.entry;
        match &m.resolved {
            Resolved::UnknownVar { var } => push(
                "LIB-22",
                Severity::Warning,
                Some(i),
                format!("model file not found: ${{{var}}} is not set"),
            ),
            Resolved::NotFound { path } => push(
                "LIB-22",
                Severity::Warning,
                Some(i),
                format!("model file not found: {}", path.display()),
            ),
            Resolved::Found { .. } => {}
        }
        if let Some(err) = m.broken_step() {
            push(
                "LIB-22",
                Severity::Warning,
                Some(i),
                format!("model file not read: {err}"),
            );
        }
        if [e.scale.x, e.scale.y, e.scale.z]
            .iter()
            .any(|s| (s - 1.0).abs() > 1e-9)
        {
            push(
                "LIB-25",
                Severity::Warning,
                Some(i),
                format!(
                    "scaled by {} {} {}: the model is not the package's size",
                    e.scale.x, e.scale.y, e.scale.z
                ),
            );
        }
        if ![e.rotate.x, e.rotate.y, e.rotate.z]
            .iter()
            .all(|d| right_angle(*d))
        {
            push(
                "LIB-27",
                Severity::Warning,
                Some(i),
                format!(
                    "turned by {}° {}° {}°: not a multiple of 90°",
                    e.rotate.x, e.rotate.y, e.rotate.z
                ),
            );
        }
        let Some(a) = &m.analysis else {
            continue;
        };
        if !in_millimetres(a.unit_mm) {
            push(
                "LIB-26",
                Severity::Suggestion,
                Some(i),
                format!("written in {} (read as {} mm each)", a.unit, a.unit_mm),
            );
        }
        if let Some(overhang) = a.out_of_courtyard(OVERHANG_MAX_MM) {
            push(
                "LIB-23",
                Severity::Warning,
                Some(i),
                format!("reaches {overhang:.3} mm out of the courtyard"),
            );
        }
    }
    let bare = bare_pads(models).unwrap_or_default();
    if !bare.is_empty() {
        let mut shown = (0..models.len()).filter(|i| !models[*i].entry.hide);
        // Two models share the footprint's leads between them: the finding is the footprint's then
        let only = shown.next().filter(|_| shown.next().is_none());
        push(
            "LIB-24",
            Severity::Warning,
            only,
            format!(
                "no lead on pad{} {}",
                if bare.len() == 1 { "" } else { "s" },
                bare.join(", ")
            ),
        );
    }
    out
}

/// The copper of each pad on the front, in the footprint's 3D frame (y up): its number and its outline polygons
pub fn front_pad_copper(f: &LocalFootprint) -> Vec<(String, Vec<Vec<[f64; 2]>>)> {
    f.pads
        .iter()
        .filter(|p| front_copper(p, &f.pads))
        .map(|p| {
            let polys = outline::pad_copper(p)
                .into_iter()
                .map(|poly| poly.into_iter().map(up).collect())
                .collect();
            (p.number.clone(), polys)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::layout::Xyz;

    fn close(a: Vec3, b: Vec3) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9)
    }

    fn entry(offset: [f64; 3], scale: [f64; 3], rotate: [f64; 3]) -> ModelEntry {
        let x = |v: [f64; 3]| Xyz::new(v[0], v[1], v[2]);
        ModelEntry {
            offset: x(offset),
            scale: x(scale),
            rotate: x(rotate),
            ..ModelEntry::default()
        }
    }

    /// What kicad-cli 10 made of a box from (0, 0, 0) to (3, 2, 1) under each single setting
    #[test]
    fn placement_matches_kicad_per_axis() {
        let corner = [3.0, 2.0, 1.0];
        let t = |e: ModelEntry| placement(&e).apply_point(corner);
        assert!(close(
            t(entry([1.0, 2.0, 3.0], [1.0; 3], [0.0; 3])),
            [4.0, 4.0, 4.0]
        ));
        // rotate z 90: the box lands at x 0..2, y -3..0
        assert!(close(
            t(entry([0.0; 3], [1.0; 3], [0.0, 0.0, 90.0])),
            [2.0, -3.0, 1.0]
        ));
        // rotate x 90: y 0..1, z -2..0
        assert!(close(
            t(entry([0.0; 3], [1.0; 3], [90.0, 0.0, 0.0])),
            [3.0, 1.0, -2.0]
        ));
        // rotate y 90: x -1..0, z 0..3
        assert!(close(
            t(entry([0.0; 3], [1.0; 3], [0.0, 90.0, 0.0])),
            [-1.0, 2.0, 3.0]
        ));
        assert!(close(
            t(entry([0.0; 3], [2.0, 1.0, 1.0], [0.0; 3])),
            [6.0, 2.0, 1.0]
        ));
    }

    #[test]
    fn courtyard_inside_and_distance() {
        let sq = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]];
        let segs: Vec<[[f64; 2]; 2]> = (0..4).map(|i| [sq[i], sq[(i + 1) % 4]]).collect();
        assert!(inside([1.0, 1.0], &segs));
        assert!(!inside([3.0, 1.0], &segs));
        let tris = [[[1.0, 1.0, 0.0], [2.5, 1.0, 0.0], [1.0, 1.5, 0.0]]];
        let fit = courtyard_fit(&tris, &segs);
        assert!((fit.overhang - 0.5).abs() < 1e-12);
        assert_eq!(fit.worst, Some([2.5, 1.0]));
    }

    /// A box as triangles
    fn cuboid(lo: Vec3, hi: Vec3) -> Vec<[Vec3; 3]> {
        let at = |i: usize| [0, 1, 2].map(|k| if (i >> k) & 1 == 1 { hi[k] } else { lo[k] });
        let quads = [
            [0, 1, 3, 2],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 3, 7, 5],
        ];
        quads
            .iter()
            .flat_map(|[a, b, c, d]| [[at(*a), at(*b), at(*c)], [at(*a), at(*c), at(*d)]])
            .collect()
    }

    /// A receptacle with a contact on the surface, a short pin and a long peg through the board: each pad is held
    /// against its own depth, not against the peg's tip
    #[test]
    fn leads_at_two_depths() {
        let text = r#"(footprint "Mixed" (version 20240108) (generator "pcbnew") (layer "F.Cu")
  (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu" "F.Mask"))
  (pad "2" thru_hole circle (at 3 0) (size 1 1) (drill 0.6) (layers "*.Cu" "*.Mask"))
  (pad "3" thru_hole circle (at 6 0) (size 1 1) (drill 0.6) (layers "*.Cu" "*.Mask")))"#;
        let (f, _) = erc_kicad::footprint::read(text, "Mixed.kicad_mod").unwrap();
        let copper: Vec<(&Pad, Vec<Vec<[f64; 2]>>)> =
            f.pads.iter().map(|p| (p, outline::pad_copper(p))).collect();
        let mut tris = cuboid([-0.3, -0.3, 0.0], [0.3, 0.3, 0.1]);
        tris.extend(cuboid([2.8, -0.2, -1.0], [3.2, 0.2, 1.0]));
        tris.extend(cuboid([8.8, -0.2, -3.0], [9.2, 0.2, 1.0]));
        // The body rests on the board over pad 3, which has no pin through it
        tris.extend(cuboid([5.0, -1.0, 0.0], [9.5, 1.0, 4.0]));
        let covered: Vec<bool> = leads(&tris, -3.0, SLICE_MM, &copper)
            .pads
            .iter()
            .map(|p| p.covered > 0.0)
            .collect();
        assert_eq!(covered, [true, true, false]);
    }

    #[test]
    fn slab_clipping() {
        let tri = [[0.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 1.0, 1.0]];
        assert_eq!(clip_slab(&tri, 2.0, 3.0).len(), 0);
        assert_eq!(clip_slab(&tri, -1.0, 2.0).len(), 3);
        assert_eq!(clip_slab(&tri, 0.0, 0.5).len(), 3);
        assert_eq!(clip_slab(&tri, 0.25, 0.5).len(), 4);
    }

    #[test]
    fn right_angles() {
        assert!(right_angle(-90.0) && right_angle(270.0) && right_angle(0.0));
        assert!(!right_angle(45.0) && !right_angle(90.5));
    }
}

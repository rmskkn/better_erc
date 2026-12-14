//! A sheet's blocks, the nets and buses between them, and a placement to start from (`TOOL-22`): what
//! `berc arrange` shows and what `DRAW-39` and `DRAW-58` report from. Passes, each deterministic:
//!
//! 1. [`reduce`]: the sheet as blocks (ICs, connectors, sheet symbols, wired groups of more than a few parts) and
//!    the signal nets between them, each with the pieces it is drawn in.
//! 2. [`bundle`]: nets that travel together between the same blocks, as buses.
//! 3. [`columns`]: the blocks in columns, so that most nets run between neighbours, from left to right.
//! 4. [`ports`]: the blocks stacked in each column, and the pins of each sheet symbol ordered by their partners.
//! 5. [`route`]: each net between neighbours routed on the grid; one without a route keeps its labels.
//!
//! Passes 3 to 5 run from several starts, and the cheapest proposal is kept. Nothing is written into a design.

use crate::meta::Param;
use crate::{CheckMeta, Ctx};
use draw_check::Weights;
use erc_model::geometry::{Dir, Rect};
use erc_model::{PartId, Pt, SheetId};
use serde::Serialize;

mod bundle;
mod columns;
mod ports;
mod reduce;
mod route;
pub mod svg;

pub(crate) const PLACES_MAX: Param = Param {
    name: "drawing.arrange.places_max",
    default: 4.0,
    unit: "",
    doc: "most places (parts, sheet symbols, ports) a net may reach on its sheet and still be drawn as a wire or a \
          bus between blocks; a net to more places keeps its labels",
    choices: &[],
};

pub(crate) const BUS_MEMBERS: Param = Param {
    name: "drawing.arrange.bus_members",
    default: 3.0,
    unit: "",
    doc: "fewest nets travelling between the same blocks that make a bus",
    choices: &[],
};

pub(crate) const STARTS: Param = Param {
    name: "drawing.arrange.starts",
    default: 8.0,
    unit: "",
    doc: "placements a sheet's arrangement starts from: the drawing, the signal flow, the busiest block, then \
          shuffles of the drawing",
    choices: &[],
};

pub(crate) const PASSES: Param = Param {
    name: "drawing.arrange.passes",
    default: 12.0,
    unit: "",
    doc: "rounds of moving single blocks between columns from each start",
    choices: &[],
};

/// The settings every check that reads the arrangement declares
pub(crate) const PARAMS: [Param; 4] = [PLACES_MAX, BUS_MEMBERS, STARTS, PASSES];

/// Most blocks a sheet's placement moves: a bound on the time one sheet takes
const BLOCKS_MAX: usize = 200;

/// What an arrangement reads from the settings
#[derive(Clone, Copy, Debug)]
pub(crate) struct Settings {
    pub places_max: usize,
    pub bus_members: usize,
    pub starts: usize,
    pub passes: usize,
    /// `DRAW-52.parts_max`: a wired group of more parts is a block
    pub parts_max: usize,
    /// `DRAW-52.pins_max`: a part with more drawn pins is a block
    pub pins_max: usize,
    /// The router's weights, `DRAW-40`'s `drawing.route.*`
    pub weights: Weights,
}

impl Settings {
    /// The settings of a run, read through `meta`, a check that declares [`PARAMS`]
    pub(crate) fn of(cx: &Ctx, meta: &CheckMeta) -> Settings {
        let n = |p: &Param| cx.param(meta, p.name).max(0.0) as usize;
        let of = |id: &str| crate::meta::check(id).expect("a registered check").meta();
        let (small, route) = (of("DRAW-52"), of("DRAW-40"));
        let w = |name: &str| cx.param(route, name);
        Settings {
            places_max: n(&PLACES_MAX),
            bus_members: n(&BUS_MEMBERS).max(2),
            starts: n(&STARTS).max(1),
            passes: n(&PASSES),
            parts_max: cx.param(small, "parts_max").max(0.0) as usize,
            pins_max: cx.param(small, "pins_max").max(0.0) as usize,
            weights: Weights {
                len: w("drawing.route.w_len"),
                bend: w("drawing.route.w_bend"),
                cross: w("drawing.route.w_cross"),
                cross_near: w("drawing.route.w_cross_near"),
                step: ((w("drawing.route.step") * 1e6).round() as i64).max(1),
            },
        }
    }
}

/// What a block is
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockKind {
    /// An IC or a connector: a part with more pins than a small part, or one whose pins are for labels
    Part,
    /// Parts wired to each other, more of them than a small group
    Group,
    /// A sheet symbol: its pins may move to any side
    Sheet,
}

/// Something that stays where the nets meet it: an IC, a connector, a sheet symbol, a wired group of parts
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Block {
    pub kind: BlockKind,
    /// `U501`, `U1101`, `sheet Matrix`: its largest part, or the sheet
    pub name: String,
    /// The other parts of a group: `RN1101, RN1102`
    #[serde(skip_serializing_if = "String::is_empty")]
    pub with: String,
    #[serde(skip)]
    pub parts: Vec<PartId>,
    /// By index into the sheet's geometry: the symbols, or the one sheet symbol
    #[serde(skip)]
    pub symbols: Vec<usize>,
    #[serde(skip)]
    pub sheet: Option<usize>,
    /// The drawn extent: bodies, pins and the wires between them
    #[serde(serialize_with = "ser_rect")]
    pub rect: Rect,
}

impl Block {
    /// Whether the block's pins stay where its symbol has them
    pub fn fixed(&self) -> bool {
        self.kind != BlockKind::Sheet
    }
}

/// Which way a signal runs through a pin, as its electrical type says
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Flow {
    /// The block drives the net
    Out,
    /// The block reads the net
    In,
    /// Either, or the type does not say
    Both,
}

/// A pin of a block on a net
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Terminal {
    pub block: usize,
    #[serde(serialize_with = "ser_pt")]
    pub at: Pt,
    /// Which way a wire leaves the pin
    pub side: Dir,
    pub flow: Flow,
}

/// A signal net on a sheet that reaches two blocks or more
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SheetNet {
    /// Its label's name, or a pin's for a net without one
    pub name: String,
    /// The pins of blocks on it
    pub terminals: Vec<Terminal>,
    /// The blocks it reaches, sorted
    pub blocks: Vec<usize>,
    /// The sheet's ports (hierarchical labels drawn apart from a block) it reaches
    pub ports: usize,
    /// Places it reaches on the sheet: blocks, small parts, ports
    pub places: usize,
    /// Pieces it is drawn in that reach a block or a port, less one: the joins labels make between them
    pub joins: usize,
    /// Of those, the joins between pieces on one block (two pins of an IC joined by a label), which no placement
    /// of blocks wires
    pub inside: usize,
    /// Pairs of its blocks a drawn wire joins already
    #[serde(skip)]
    pub wired: Vec<(usize, usize)>,
    /// Every place of it on the sheet is on a drawn bus already
    pub on_bus: bool,
    /// Where one of its labels is, for a finding
    #[serde(skip)]
    pub label: Option<usize>,
}

/// Nets that travel together between the same blocks: a bus
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Bundle {
    /// The bus as KiCad names it: `XS[0..3]`, `{SPI_SCK SPI_MOSI SPI_MISO}`
    pub name: String,
    /// By index into the sheet's nets, in name order
    pub nets: Vec<usize>,
    /// The blocks every member reaches
    pub blocks: Vec<usize>,
    /// Whether the sheet's ports are among its places
    pub ports: bool,
    /// Drawn as a bus already
    pub on_bus: bool,
}

/// Where a sheet symbol's pins go: each side's pins from top to bottom
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PinOrder {
    pub block: usize,
    /// Net indices on the left side, top first
    pub left: Vec<usize>,
    /// Net indices on the right side, top first
    pub right: Vec<usize>,
}

/// One net of a proposal: wired, or kept on labels
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Drawn {
    pub net: usize,
    /// The wire's corners, one run per piece of wire; empty when the net keeps its labels
    #[serde(serialize_with = "ser_runs")]
    pub runs: Vec<Vec<Pt>>,
    /// Joins left to labels
    pub joins: usize,
}

/// A placement of a sheet's blocks
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Proposal {
    /// Block indices per column, left to right, each top to bottom
    pub columns: Vec<Vec<usize>>,
    /// Each block's place, by block index
    #[serde(serialize_with = "ser_rects")]
    pub at: Vec<Rect>,
    pub pins: Vec<PinOrder>,
    pub nets: Vec<Drawn>,
    /// Joins left to labels, over all nets
    pub joins: usize,
    /// The cost the proposal was chosen by: joins, then bends, length, crossings and flow against the columns
    pub cost: f64,
    /// Which start it came from
    pub start: String,
}

/// A sheet reduced to blocks and nets, and a placement that draws more of them as wires
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SheetPlan {
    /// The sheet file
    pub file: String,
    /// `/MCU/`
    pub path: String,
    #[serde(skip)]
    pub sheet: Option<SheetId>,
    /// The page, in nanometres
    pub page: (i64, i64),
    pub blocks: Vec<Block>,
    pub nets: Vec<SheetNet>,
    pub bundles: Vec<Bundle>,
    /// Joins labels make between blocks as drawn
    pub joins: usize,
    pub proposal: Proposal,
}

/// Every sheet of the board arranged, or the one named (its name in the parent sheet or its file, with or without
/// `.kicad_sch`)
pub fn arrange(cx: &Ctx, sheet: Option<&str>) -> Vec<SheetPlan> {
    let s = Settings::of(cx, super::draw_58::meta());
    arranged(cx, sheet, &s)
}

/// The sheets arranged with these settings
pub(crate) fn arranged(cx: &Ctx, sheet: Option<&str>, s: &Settings) -> Vec<SheetPlan> {
    let b = cx.board();
    cx.scenes()
        .iter()
        .filter(|scene| sheet.is_none_or(|want| named(cx, scene, want)))
        .map(|scene| {
            let r = reduce::reduce(cx, scene, s);
            let bundles = bundle::bundles(&r.nets, s);
            let page = scene.geometry.paper_size;
            let proposal = route::propose(&r.blocks, &r.nets, page, s);
            SheetPlan {
                file: scene.geometry.file.clone(),
                path: scene
                    .sheet
                    .map_or_else(|| "/".to_owned(), |id| b.sheet_path(id)),
                sheet: scene.sheet,
                page: scene.geometry.paper_size,
                joins: r.nets.iter().map(|n| n.joins).sum(),
                blocks: r.blocks,
                nets: r.nets,
                bundles,
                proposal,
            }
        })
        .collect()
}

/// Whether a scene is the sheet a person named
fn named(cx: &Ctx, scene: &erc_analysis::scene::Scene, want: &str) -> bool {
    let file = scene.geometry.file.as_str();
    let stem = file.strip_suffix(".kicad_sch").unwrap_or(file);
    let base = |f: &str| f.rsplit('/').next().unwrap_or(f).to_owned();
    let by_name = scene
        .sheet
        .is_some_and(|id| cx.board().sheet(id).name == want);
    by_name || file == want || stem == want || base(stem) == want || base(file) == want
}

fn ser_pt<S: serde::Serializer>(p: &Pt, s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq([mm(p.x), mm(p.y)])
}

fn ser_rect<S: serde::Serializer>(r: &Rect, s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq([mm(r.min.x), mm(r.min.y), mm(r.max.x), mm(r.max.y)])
}

fn ser_rects<S: serde::Serializer>(rs: &[Rect], s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(
        rs.iter()
            .map(|r| [mm(r.min.x), mm(r.min.y), mm(r.max.x), mm(r.max.y)]),
    )
}

fn ser_runs<S: serde::Serializer>(runs: &[Vec<Pt>], s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(
        runs.iter()
            .map(|r| r.iter().map(|p| [mm(p.x), mm(p.y)]).collect::<Vec<_>>()),
    )
}

/// Nanometres in millimetres, as a position on the sheet is written
fn mm(nm: i64) -> f64 {
    erc_analysis::scene::mm(nm)
}

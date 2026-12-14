//! A sheet's blocks placed and routed: inside the page, a bus as one line, blocks apart left where they are, wires
//! clear of every block and its name, and a preview that names what it draws.

use super::ports::{self, Area, GRID};
use super::{
    Block, BlockKind, Flow, Proposal, Settings, SheetNet, SheetPlan, Terminal, bundle, route, svg,
};
use erc_model::Pt;
use erc_model::geometry::{Dir, Rect};
use std::collections::BTreeSet;

/// A4, in nanometres
const PAGE: (i64, i64) = (297_000_000, 210_000_000);

/// `k` grid steps
fn g(k: i64) -> i64 {
    k * GRID
}

fn block(kind: BlockKind, name: &str, x: i64, y: i64, w: i64, h: i64) -> Block {
    Block {
        kind,
        name: name.to_owned(),
        with: String::new(),
        parts: Vec::new(),
        symbols: Vec::new(),
        sheet: None,
        rect: Rect::of(Pt::new(g(x), g(y)), Pt::new(g(x + w), g(y + h))),
    }
}

/// A net on pins of blocks, each at its block's left or right edge, `row` grid steps down from its top
fn net(name: &str, blocks: &[Block], pins: &[(usize, Dir, i64)]) -> SheetNet {
    let terminals: Vec<Terminal> = pins
        .iter()
        .map(|(b, side, row)| {
            let r = blocks[*b].rect;
            let x = if *side == Dir::Left { r.min.x } else { r.max.x };
            Terminal {
                block: *b,
                at: Pt::new(x, r.min.y + g(*row)),
                side: *side,
                flow: Flow::Both,
            }
        })
        .collect();
    let on: BTreeSet<usize> = pins.iter().map(|p| p.0).collect();
    let inside = pins.len() - on.len();
    SheetNet {
        name: name.to_owned(),
        terminals,
        blocks: on.iter().copied().collect(),
        ports: 0,
        places: on.len(),
        joins: pins.len() - 1,
        inside,
        wired: Vec::new(),
        on_bus: false,
        label: None,
    }
}

fn settings() -> Settings {
    Settings {
        places_max: 8,
        bus_members: 3,
        starts: 8,
        routed: 4,
        passes: 2,
        parts_max: 3,
        pins_max: 4,
        weights: draw_check::Weights {
            len: 1.0,
            bend: 2.0,
            cross: 4.0,
            cross_near: 8.0,
            step: GRID,
        },
    }
}

fn plan(blocks: Vec<Block>, nets: Vec<SheetNet>) -> SheetPlan {
    let s = settings();
    let bundles = bundle::bundles(&nets, &s);
    let proposal = route::propose(&blocks, &nets, &bundles, PAGE, &s);
    SheetPlan {
        file: "test.kicad_sch".to_owned(),
        path: "/".to_owned(),
        sheet: None,
        page: PAGE,
        joins: nets.iter().map(|n| n.joins).sum(),
        blocks,
        nets,
        bundles,
        proposal,
    }
}

/// Every placed block's zone, its name's band included, held by the usable area
fn held(p: &Proposal) -> bool {
    let area = Area::of(PAGE);
    p.at.iter().all(|r| area.holds(ports::zone(*r)))
}

fn on_grid(p: Pt) -> bool {
    p.x % GRID == 0 && p.y % GRID == 0
}

/// Two parts drawn below the page: placed inside its usable area, from the top, on the grid
#[test]
fn places_inside_the_usable_area() {
    let blocks = vec![
        block(BlockKind::Part, "U1", 10, 300, 16, 12),
        block(BlockKind::Part, "J1", 60, 320, 8, 12),
    ];
    let nets = vec![
        net("EN", &blocks, &[(0, Dir::Right, 4), (1, Dir::Left, 4)]),
        net("FAULT", &blocks, &[(0, Dir::Right, 6), (1, Dir::Left, 8)]),
    ];
    let p = plan(blocks, nets).proposal;
    assert_eq!(p.joins, 0);
    assert!(p.fits && held(&p), "{:?}", p.at);
    let area = Area::of(PAGE);
    assert!(p.extent.min.y <= area.frame.min.y + g(4), "{:?}", p.extent);
    for d in &p.nets {
        assert!(d.runs.iter().flatten().all(|q| on_grid(*q)), "{:?}", d.runs);
    }
}

/// A block larger than the page: the proposal says it does not fit, and the frame it needs
#[test]
fn says_when_it_cannot_fit() {
    let blocks = vec![
        block(BlockKind::Part, "U1", 0, 0, 240, 170),
        block(BlockKind::Part, "J1", 300, 0, 8, 12),
    ];
    let nets = vec![net("EN", &blocks, &[(0, Dir::Right, 4), (1, Dir::Left, 4)])];
    let plan = plan(blocks, nets);
    let p = &plan.proposal;
    assert!(!p.fits);
    assert!(
        p.needs.0 > p.frame.width() || p.needs.1 > p.frame.height(),
        "{:?}",
        p.needs
    );
    assert!(svg::render(&plan).contains("does not fit the frame: needs "));
}

/// Four related nets between two parts: one bus line with an entry at each pin, and no wire of their own
#[test]
fn a_bus_is_one_line() {
    let blocks = vec![
        block(BlockKind::Part, "U1", 10, 10, 16, 16),
        block(BlockKind::Part, "J1", 60, 10, 8, 16),
    ];
    let nets: Vec<SheetNet> = (0..4)
        .map(|k| {
            let name = format!("D{k}");
            net(
                &name,
                &blocks,
                &[(0, Dir::Right, 2 + 2 * k), (1, Dir::Left, 2 + 2 * k)],
            )
        })
        .collect();
    let plan = plan(blocks, nets);
    let p = &plan.proposal;
    assert_eq!(plan.bundles.len(), 1);
    assert_eq!(p.buses.len(), 1, "{:?}", p.buses);
    let bus = &p.buses[0];
    assert_eq!(bus.runs.len(), 1);
    assert_eq!(bus.spines.len(), 2);
    assert_eq!(bus.entries.len(), 8);
    assert_eq!(p.joins, 0);
    assert!(
        p.nets.iter().all(|d| d.runs.is_empty() && d.joins == 0),
        "{:?}",
        p.nets
    );
}

/// A block with no net to another takes no column: it stays where it is drawn, or moves into the page when it
/// lies outside
#[test]
fn blocks_apart_stay_put() {
    let mut blocks = vec![
        block(BlockKind::Part, "U1", 10, 10, 16, 12),
        block(BlockKind::Part, "J1", 60, 10, 8, 12),
        block(BlockKind::Part, "LOGO", 150, 40, 20, 10),
    ];
    let nets = vec![net("EN", &blocks, &[(0, Dir::Right, 4), (1, Dir::Left, 4)])];
    let p = plan(blocks.clone(), nets.clone()).proposal;
    assert_eq!(p.apart, [2]);
    assert_eq!(p.at[2], blocks[2].rect);
    assert!(p.columns.iter().flatten().all(|b| *b != 2));
    blocks[2] = block(BlockKind::Part, "LOGO", 150, 400, 20, 10);
    let p = plan(blocks, nets).proposal;
    assert_eq!(p.apart, [2]);
    assert!(held(&p), "{:?}", p.at);
}

/// Whether the segment `a`-`b` runs inside `z`, past its outline
fn enters(a: Pt, b: Pt, z: Rect) -> bool {
    let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
    let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
    x0 < z.max.x && x1 > z.min.x && y0 < z.max.y && y1 > z.min.y
}

/// Wires of three parts and a sheet: none runs on a block's outline, through its name, or within its clearance;
/// only the stub from a pin crosses its own block's zone
#[test]
fn wires_keep_clear_of_blocks() {
    let blocks = vec![
        block(BlockKind::Part, "U1", 10, 40, 16, 20),
        block(BlockKind::Part, "U2", 80, 10, 12, 12),
        block(BlockKind::Part, "J1", 80, 60, 8, 16),
        block(BlockKind::Sheet, "sheet Power", 40, 10, 16, 10),
    ];
    let nets = vec![
        net("EN", &blocks, &[(0, Dir::Right, 2), (1, Dir::Left, 2)]),
        net("FAULT", &blocks, &[(0, Dir::Right, 6), (2, Dir::Left, 4)]),
        net("TX", &blocks, &[(3, Dir::Left, 2), (0, Dir::Left, 4)]),
        net("RX", &blocks, &[(3, Dir::Right, 2), (1, Dir::Left, 6)]),
        net("CLK", &blocks, &[(3, Dir::Right, 4), (2, Dir::Left, 8)]),
        net("RESET", &blocks, &[(1, Dir::Right, 4), (2, Dir::Right, 4)]),
    ];
    let p = plan(blocks, nets).proposal;
    assert!(p.joins < 6, "{}", p.joins);
    let pins: BTreeSet<Pt> = p.tags.iter().map(|t| t.at).collect();
    let zones: Vec<Rect> = p.at.iter().map(|r| ports::zone(*r)).collect();
    for (r, z) in p.at.iter().zip(&zones) {
        assert!(
            z.min.y <= r.min.y - ports::CLEAR - ports::NAME_BAND,
            "{r:?} {z:?}"
        );
    }
    let runs = p
        .nets
        .iter()
        .flat_map(|d| &d.runs)
        .chain(p.buses.iter().flat_map(|b| &b.runs));
    for run in runs {
        for s in run.windows(2) {
            if pins.contains(&s[0]) || pins.contains(&s[1]) {
                continue;
            }
            for z in &zones {
                assert!(!enters(s[0], s[1], *z), "{:?} enters {z:?}", s);
            }
        }
    }
}

/// The preview names each pin inside its block, each wire and bus on its line, and each join left to a label at
/// its stub
#[test]
fn preview_names_what_it_draws() {
    let blocks = vec![
        block(BlockKind::Part, "U1", 10, 10, 16, 20),
        block(BlockKind::Part, "J1", 60, 10, 8, 20),
    ];
    let mut nets: Vec<SheetNet> = (0..4)
        .map(|k| {
            let name = format!("D{k}");
            net(
                &name,
                &blocks,
                &[(0, Dir::Right, 2 + 2 * k), (1, Dir::Left, 2 + 2 * k)],
            )
        })
        .collect();
    nets.push(net(
        "EN",
        &blocks,
        &[(0, Dir::Right, 12), (1, Dir::Left, 12)],
    ));
    // Two pins of one part joined by a label: no placement wires them
    nets.push(net(
        "VREF",
        &blocks,
        &[(0, Dir::Left, 4), (0, Dir::Left, 8)],
    ));
    let plan = plan(blocks, nets);
    assert_eq!(plan.proposal.labels.len(), 2, "{:?}", plan.proposal.labels);
    let svg = svg::render(&plan);
    let texts = |name: &str| svg.matches(&format!(">{name}</text>")).count();
    // At both pins, and on the wire
    assert_eq!(texts("EN"), 3, "{svg}");
    // At both pins of the bus's members
    assert_eq!(texts("D0"), 2, "{svg}");
    assert_eq!(texts("D[0..3]"), 1, "{svg}");
    // Each label's name at its stub, which ends past the clearance
    assert_eq!(texts("VREF"), 4, "{svg}");
    assert_eq!(svg.matches(r##"stroke="#b35c00""##).count(), 2, "{svg}");
    assert!(svg.contains(">U1</text>") && svg.contains(">J1</text>"));
}

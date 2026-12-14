//! Pass 1: a sheet reduced to its blocks and the signal nets between them, each net with the pieces it is drawn in

use super::{Block, BlockKind, Flow, Settings, SheetNet, Terminal};
use crate::Ctx;
use crate::draw::links::{Placed, groups, placed};
use erc_analysis::scene::{PinRef, Scene, SheetPinRef};
use erc_model::design::LabelKind;
use erc_model::geometry::Rect;
use erc_model::{EcadPinType, NetId, PartId, Pt};
use std::collections::{BTreeMap, BTreeSet};

/// A sheet's blocks and its nets between them
pub(super) struct Reduced {
    pub blocks: Vec<Block>,
    pub nets: Vec<SheetNet>,
}

/// What a net is known by on its sheet: the board's net where the sheet says it, else its label's name, else the
/// one tie it is
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum NetKey {
    Board(NetId),
    Name(String),
    Tie(usize),
}

/// What sits on each tie of a sheet
#[derive(Default)]
struct OnTie {
    /// Blocks with a pin on the tie, and those pins
    blocks: BTreeMap<usize, Vec<Terminal>>,
    /// Small groups with a pin on it
    small: BTreeSet<usize>,
    /// A hierarchical or global label with no part's pin: the sheet's port to the rest of the design
    port: bool,
}

pub(super) fn reduce(cx: &Ctx, scene: &Scene, s: &Settings) -> Reduced {
    let parts = placed(cx, scene);
    let (blocks, small_of) = blocks(cx, scene, &parts, s);
    let mut on: Vec<OnTie> = scene.ties.iter().map(|_| OnTie::default()).collect();
    let block_of_symbol: BTreeMap<usize, usize> = blocks
        .iter()
        .enumerate()
        .flat_map(|(i, b)| b.symbols.iter().map(move |s| (*s, i)))
        .collect();
    let g = scene.geometry;
    for (t, tie) in scene.ties.iter().enumerate() {
        for r in &tie.pins {
            let sym = &g.symbols[r.symbol];
            if sym.power {
                continue;
            }
            if let Some(b) = block_of_symbol.get(&r.symbol) {
                let pin = &sym.pins[r.pin];
                on[t].blocks.entry(*b).or_default().push(Terminal {
                    block: *b,
                    at: pin.at,
                    side: pin.outward,
                    flow: pin_flow(pin.etype),
                });
            } else if let Some(group) = small_of.get(&r.symbol) {
                on[t].small.insert(*group);
            }
        }
        for r in &tie.sheet_pins {
            let b = blocks
                .iter()
                .position(|b| b.sheet == Some(r.sheet))
                .expect("every sheet symbol is a block");
            let pin = &g.sheets[r.sheet].pins[r.pin];
            on[t].blocks.entry(b).or_default().push(Terminal {
                block: b,
                at: pin.at,
                side: pin.side,
                flow: shape_flow(&pin.shape),
            });
        }
        let interface = tie.labels.iter().any(|l| {
            matches!(
                g.labels[*l].kind,
                LabelKind::Hierarchical | LabelKind::Global
            )
        });
        on[t].port = interface && on[t].blocks.is_empty() && on[t].small.is_empty();
    }
    let keys = keys(cx, scene);
    let rails = rails(cx, scene, &keys);
    let mut by_net: BTreeMap<&NetKey, Vec<usize>> = BTreeMap::new();
    for (t, k) in keys.iter().enumerate() {
        by_net.entry(k).or_default().push(t);
    }
    let on_bus = bus_members(scene);
    let mut nets: Vec<SheetNet> = by_net
        .into_iter()
        .filter(|(k, _)| !rails.contains(*k))
        .filter_map(|(_, ties)| net(scene, &on, &ties, s, &on_bus))
        .collect();
    nets.sort_by(|a, b| erc_model::natural_cmp(&a.name, &b.name));
    Reduced { blocks, nets }
}

/// The blocks of a sheet, and the small group of each other symbol, by symbol index
fn blocks(
    cx: &Ctx,
    scene: &Scene,
    parts: &[Placed],
    s: &Settings,
) -> (Vec<Block>, BTreeMap<usize, usize>) {
    let classes = cx.classes();
    let b = cx.board();
    let mut out = Vec::new();
    let mut small_of = BTreeMap::new();
    for (gi, group) in groups(parts).into_iter().enumerate() {
        let members: Vec<&Placed> = group.iter().map(|i| &parts[*i]).collect();
        let ids: BTreeSet<PartId> = members.iter().map(|p| p.part).collect();
        let big = |p: &&&Placed| p.pins.len() > s.pins_max || classes.get(p.part).is_connector();
        let anchors: Vec<&&Placed> = members.iter().filter(big).collect();
        if anchors.is_empty() && ids.len() <= s.parts_max {
            for p in &members {
                small_of.insert(p.symbol, gi);
            }
            continue;
        }
        let rect = members
            .iter()
            .filter_map(|p| symbol_rect(scene, p.symbol))
            .reduce(Rect::union);
        let Some(rect) = rect else { continue };
        let kind = if anchors.is_empty() {
            BlockKind::Group
        } else {
            BlockKind::Part
        };
        // Named by its largest part: the anchor with the most drawn pins, else any part
        let main = anchors
            .iter()
            .map(|p| **p)
            .chain(members.iter().copied())
            .max_by(|x, y| {
                let dx = b.part(x.part).designator.as_str();
                let dy = b.part(y.part).designator.as_str();
                x.pins
                    .len()
                    .cmp(&y.pins.len())
                    .then_with(|| erc_model::natural_cmp(dy, dx))
            })
            .expect("a group has a part");
        let name = b.part(main.part).designator.clone();
        let others = ids.iter().copied().filter(|p| *p != main.part);
        let with = crate::text::designators(cx, others);
        out.push(Block {
            kind,
            name,
            with,
            parts: ids.into_iter().collect(),
            symbols: members.iter().map(|p| p.symbol).collect(),
            sheet: None,
            rect,
        });
    }
    for (i, sh) in scene.geometry.sheets.iter().enumerate() {
        out.push(Block {
            kind: BlockKind::Sheet,
            name: format!("sheet {}", sh.name),
            with: String::new(),
            parts: Vec::new(),
            symbols: Vec::new(),
            sheet: Some(i),
            rect: sh.rect,
        });
    }
    (out, small_of)
}

/// A symbol's body and pins
fn symbol_rect(scene: &Scene, symbol: usize) -> Option<Rect> {
    let s = &scene.geometry.symbols[symbol];
    let pins = s
        .pins
        .iter()
        .filter(|p| !p.hidden)
        .map(|p| Rect::of(p.root(), p.at));
    s.body.into_iter().chain(pins).reduce(Rect::union)
}

/// One net of the sheet from its ties, when it reaches two blocks, or a block and a port, in few enough places
fn net(
    scene: &Scene,
    on: &[OnTie],
    ties: &[usize],
    s: &Settings,
    on_bus: &BTreeSet<String>,
) -> Option<SheetNet> {
    let mut blocks: BTreeSet<usize> = BTreeSet::new();
    let mut small: BTreeSet<usize> = BTreeSet::new();
    let (mut ports, mut pieces) = (0usize, 0usize);
    let mut terminals = Vec::new();
    let mut wired: BTreeSet<(usize, usize)> = BTreeSet::new();
    for t in ties {
        let o = &on[*t];
        blocks.extend(o.blocks.keys());
        small.extend(&o.small);
        terminals.extend(o.blocks.values().flatten().copied());
        ports += usize::from(o.port);
        pieces += usize::from(!o.blocks.is_empty() || o.port);
        let mut on_piece = o.blocks.keys();
        if let Some(first) = on_piece.next() {
            wired.extend(on_piece.map(|b| (*first, *b)));
        }
    }
    let places = blocks.len() + small.len() + ports;
    if blocks.is_empty() || blocks.len() + ports < 2 || places > s.places_max {
        return None;
    }
    let g = scene.geometry;
    let labels = ties.iter().flat_map(|t| &scene.ties[*t].labels);
    let named = labels.clone().map(|l| g.labels[*l].text.text.clone());
    let name = named
        .min_by(|a, b| erc_model::natural_cmp(a, b))
        .unwrap_or_else(|| scene.tie_name(ties[0]));
    let label = labels
        .clone()
        .find(|l| g.labels[**l].kind == LabelKind::Local)
        .or_else(|| labels.clone().next())
        .copied();
    terminals.sort_by_key(|t| (t.block, t.at));
    let blocks: Vec<usize> = blocks.into_iter().collect();
    let wired: Vec<(usize, usize)> = wired.into_iter().collect();
    let block_pieces = pieces - ports;
    let inside = block_pieces - wired_groups(&blocks, &wired);
    Some(SheetNet {
        on_bus: on_bus.contains(&name),
        name,
        terminals,
        blocks,
        ports,
        places,
        joins: pieces.saturating_sub(1),
        inside,
        wired,
        label,
    })
}

/// How many groups `blocks` fall into when the pairs in `wired` are joined
pub(super) fn wired_groups(blocks: &[usize], wired: &[(usize, usize)]) -> usize {
    let mut comp: Vec<usize> = (0..blocks.len()).collect();
    let at = |b: usize| {
        blocks
            .iter()
            .position(|x| *x == b)
            .expect("a block of the net")
    };
    for (a, b) in wired {
        let (from, to) = (comp[at(*b)], comp[at(*a)]);
        for c in &mut comp {
            if *c == from {
                *c = to;
            }
        }
    }
    comp.sort_unstable();
    comp.dedup();
    comp.len()
}

/// The net of each tie
fn keys(cx: &Ctx, scene: &Scene) -> Vec<NetKey> {
    let b = cx.board();
    let g = scene.geometry;
    let at_label: BTreeMap<(Pt, &str), NetId> = scene
        .sheet
        .map(|sheet| {
            b.labels
                .iter()
                .filter(|l| l.sheet == sheet)
                .filter_map(|l| Some(((l.at?, l.text.as_str()), l.net?)))
                .collect()
        })
        .unwrap_or_default();
    let of_pin = |r: &PinRef| {
        let s = &g.symbols[r.symbol];
        let part = b.part_by_designator(&s.reference)?;
        let pin = b.pins_by_number(part, &s.pins[r.pin].number).next()?;
        b.pin(pin).net
    };
    let of_sheet_pin = |r: &SheetPinRef| {
        let p = &g.sheets[r.sheet].pins[r.pin];
        at_label.get(&(p.at, p.name.as_str())).copied()
    };
    scene
        .ties
        .iter()
        .enumerate()
        .map(|(t, tie)| {
            let by_pin = tie.pins.iter().filter(|r| !g.symbols[r.symbol].power);
            let by_label = tie.labels.iter().filter_map(|l| {
                let l = &g.labels[*l];
                at_label.get(&(l.at, l.text.text.as_str())).copied()
            });
            let net = by_pin
                .filter_map(of_pin)
                .chain(by_label)
                .chain(tie.sheet_pins.iter().filter_map(of_sheet_pin))
                .next();
            let name = tie.labels.iter().map(|l| &g.labels[*l].text.text).min();
            match (net, name) {
                (Some(n), _) => NetKey::Board(n),
                (None, Some(n)) => NetKey::Name(n.clone()),
                (None, None) => NetKey::Tie(t),
            }
        })
        .collect()
}

/// The nets that are rails or ground: a power symbol on one of their ties, or a power net by the board
fn rails<'k>(cx: &Ctx, scene: &Scene, keys: &'k [NetKey]) -> BTreeSet<&'k NetKey> {
    let g = scene.geometry;
    let power = cx.power();
    keys.iter()
        .enumerate()
        .filter(|(t, k)| {
            let tie = &scene.ties[*t];
            let symbol = tie.pins.iter().any(|r| g.symbols[r.symbol].power);
            let label = tie.labels.iter().any(|l| g.labels[*l].kind.is_power());
            let board = matches!(k, NetKey::Board(n) if power.is_power_net(*n));
            symbol || label || board
        })
        .map(|(_, k)| k)
        .collect()
}

/// The names of the nets a drawn bus carries: the members of every bus label and bus sheet pin on the sheet
fn bus_members(scene: &Scene) -> BTreeSet<String> {
    let g = scene.geometry;
    let labels = g.labels.iter().map(|l| l.text.text.as_str());
    let pins = g
        .sheets
        .iter()
        .flat_map(|s| s.pins.iter().map(|p| p.name.as_str()));
    labels
        .chain(pins)
        .flat_map(|l| super::bundle::members(l, &g.bus_aliases))
        .collect()
}

fn pin_flow(t: EcadPinType) -> Flow {
    match t {
        EcadPinType::Output
        | EcadPinType::PowerOut
        | EcadPinType::OpenCollector
        | EcadPinType::OpenEmitter => Flow::Out,
        EcadPinType::Input | EcadPinType::PowerIn => Flow::In,
        _ => Flow::Both,
    }
}

/// A sheet pin's flow, as the child sheet sees it: an output pin drives the net in the parent
fn shape_flow(shape: &str) -> Flow {
    match shape {
        "output" => Flow::Out,
        "input" => Flow::In,
        _ => Flow::Both,
    }
}

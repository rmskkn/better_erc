//! `LAY-1` Schematic and layout match

use crate::meta::*;
use crate::text::{designators, first_of};
use crate::{Ctx, Finding};
use erc_model::layout::{Footprint, Layout, Pad, PadId};
use erc_model::placecmp::is_board_file;
use erc_model::{Board, NetId, NetKind, PartId, PinId, Provenance, Subject, View, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay1;

static META: CheckMeta = CheckMeta {
    id: "LAY-1",
    category: "LAY",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Layout],
    overlaps: &[],
    params: &[],
};

/// How many pins, footprints or nets a message names before it counts the rest
const NAMED_MAX: usize = 12;

/// How KiCad starts the name of a pin that is connected to nothing
const UNCONNECTED: &str = "unconnected-(";

/// Whether KiCad made the name up from a pin: it changes with the designators, and nothing on the board shows it
fn unnamed(net: &str) -> bool {
    net.starts_with("Net-(") || net.starts_with(UNCONNECTED)
}

/// A pin and the net of its pad; `None` is no net on that side
struct Tap<'b> {
    pin: PinId,
    net: Option<NetId>,
    pad_net: Option<&'b str>,
}

/// A pad's net as the schematic knows it
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum End<'b> {
    Nothing,
    Schematic(NetId),
    /// A net only the board has
    Board(&'b str),
}

/// The pins that differ between two nets, by the net each side gives them
type Moved<'b> = BTreeMap<(Option<NetId>, Option<&'b str>), Vec<PinId>>;

/// A numbered pad of copper
fn electrical(pad: &Pad) -> bool {
    !pad.number.is_empty()
        && pad.kind != "np_thru_hole"
        && pad.layers.iter().any(|l| l.ends_with(".Cu"))
}

/// Each pin of the placed parts with the net of its pad. Pins that repeat a number on several nets and pins
/// without a pad are left out: `LIB-16` reports them.
fn taps<'b>(
    b: &'b Board,
    layout: &'b Layout,
    placed: &BTreeMap<PartId, &Footprint>,
) -> Vec<Tap<'b>> {
    let mut out = Vec::new();
    for (part, f) in placed {
        let mut pins: BTreeMap<&str, Vec<PinId>> = BTreeMap::new();
        for pin in &b.part(*part).pins {
            pins.entry(b.pin(*pin).number.as_str())
                .or_default()
                .push(*pin);
        }
        for (number, pins) in pins {
            let nets: BTreeSet<Option<NetId>> = pins
                .iter()
                .map(|p| {
                    b.pin(*p)
                        .net
                        .filter(|n| b.net(*n).kind != NetKind::Unconnected)
                })
                .collect();
            let (Some(pin), Some(net), 1) = (pins.first(), nets.first(), nets.len()) else {
                continue;
            };
            let pad_nets: BTreeSet<Option<&str>> = f
                .pads
                .iter()
                .map(|id| layout.pad(*id))
                .filter(|p| p.number == number && electrical(p))
                .map(|p| {
                    p.net_name
                        .as_deref()
                        .filter(|n| !n.starts_with(UNCONNECTED))
                })
                .collect();
            out.extend(pad_nets.into_iter().map(|pad_net| Tap {
                pin: *pin,
                net: *net,
                pad_net,
            }));
        }
    }
    out
}

/// The board's name of each schematic net: the same name, or for a renamed net and one KiCad named, the board net
/// that holds most of its pads and most of whose pads are its own
fn homes<'b>(b: &'b Board, taps: &[Tap<'b>]) -> BTreeMap<NetId, &'b str> {
    let mut on_board: BTreeMap<NetId, BTreeMap<&str, usize>> = BTreeMap::new();
    let mut in_schematic: BTreeMap<&str, BTreeMap<NetId, usize>> = BTreeMap::new();
    for tap in taps {
        if let (Some(net), Some(pad_net)) = (tap.net, tap.pad_net) {
            *on_board.entry(net).or_default().entry(pad_net).or_default() += 1;
            *in_schematic
                .entry(pad_net)
                .or_default()
                .entry(net)
                .or_default() += 1;
        }
    }
    let given: BTreeSet<&str> = b
        .nets
        .iter()
        .map(|n| n.name.as_str())
        .filter(|n| !unnamed(n))
        .collect();
    on_board
        .iter()
        .filter_map(|(net, names)| {
            let own = b.net(*net).name.as_str();
            if !unnamed(own) && in_schematic.contains_key(own) {
                return Some((*net, own));
            }
            let most = *names.iter().max_by_key(|(_, pads)| **pads)?.0;
            let owner = *in_schematic
                .get(most)?
                .iter()
                .max_by_key(|(_, pads)| **pads)?
                .0;
            (owner == *net && !given.contains(most)).then_some((*net, most))
        })
        .collect()
}

fn board_file(layout: &Layout) -> Provenance {
    Provenance::Board {
        file: layout.file.clone(),
    }
}

/// `U1.3 (SDA), U1.4 (SCL) and 7 more`, in natural order
fn pin_names(b: &Board, pins: &[PinId]) -> String {
    let mut names: Vec<String> = pins
        .iter()
        .map(|p| {
            let name = b.pin(*p).name.as_str();
            if matches!(name, "" | "~") {
                b.pin_name(*p)
            } else {
                format!("{} ({name})", b.pin_name(*p))
            }
        })
        .collect();
    names.sort_by(|a, b| natural_cmp(a, b));
    first_of(&names, NAMED_MAX)
}

/// The finding for the pins whose pads swapped or moved between two nets
fn moved_pins(
    cx: &Ctx,
    layout: &Layout,
    owners: &BTreeMap<&str, NetId>,
    moved: &Moved<'_>,
) -> Finding {
    let b = cx.board();
    let mut finding = cx.finding(&META);
    let mut said = Vec::new();
    for ((net, pad_net), pins) in moved {
        let schematic = net.map_or("no net", |n| b.net(n).name.as_str());
        let board = pad_net.unwrap_or("no net");
        said.push(format!(
            "{} on {schematic} in the schematic, on {board} on the board",
            pin_names(b, pins)
        ));
        finding = finding
            .pins(pins.iter().copied())
            .related_nets(*net)
            .related_nets(pad_net.and_then(|n| owners.get(n).copied()));
        for pin in pins {
            let name = b.pin_name(*pin);
            finding = finding
                .input(format!("{name} schematic"), schematic)
                .input(format!("{name} board"), board);
        }
    }
    finding
        .message(said.join("; "))
        .fact("pad nets", "differ from the schematic", board_file(layout))
        .fix("update the board from the schematic and route what it moves")
        .build()
}

/// Whether a pin the schematic leaves open has a pad whose net holds nothing else: an old net's name is left on the
/// board, and no copper joins anything it should not
fn leftover(layout: &Layout, tap: &Tap<'_>) -> bool {
    tap.net.is_none()
        && tap.pad_net.is_some_and(|name| {
            let pads = layout.pads.iter();
            pads.filter(|p| p.net_name.as_deref() == Some(name)).count() == 1
        })
}

/// The pins of [`leftover`], in one finding one level lower
fn leftover_nets(cx: &Ctx, layout: &Layout, taps: &[&Tap<'_>]) -> Option<Finding> {
    let b = cx.board();
    let names: Vec<String> = taps
        .iter()
        .filter_map(|t| Some(format!("{} on {}", b.pin_name(t.pin), t.pad_net?)))
        .collect();
    (!names.is_empty()).then(|| {
        cx.finding(&META)
            .severity(Severity::Warning)
            .pins(taps.iter().map(|t| t.pin))
            .message(format!(
                "open pins of the schematic still carry nets of an older version on the board: {}",
                first_of(&names, NAMED_MAX)
            ))
            .fact("pad nets", "differ from the schematic", board_file(layout))
            .fix("update the board from the schematic")
            .build()
    })
}

/// Pins whose pads are on another net than the schematic's, one finding for each pair of nets they are swapped
/// or moved between; and, one level lower, the nets that only changed their name, in one finding
fn net_findings(cx: &Ctx, layout: &Layout, taps: &[Tap<'_>]) -> Vec<Finding> {
    let b = cx.board();
    let homes = homes(b, taps);
    let owners: BTreeMap<&str, NetId> = homes.iter().map(|(net, name)| (*name, *net)).collect();
    let mut groups: BTreeMap<(End, End), Moved> = BTreeMap::new();
    let mut left = Vec::new();
    for tap in taps {
        let same = match (tap.net, tap.pad_net) {
            (None, None) => true,
            (Some(net), Some(pad_net)) => homes.get(&net) == Some(&pad_net),
            _ => false,
        };
        if same {
            continue;
        }
        if leftover(layout, tap) {
            left.push(tap);
            continue;
        }
        let one = tap.net.map_or(End::Nothing, End::Schematic);
        let other = tap.pad_net.map_or(End::Nothing, |name| {
            owners
                .get(name)
                .map_or(End::Board(name), |net| End::Schematic(*net))
        });
        groups
            .entry((one.min(other), one.max(other)))
            .or_default()
            .entry((tap.net, tap.pad_net))
            .or_default()
            .push(tap.pin);
    }
    let mut out: Vec<Finding> = groups
        .values()
        .map(|moved| moved_pins(cx, layout, &owners, moved))
        .chain(leftover_nets(cx, layout, &left))
        .collect();
    let renamed: Vec<(NetId, &str)> = homes
        .iter()
        .map(|(net, name)| (*net, *name))
        .filter(|(net, name)| {
            let own = b.net(*net).name.as_str();
            own != *name && !unnamed(own) && !unnamed(name)
        })
        .collect();
    if !renamed.is_empty() {
        let names: Vec<String> = renamed
            .iter()
            .map(|(net, name)| format!("{} is {name}", b.net(*net).name))
            .collect();
        let finding = cx
            .finding(&META)
            .subject(Subject::Board(cx.board_id))
            .severity(Severity::Warning)
            .related_nets(renamed.iter().map(|(net, _)| *net))
            .message(format!(
                "the board has old names of nets: {}",
                first_of(&names, NAMED_MAX)
            ))
            .fact("net names", "differ from the schematic", board_file(layout))
            .fix("update the board from the schematic; silk texts typed by hand keep the old name");
        out.push(
            renamed
                .iter()
                .fold(finding, |f, (net, name)| {
                    f.input(b.net(*net).name.as_str(), name)
                })
                .build(),
        );
    }
    out
}

/// A Value text to compare: `~` is KiCad's old way to write an empty one, and spaces do not count
fn plain(value: &str) -> String {
    let text: String = value.split_whitespace().collect();
    if text == "~" { String::new() } else { text }
}

/// Parts whose Value the board has differently, one finding for each pair of values. A value with a text variable
/// or an expression is not compared: the board holds its result.
fn value_findings(
    cx: &Ctx,
    layout: &Layout,
    placed: &BTreeMap<PartId, &Footprint>,
) -> Vec<Finding> {
    let b = cx.board();
    let base = View::base(b);
    let mut groups: BTreeMap<(&str, &str), Vec<PartId>> = BTreeMap::new();
    for (part, f) in placed {
        let (schematic, board) = (base.value_text(*part).unwrap_or(""), f.value.as_str());
        if schematic.contains('{') || board.contains('{') || plain(schematic) == plain(board) {
            continue;
        }
        groups
            .entry((schematic.trim(), board.trim()))
            .or_default()
            .push(*part);
    }
    let shown = |value: &str| {
        if plain(value).is_empty() {
            "no value".to_owned()
        } else {
            value.to_owned()
        }
    };
    groups
        .into_iter()
        .map(|((schematic, board), parts)| {
            let sheet = b.sheet(b.part(parts[0]).sheet).file.clone();
            cx.finding(&META)
                .parts(parts.iter().copied())
                .severity(Severity::Warning)
                .message(format!(
                    "{}: {} in the schematic, {} on the board",
                    designators(cx, parts),
                    shown(schematic),
                    shown(board)
                ))
                .fact(
                    "Value",
                    shown(schematic),
                    Provenance::Schematic { file: sheet },
                )
                .fact("board value", shown(board), board_file(layout))
                .input("schematic", schematic)
                .input("board", board)
                .fix(
                    "update the board from the schematic: the placement file and the assembly drawing take \
                     the board's value",
                )
                .build()
        })
        .collect()
}

/// The parts without a footprint on the board
fn missing(cx: &Ctx, layout: &Layout, placed: &BTreeMap<PartId, &Footprint>) -> Option<Finding> {
    let b = cx.board();
    let parts: Vec<PartId> = cx
        .components()
        .filter(|p| !placed.contains_key(p))
        .collect();
    if parts.is_empty() {
        return None;
    }
    let mut names: Vec<&str> = parts
        .iter()
        .map(|p| b.part(*p).designator.as_str())
        .collect();
    names.sort_by(|a, b| natural_cmp(a, b));
    Some(
        cx.finding(&META)
            .message(format!(
                "in the schematic, not on the board: {}",
                first_of(&names, NAMED_MAX)
            ))
            .parts(parts)
            .fact("footprints", "missing", board_file(layout))
            .fix(
                "update the board from the schematic and place them, or exclude from the board what is not \
                 meant to be on it",
            )
            .build(),
    )
}

/// The footprints with a net that belong to no symbol. One marked as board only, or left out of both the BOM and
/// the position files, was placed on the board on purpose.
fn extra(cx: &Ctx, layout: &Layout) -> Option<Finding> {
    let mut found: Vec<(&str, PadId)> = layout
        .footprints
        .iter()
        .filter(|f| {
            let a = &f.attrs;
            f.part.is_none() && !a.board_only && !(a.exclude_from_bom && a.exclude_from_pos_files)
        })
        .filter_map(|f| {
            let pad = f.pads.iter().copied().find(|id| {
                let pad = layout.pad(*id);
                electrical(pad) && pad.net_name.is_some()
            })?;
            Some((f.reference.as_str(), pad))
        })
        .collect();
    if found.is_empty() {
        return None;
    }
    found.sort_by(|a, b| natural_cmp(a.0, b.0));
    let names: Vec<&str> = found.iter().map(|(name, _)| *name).collect();
    let finding = cx
        .finding(&META)
        .message(format!(
            "on the board, not in the schematic: {}",
            first_of(&names, NAMED_MAX)
        ))
        .fact("footprints", "without a symbol", board_file(layout))
        .fix(
            "delete them when updating the board from the schematic, or add their symbols; mark a footprint \
             meant for the board only as `Not in schematic`",
        );
    Some(
        found
            .iter()
            .fold(finding, |f, (_, pad)| {
                f.subject(Subject::Pad(cx.board_id, *pad))
            })
            .build(),
    )
}

impl Check for Lay1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The board file against the schematic: parts on one side only, pads on another net than their pins, nets
    /// with an old name, values that differ. A position file, and a board with no part of the schematic yet, is
    /// not looked at; a board without a net on any pad has no nets to compare.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let Some(layout) = b.layout.as_ref().filter(|l| is_board_file(l)) else {
            return Vec::new();
        };
        let components: BTreeSet<PartId> = cx.components().collect();
        let mut placed: BTreeMap<PartId, &Footprint> = BTreeMap::new();
        for f in &layout.footprints {
            if let Some(part) = f.part.filter(|p| components.contains(p)) {
                placed.entry(part).or_insert(f);
            }
        }
        if placed.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<Finding> = missing(cx, layout, &placed).into_iter().collect();
        out.extend(extra(cx, layout));
        let taps = taps(b, layout, &placed);
        if taps.iter().any(|t| t.pad_net.is_some()) {
            out.extend(net_findings(cx, layout, &taps));
        }
        out.extend(value_findings(cx, layout, &placed));
        out
    }
}

inventory::submit!(Registered(&Lay1));

#[cfg(test)]
mod tests {
    use super::{plain, unnamed};

    // C1: not on the board. R9: only on the board. R1, R2: 10k on the board, 4.7k in the schematic. U1.2, U1.3:
    // their nets swapped on the board. C2.1: on /OUT on the board, on /EN in the schematic. /VMAIN: /VOLD on the
    // board. U1.7: open, its pad still on /IO6_OLD, which holds nothing else. Right: the net between R4 and R5, which KiCad named after another pin on the board; U1.6,
    // connected to nothing on both sides; R3; H9, for the board only.
    #[test]
    fn board_out_of_step() {
        let found = crate::testing::fingerprints(&super::Lay1, "lay-1_board_out_of_step");
        assert_eq!(
            found,
            [
                "LAY-1:board lay-1_board_out_of_step",
                "LAY-1:pad R9.1",
                "LAY-1:part C1",
                "LAY-1:part R1|part R2",
                "LAY-1:pin C2.1",
                "LAY-1:pin U1.2|pin U1.3",
                "LAY-1:pin U1.7",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_board_without_nets_has_none_to_compare() {
        let found = crate::testing::fingerprints(&super::Lay1, "lay-10_large_pad_paste");
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn values_and_names() {
        assert_eq!(plain("4.7 k"), plain("4.7k"));
        assert_eq!(plain("~"), "");
        assert!(unnamed("Net-(R4-Pad2)") && unnamed("unconnected-(U1-IO5-Pad6)"));
        assert!(!unnamed("/Net"));
    }
}

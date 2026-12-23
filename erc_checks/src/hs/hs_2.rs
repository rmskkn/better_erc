//! `HS-2` Lanes in another order at the far end of a link, and pairs whose two lines are exchanged where a part may
//! undo it

use super::hs_10::{End, can_swap, ends, followed_by_hs_7, link};
use super::hs_12::{Bus, Direction, lane};
use super::hs_hdmi::{HdmiContact, hdmi_contact};
use super::pair_links::{MAX_HOPS, end_net, is_endpoint, line_paths};
use crate::meta::*;
use crate::mux::mux_pins::shown;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Mode;
use erc_analysis::graph::net_pins;
use erc_analysis::interface::{is_high_speed_lane, is_mipi_lane};
use erc_analysis::names::{Half, base};
use erc_model::{PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Hs2;

static META: CheckMeta = CheckMeta {
    id: "HS-2",
    category: "HS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[MAX_HOPS],
};

/// A pin and the pin of the other part it reaches
type Joined = (PinId, PinId);
/// Two parts and the link between them
type Link = (PartId, PartId, &'static str);
/// The numbers of a lane at the two ends, and one of its lines
type LanePath = (u32, u32, Joined);
/// The lanes of a link by whether the first part sends on them, where its pin names tell
type Lanes = BTreeMap<Option<bool>, Vec<LanePath>>;

/// A pair of one part on its way to a pair of another
#[derive(Default)]
struct Joint {
    from_pos: Vec<Joined>,
    from_neg: Vec<Joined>,
    /// A line that arrives as it left
    straight: bool,
}

impl Check for Hs2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The lanes of PCIe, MIPI, HDMI and DisplayPort by the numbers in the pin names at both ends, followed through
    /// series parts; and the exchanged lines of a pair where the part data gives an end a polarity setting, or on a
    /// link whose receivers may or may not invert
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let reordered = lane_orders(cx)
            .into_iter()
            .filter_map(|(link, lanes)| lanes_finding(cx, link, &lanes));
        let crossed = crossed_pairs(cx)
            .into_iter()
            .map(|(link, lines)| crossed_finding(cx, link, &lines));
        reordered.chain(crossed).collect()
    }
}

/// The lane a pin is a line of: the link's name, whether the part sends on it where the name tells, and its number
fn numbered_lane(cx: &Ctx, pin: PinId) -> Option<(&'static str, Option<bool>, u32)> {
    let p = cx.board().pin(pin);
    let class = cx.classes().get(p.part);
    if !class.is_connector() && !is_endpoint(class) {
        return None;
    }
    let number = lane_number(&p.name)?;
    let starts = |word: &str| {
        p.name
            .to_uppercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| w.starts_with(word))
    };
    if let Some((bus, direction)) = lane(&p.name) {
        return (bus == Bus::Pcie).then_some(("PCIe", Some(direction == Direction::Tx), number));
    }
    if is_mipi_lane(&p.name) {
        return Some(("MIPI", None, number));
    }
    if !is_high_speed_lane(&p.name) && hdmi_contact(cx, pin) != Some(HdmiContact::Tmds) {
        return None;
    }
    if starts("ML") {
        return Some(("DisplayPort", None, number));
    }
    (starts("TMDS") || hdmi_contact(cx, pin).is_some()).then_some(("HDMI", None, number))
}

/// The number of a lane in the name of one of its lines: 0 for `PETP0`, `PCIE_TX0_P`, `ML_LANE0+` and `DSI_D0N`;
/// none for `CSI0_CLK_P`
fn lane_number(name: &str) -> Option<u32> {
    let name = base(name).to_uppercase();
    let digits = |text: &str| -> Option<u32> {
        let stem = text.trim_end_matches(|c: char| c.is_ascii_digit());
        text[stem.len()..].parse().ok()
    };
    digits(&name).or_else(|| {
        let line = name
            .strip_suffix(['+', '-'])
            .or_else(|| name.strip_suffix(['P', 'N']))?;
        digits(line.trim_end_matches(['_', ' ', '.']))
    })
}

/// The numbered lanes between each two parts
fn lane_orders(cx: &Ctx) -> BTreeMap<Link, Lanes> {
    let b = cx.board();
    let max_hops = cx.param(&META, "max_hops") as usize;
    let mut out: BTreeMap<Link, Lanes> = BTreeMap::new();
    for part in cx.view().fitted_components() {
        for &pin in &b.part(part).pins {
            let (Some((link, sends, number)), Some(net)) =
                (numbered_lane(cx, pin), end_net(cx, pin))
            else {
                continue;
            };
            for path in line_paths(cx, net, &[Mode::Logic, Mode::Ac], max_hops) {
                for far in net_pins(b, path.end) {
                    let to = b.pin(far).part;
                    if to <= part || !cx.fitted(to) || end_net(cx, far).is_none() {
                        continue;
                    }
                    let Some((_, _, far_number)) =
                        numbered_lane(cx, far).filter(|(far_link, ..)| *far_link == link)
                    else {
                        continue;
                    };
                    out.entry((part, to, link))
                        .or_default()
                        .entry(sends)
                        .or_default()
                        .push((number, far_number, (pin, far)));
                }
            }
        }
    }
    out
}

/// Whether the lanes arrive in another order than they left. Lanes 2 and 3 of a wide port on lanes 0 and 1 of a part
/// are in order, and lanes that a switch takes to several others have none.
fn is_reordered(lanes: &[LanePath]) -> bool {
    let joined: BTreeSet<(u32, u32)> = lanes.iter().map(|(from, to, _)| (*from, *to)).collect();
    let from: BTreeSet<u32> = joined.iter().map(|(from, _)| *from).collect();
    let to: BTreeSet<u32> = joined.iter().map(|(_, to)| *to).collect();
    if from.len() != joined.len() || to.len() != joined.len() {
        return false;
    }
    let shifts: BTreeSet<i64> = lanes
        .iter()
        .map(|(from, to, _)| i64::from(*to) - i64::from(*from))
        .collect();
    shifts.len() > 1
}

fn lanes_finding(cx: &Ctx, (from, to, link): Link, lanes: &Lanes) -> Option<Finding> {
    let b = cx.board();
    let wrong: Vec<LanePath> = lanes
        .values()
        .filter(|lanes| is_reordered(lanes))
        .flatten()
        .filter(|(near, far, _)| near != far)
        .copied()
        .collect();
    if wrong.is_empty() {
        return None;
    }
    let what: BTreeSet<(u32, u32)> = wrong.iter().map(|(near, far, _)| (*near, *far)).collect();
    let what: Vec<String> = what
        .into_iter()
        .map(|(near, far)| format!("lane {near} on lane {far}"))
        .collect();
    let (near, far) = (&b.part(from).designator, &b.part(to).designator);
    Some(
        cx.finding(&META)
            .parts([from, to])
            .nets(wrong.iter().filter_map(|(.., (pin, _))| b.pin(*pin).net))
            .related_pins(wrong.iter().flat_map(|(.., (p, q))| [*p, *q]))
            .message(format!(
                "{link} lanes of {near} arrive at {far} in another order: {}; the link works only if one of the two can reorder them",
                and_list(&what)
            ))
            .fix("route the lanes in order, or check in both datasheets that this order is supported and note the strap or register that sets it")
            .build(),
    )
}

/// The link two pins are ends of, where a crossed pair is not `HS-10`'s error: one end has a polarity setting, or
/// nothing says whether the receivers can invert. PCIe and USB 3 receivers do so by themselves.
fn swappable(cx: &Ctx, (p, end): (PinId, &End), (q, far): (PinId, &End)) -> Option<&'static str> {
    if let Some(link) = link(cx, (p, end), (q, far)) {
        return (can_swap(cx, p) || can_swap(cx, q)).then_some(link);
    }
    if end.usb || far.usb {
        return None;
    }
    let b = cx.board();
    let names = [p, q].map(|pin| b.pin(pin).name.as_str());
    let word = |start: &str| {
        names.iter().any(|name| {
            name.to_uppercase()
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|w| w.starts_with(start))
        })
    };
    if names.iter().any(|n| is_mipi_lane(n)) {
        Some("MIPI")
    } else if word("SATA") {
        Some("SATA")
    } else if word("SGMII") {
        Some("SGMII")
    } else {
        word("LVDS").then_some("LVDS")
    }
}

/// The lines of the pairs that arrive exchanged, by the two parts and the link
fn crossed_pairs(cx: &Ctx) -> BTreeMap<Link, Vec<Joined>> {
    let b = cx.board();
    let max_hops = cx.param(&META, "max_hops") as usize;
    let ends = ends(cx);
    let mut joints: BTreeMap<(Link, usize, usize), Joint> = BTreeMap::new();
    for (&p, end) in &ends {
        let part = b.pin(p).part;
        let modes: &[Mode] = if end.usb {
            &[Mode::Logic]
        } else {
            &[Mode::Logic, Mode::Ac]
        };
        for path in line_paths(cx, end.net, modes, max_hops) {
            for q in net_pins(b, path.end) {
                let far = b.pin(q).part;
                let Some(far_end) = ends.get(&q).filter(|_| part < far) else {
                    continue;
                };
                let Some(link) = swappable(cx, (p, end), (q, far_end)) else {
                    continue;
                };
                if followed_by_hs_7(cx, p, q, &path) {
                    continue;
                }
                let joint = joints
                    .entry(((part, far, link), end.pair, far_end.pair))
                    .or_default();
                match (end.half, far_end.half) {
                    (Half::Pos, Half::Neg) => joint.from_pos.push((p, q)),
                    (Half::Neg, Half::Pos) => joint.from_neg.push((p, q)),
                    _ => joint.straight = true,
                }
            }
        }
    }
    let mut out: BTreeMap<Link, Vec<Joined>> = BTreeMap::new();
    for ((link, ..), joint) in joints {
        if joint.straight || joint.from_pos.is_empty() || joint.from_neg.is_empty() {
            continue;
        }
        let lines = joint.from_pos.into_iter().chain(joint.from_neg);
        out.entry(link).or_default().extend(lines);
    }
    out
}

fn crossed_finding(cx: &Ctx, (from, to, link): Link, lines: &[Joined]) -> Finding {
    let b = cx.board();
    let what: Vec<String> = lines
        .iter()
        .map(|(p, q)| format!("{} reaches {}", shown(b, *p), shown(b, *q)))
        .collect();
    let pins = || lines.iter().flat_map(|(p, q)| [*p, *q]);
    let able: BTreeSet<PartId> = pins()
        .filter(|p| can_swap(cx, *p))
        .map(|p| b.pin(p).part)
        .collect();
    let (near, far) = (&b.part(from).designator, &b.part(to).designator);
    let (undone, fix) = if able.is_empty() {
        (
            format!("the link works only if {near} or {far} can invert the pair"),
            "exchange the two lines at one end, or check in both datasheets that one part can invert the pair and note the setting",
        )
    } else {
        (
            format!(
                "a setting of {} can undo it, and until it is made the link does not work",
                designators(cx, able)
            ),
            "exchange the two lines at one end, or note the setting on the sheet and make it before the link starts",
        )
    };
    cx.finding(&META)
        .parts([from, to])
        .pins(pins())
        .message(format!(
            "{link} pair crossed between {near} and {far}: {}; {undone}",
            and_list(&what)
        ))
        .fix(fix)
        .build()
}

inventory::submit!(Registered(&Hs2));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lane_numbers() {
        for (name, number) in [
            ("PETP0", Some(0)),
            ("PCIE_TX1_P", Some(1)),
            ("ML_LANE3+", Some(3)),
            ("DSI_D2N", Some(2)),
            ("TMDS_D1-", Some(1)),
            ("CSI0_CLK_P", None),
            ("PCIE_TX_N", None),
        ] {
            assert_eq!(lane_number(name), number, "{name}");
        }
    }

    #[test]
    fn exchanged_lanes_and_lines() {
        // Lanes 0 and 1 of U1 exchanged at U2, a MIPI lane crossed from U4 to U5, and a port of the hub U8, which has
        // a setting for it, crossed at U9. Right: lanes 2 and 3 of U1 on lanes 0 and 1 of U3, and U6 to U7
        let found = crate::testing::fingerprints(&Hs2, "hs-2_exchanged_lanes");
        assert_eq!(
            found,
            [
                "HS-2:net /PCIE_0_N|net /PCIE_0_P|net /PCIE_1_N|net /PCIE_1_P|part U1|part U2",
                "HS-2:part U4|part U5|pin U4.1|pin U4.2|pin U5.1|pin U5.2",
                "HS-2:part U8|part U9|pin U8.1|pin U8.2|pin U9.1|pin U9.2",
            ],
            "{found:?}"
        );
    }
}

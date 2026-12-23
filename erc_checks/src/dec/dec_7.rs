//! `DEC-7` Fewer decoupling capacitors than power pins

use super::{caps, designators, pin_list};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::pins::PinUse;
use erc_analysis::supply::power_in_by_part;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, PinId, SheetId, Unit, natural_cmp};
use std::collections::BTreeSet;

pub struct Dec7;

static META: CheckMeta = CheckMeta {
    id: "DEC-7",
    category: "DEC",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails, Need::Values],
    overlaps: &[],
    params: &[Param {
        name: "max_decoupling",
        default: 1e-6,
        unit: "F",
        doc: "the largest capacitor counted as a pin's local decoupling",
        choices: &[],
    }],
};

impl Check for Dec7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per rail, the small capacitors on it are handed out one per supply pin ([`Load::of`]), first those on the
    /// part's own sheet, the parts with the fewest pins first; a part left with fewer than it has pins is a finding.
    /// A part first counts the capacitors across two of its power pins ([`across_caps`]), and a regulator next the
    /// non-polarized capacitors above `max_decoupling`, which serve no other part. A rail with no capacitor at all
    /// is DEC-1's.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let max = cx.param(&META, "max_decoupling");
        let mut out = Vec::new();
        for net in cx.power().rails.keys() {
            let Some(Handed {
                loads,
                small,
                large,
            }) = Handed::of(cx, *net, max)
            else {
                continue;
            };
            for load in loads.iter().filter(|l| l.missing() > 0) {
                out.push(finding(cx, *net, load, &loads, &small, &large, max));
            }
        }
        out
    }
}

/// The capacitors of a rail, handed out to the parts on it
struct Handed {
    loads: Vec<Load>,
    /// Those of at most `max`
    small: Vec<PartId>,
    large: Vec<PartId>,
}

impl Handed {
    /// `None` for a rail without a capacitor
    fn of(cx: &Ctx, net: NetId, max: f64) -> Option<Handed> {
        let b = cx.board();
        let designator = |p: PartId| b.part(p).designator.as_str();
        let all = caps(cx, net);
        if all.is_empty() {
            return None;
        }
        // A capacitor whose value does not read counts as small (BOM-10 reports the value)
        let (small, large): (Vec<PartId>, Vec<PartId>) = all
            .into_iter()
            .partition(|c| cx.values().get(*c).value.is_none_or(|v| v <= max));
        let mut loads: Vec<Load> = power_in_by_part(cx.view(), net)
            .into_iter()
            .filter_map(|(part, pins)| Load::of(cx, net, part, pins, max))
            .collect();
        loads.sort_by(|a, b| {
            a.pins
                .len()
                .cmp(&b.pins.len())
                .then_with(|| natural_cmp(designator(a.part), designator(b.part)))
        });
        // Non-polarized capacitors above `max` serve only regulators (their ceramic input capacitors)
        let bulk: Vec<PartId> = large
            .iter()
            .copied()
            .filter(|c| non_polarized(cx, *c))
            .collect();
        hand_out(cx, &bulk, &mut loads, |l| l.regulator);
        hand_out(cx, &small, &mut loads, |_| true);
        Some(Handed {
            loads,
            small,
            large,
        })
    }
}

/// A part the schematic gives a capacitor for each of its supply pins on a rail
pub(crate) struct Decoupled {
    pub part: PartId,
    /// Its supply pins on the rail
    pub pins: Vec<PinId>,
    /// Every capacitor that can serve them: the rail's to ground, except polarized ones above `max_decoupling`, and
    /// those across two of the part's own power pins
    pub caps: Vec<PartId>,
}

/// The parts of a rail with enough capacitors for every part, by this check's `max_decoupling`; none of a rail with
/// too few, which is this check's finding
pub(crate) fn decoupled(cx: &Ctx, net: NetId) -> Vec<Decoupled> {
    let max = cx.param(&META, "max_decoupling");
    let Some(rail) = Handed::of(cx, net, max).filter(|r| r.loads.iter().all(|l| l.missing() == 0))
    else {
        return Vec::new();
    };
    let shared: Vec<PartId> = rail
        .small
        .iter()
        .chain(rail.large.iter().filter(|c| non_polarized(cx, **c)))
        .copied()
        .collect();
    rail.loads
        .into_iter()
        .map(|l| Decoupled {
            part: l.part,
            pins: l.pins,
            caps: shared.iter().copied().chain(l.across).collect(),
        })
        .collect()
}

/// A part on a rail and the capacitors counted for it
struct Load {
    part: PartId,
    /// Its supply pins on the rail
    pins: Vec<PinId>,
    regulator: bool,
    /// The sheets its units are on
    sheets: BTreeSet<SheetId>,
    /// The capacitors across two of its power pins ([`across_caps`])
    across: Vec<PartId>,
    /// The capacitors of the rail handed to it
    given: Vec<PartId>,
}

impl Load {
    /// `None` without a supply pin on the rail: a power-input pin named as a reference (`VREF_A` of a translator) or
    /// as a contact of an analog switch draws no supply current
    fn of(cx: &Ctx, net: NetId, part: PartId, mut pins: Vec<PinId>, max: f64) -> Option<Load> {
        pins.retain(|p| {
            !matches!(
                cx.pins().what(*p),
                Some(PinUse::Reference | PinUse::Channel)
            )
        });
        if pins.is_empty() {
            return None;
        }
        let p = cx.board().part(part);
        Some(Load {
            part,
            pins,
            regulator: cx.classes().get(part).is_regulator(),
            sheets: p
                .units
                .iter()
                .map(|u| u.sheet)
                .chain(std::iter::once(p.sheet))
                .collect(),
            across: across_caps(cx, part, net, max),
            given: Vec::new(),
        })
    }

    /// How many capacitors it still lacks
    fn missing(&self) -> usize {
        self.pins
            .len()
            .saturating_sub(self.across.len() + self.given.len())
    }
}

/// Hands the capacitors of a rail out to the loads `takes` accepts, one per pin: first those on a load's own sheet,
/// then what is left over, the loads in their order each time
fn hand_out(cx: &Ctx, caps: &[PartId], loads: &mut [Load], takes: impl Fn(&Load) -> bool) {
    let mut left = caps.to_vec();
    for own_sheet in [true, false] {
        for load in loads.iter_mut().filter(|l| takes(l)) {
            left.retain(|c| {
                let near = load.sheets.contains(&cx.board().part(*c).sheet);
                let take = load.missing() > 0 && (near || !own_sheet);
                if take {
                    load.given.push(*c);
                }
                !take
            });
        }
    }
}

/// The finding on a load with fewer capacitors than supply pins; `small` and `large` are the capacitors of the rail
fn finding(
    cx: &Ctx,
    net: NetId,
    load: &Load,
    loads: &[Load],
    small: &[PartId],
    large: &[PartId],
    max: f64,
) -> Finding {
    let b = cx.board();
    let is = |parts: &[PartId]| if parts.len() == 1 { "is" } else { "are" };
    // The other loads that got capacitors of `caps`
    let takers = |caps: &[PartId]| -> Vec<PartId> {
        loads
            .iter()
            .filter(|l| l.part != load.part && l.given.iter().any(|c| caps.contains(c)))
            .map(|l| l.part)
            .collect()
    };
    let small_caps = format!("capacitors of at most {}", format_si(max, Unit::Farad));
    let (own_small, own_bulk): (Vec<PartId>, Vec<PartId>) =
        load.given.iter().partition(|c| small.contains(c));
    let after = takers(small);
    let mut left = if small.is_empty() {
        format!("there are no {small_caps} on it")
    } else if after.is_empty() {
        format!(
            "{} of the {} {small_caps} serve it",
            own_small.len(),
            small.len()
        )
    } else {
        format!(
            "{} of the {} {small_caps} are left for it after {}",
            own_small.len(),
            small.len(),
            designators(cx, after.clone())
        )
    };
    let own: Vec<PartId> = load.across.iter().copied().chain(own_bulk).collect();
    if !own.is_empty() {
        left.push_str(&format!(
            ", besides its own {}",
            designators(cx, own.clone())
        ));
    }
    // Capacitors on the rail that this part cannot count
    let (taken, skipped): (Vec<PartId>, Vec<PartId>) = large
        .iter()
        .filter(|c| !own.contains(c))
        .partition(|c| load.regulator && non_polarized(cx, **c));
    if !skipped.is_empty() {
        let why = if load.regulator {
            "polarized".to_owned()
        } else {
            format!("above {}", format_si(max, Unit::Farad))
        };
        left.push_str(&format!(
            "; {} {} not counted: {why}",
            designators(cx, skipped.clone()),
            is(&skipped),
        ));
    }
    let bulk_takers = takers(&taken);
    if !taken.is_empty() {
        left.push_str(&format!(
            "; {} {} counted for {}",
            designators(cx, taken.clone()),
            is(&taken),
            designators(cx, bulk_takers.clone()),
        ));
    }
    cx.finding(&META)
        .part(load.part)
        .net(net)
        .related_pins(load.pins.iter().copied())
        .related_parts(
            after
                .into_iter()
                .chain(own)
                .chain(skipped)
                .chain(taken)
                .chain(bulk_takers),
        )
        .message(format!(
            "{} has {} power pin{} on {} ({}) and {left}",
            b.part(load.part).designator,
            load.pins.len(),
            if load.pins.len() == 1 { "" } else { "s" },
            b.net(net).name,
            pin_list(cx, &load.pins),
        ))
        .fact(
            "max_decoupling",
            format_si(max, Unit::Farad),
            cx.param_source(&META, "max_decoupling"),
        )
        .fix("one capacitor per power pin, placed at the pin")
        .build()
}

/// Whether a capacitor is not polarized: ceramic or film
fn non_polarized(cx: &Ctx, c: PartId) -> bool {
    matches!(
        cx.classes().get(c),
        PartClass::Capacitor { polarized: false }
    )
}

/// The capacitors on `net` that only `part` counts: those from `net` to another net that holds a power pin of
/// the part and is not a ground (the input capacitor of an inverting regulator, from VIN to its GND pin on the
/// negative output). Of at most `max`, or for a regulator not polarized.
fn across_caps(cx: &Ctx, part: PartId, net: NetId, max: f64) -> Vec<PartId> {
    let b = cx.board();
    let power = cx.power();
    let regulator = cx.classes().get(part).is_regulator();
    let others: Vec<NetId> = part_nets(b, part)
        .into_iter()
        .filter(|m| {
            *m != net && !power.is_ground(*m) && power_in_by_part(cx.view(), *m).contains_key(&part)
        })
        .collect();
    let mut out: Vec<PartId> = net_pins(b, net)
        .map(|q| b.pin(q).part)
        .filter(|c| {
            cx.fitted(*c)
                && cx.classes().get(*c).is_capacitor()
                && (cx.values().get(*c).value.is_none_or(|v| v <= max)
                    || (regulator && non_polarized(cx, *c)))
                && part_nets(b, *c).iter().any(|m| others.contains(m))
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

inventory::submit!(Registered(&Dec7));

#[cfg(test)]
mod tests {
    #[test]
    fn too_few_per_pin() {
        let found = crate::testing::fingerprints(&super::Dec7, "dec-7_caps_per_pin");
        assert_eq!(found, ["DEC-7:net +3V3|part U1"], "{found:?}");
    }

    #[test]
    fn capacitors_of_the_own_sheet_first() {
        // U2 has two supply pins and two capacitors on its sheet; U1 on another sheet has one pin and no capacitor
        // there; U3's VREF_A is no supply pin
        let found = crate::testing::fingerprints(&super::Dec7, "dec-7_caps_per_sheet");
        assert_eq!(found, ["DEC-7:net +3V3|part U1"], "{found:?}");
    }

    #[test]
    fn regulator_input_caps() {
        let found = crate::testing::fingerprints(&super::Dec7, "dec-7_regulator_caps");
        assert_eq!(
            found,
            ["DEC-7:net +12V|part U2", "DEC-7:net +3V3|part U3"],
            "{found:?}"
        );
    }
}

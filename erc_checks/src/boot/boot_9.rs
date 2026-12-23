//! `BOOT-9` Strapping pin shared with a peripheral signal without a series resistor

use super::boot_pins::{Level, level, role_source, with_role};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::pin_name::{PinFunction, functions};
use erc_analysis::pins::{Drive, PinUse, named_pins};
use erc_analysis::value::format_si;
use erc_model::part_data::{ResetRole, ResetState, StrapLevel, StrapSets};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Boot9;

static META: CheckMeta = CheckMeta {
    id: "BOOT-9",
    category: "BOOT",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[Param {
        name: "load_share_max",
        default: 0.3,
        unit: "",
        doc: "largest share of the supply by which a driven signal may move a strap off its level, by its series resistor against the strap resistor",
        choices: &[],
    }],
};

/// Most parts between a strap and a pin that loads it
const SERIES_PARTS_MAX: usize = 2;

/// A pin read at reset and what holds it
pub(super) struct Strap {
    pub(super) pin: PinId,
    pub(super) net: NetId,
    pub(super) level: StrapLevel,
    /// The strap resistors and their sum; `None` for the pull inside the part alone
    pub(super) outside: Option<(Vec<PartId>, f64)>,
    pub(super) fact: (String, Provenance),
}

/// How another part's pin works against a strap
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum How {
    /// A pull inside the part, about as strong as the one inside the strapped part
    Pulls,
    /// An output
    Drives,
}

struct Load {
    pin: PinId,
    how: How,
    /// `pulled down in reset`
    text: &'static str,
    source: Provenance,
}

/// One cause: the strapped part, the part that loads it, how, and whether the straps are to read high
type Cause = (PartId, PartId, How, bool);

impl Check for Boot9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The straps that another part's pin works against at reset with too little resistance in between: a pull
    /// inside it against a strap with no resistor of its own, an output against any strap resistor
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut causes: BTreeMap<Cause, Vec<(Strap, Load)>> = BTreeMap::new();
        for strap in straps(cx) {
            if let Some(load) = load(cx, &strap) {
                let cause = (
                    b.pin(strap.pin).part,
                    b.pin(load.pin).part,
                    load.how,
                    strap.level == StrapLevel::High,
                );
                causes.entry(cause).or_default().push((strap, load));
            }
        }
        causes
            .into_iter()
            .map(|(cause, loaded)| finding(cx, cause, &loaded))
            .collect()
    }
}

/// The strap pins the part data marks and the BOOT0 pins read as delivered, each with one level it is held at
pub(super) fn straps(cx: &Ctx) -> Vec<Strap> {
    let mut out = Vec::new();
    for (part, entry) in &cx.part_data().entries {
        for data in &entry.data.pins {
            let Some(marked) = &data.strap else {
                continue;
            };
            let [pin] = named_pins(cx.view(), *part, &data.names)[..] else {
                continue;
            };
            let source = Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            };
            let read = format!("read at reset ({})", data.doc);
            // An address strap with a load and no resistor of its own is ETH-4's
            let addressed =
                marked.resistor_with_load && matches!(marked.sets, Some(StrapSets::PhyAddress(_)));
            out.extend(
                strap(cx, pin, (read, source)).filter(|s| s.outside.is_some() || !addressed),
            );
        }
    }
    out.extend(
        with_role(cx, ResetRole::Boot0)
            .filter_map(|pin| strap(cx, pin, ("BOOT0, read at reset".to_owned(), role_source()))),
    );
    out
}

/// A strap with what holds it; `None` for one on a rail or ground, pulled both ways, pulled by a value that does not
/// read, or held by nothing
fn strap(cx: &Ctx, pin: PinId, fact: (String, Provenance)) -> Option<Strap> {
    let net = connected(cx, pin)?;
    if cx.power().is_power_net(net) {
        return None;
    }
    let held = level(cx, net);
    let ties = (Level::strongest(&held.up), Level::strongest(&held.down));
    let (level, outside) = match ties {
        (Some(tie), None) => (StrapLevel::High, Some((tie.parts.clone(), tie.ohms?))),
        (None, Some(tie)) => (StrapLevel::Low, Some((tie.parts.clone(), tie.ohms?))),
        (None, None) => {
            let pull = cx.pins().get(pin)?.pull.as_ref()?;
            (StrapLevel::from(pull.value.side), None)
        }
        (Some(_), Some(_)) => return None,
    };
    Some(Strap {
        pin,
        net,
        level,
        outside,
        fact,
    })
}

/// The first pin of another part that the strap does not win against
fn load(cx: &Ctx, strap: &Strap) -> Option<Load> {
    let b = cx.board();
    let own = b.pin(strap.pin).part;
    line(cx, strap.net).into_iter().find_map(|(net, series)| {
        let series = series?;
        net_pins(b, net)
            .filter(|p| b.pin(*p).part != own && cx.fitted(b.pin(*p).part))
            .filter_map(|p| against(cx, p, strap.level, cx.classes().get(own)))
            .find(|load| loses(cx, strap, load.how, series))
    })
}

/// Whether a strap loses against a load behind `series` ohms. A strap resistor is far stronger than a pull inside
/// a chip; against an output it makes a divider with the series resistor.
pub(super) fn loses(cx: &Ctx, strap: &Strap, how: How, series: f64) -> bool {
    match (&strap.outside, how) {
        (None, How::Pulls) => true,
        (Some(_), How::Pulls) => false,
        // The strength of a pull inside the part is seldom stated
        (None, How::Drives) => series <= 0.0,
        (Some((_, ohms)), How::Drives) => {
            let sum = ohms + series;
            sum > 0.0 && ohms / sum > cx.param(&META, "load_share_max")
        }
    }
}

/// `net` and the signal nets at most two series parts away, with the resistance to each
pub(super) fn line(cx: &Ctx, net: NetId) -> Vec<(NetId, Option<f64>)> {
    let graph = cx.conduction();
    let limits = Limits {
        parts_max: SERIES_PARTS_MAX,
        stop_at_power: true,
    };
    let mut out = vec![(net, Some(0.0))];
    out.extend(
        graph
            .reach(cx.power(), net, Mode::Dc, limits)
            .into_iter()
            .filter(|path| !cx.power().is_power_net(path.end))
            .filter(|path| {
                path.edges.iter().all(|i| {
                    matches!(
                        graph.edges[*i].element,
                        Element::Resistor(_) | Element::Short | Element::Ferrite | Element::Fuse
                    )
                })
            })
            .map(|path| (path.end, path.ohms)),
    );
    out
}

/// What a pin does against a strap's level while the board comes out of reset; `None` when nothing says it does
fn against(cx: &Ctx, pin: PinId, level: StrapLevel, strapped: PartClass) -> Option<Load> {
    let class = cx.classes().get(cx.board().pin(pin).part);
    if !class.is_ic() {
        return None;
    }
    let model = cx.pins().get(pin)?;
    let high = level == StrapLevel::High;
    let load = |how: How, text: &'static str, source: &Provenance| {
        Some(Load {
            pin,
            how,
            text,
            source: source.clone(),
        })
    };
    if let Some(reset) = &model.reset {
        return match reset.value {
            ResetState::PullUp if !high => load(How::Pulls, "pulled up in reset", &reset.source),
            ResetState::PullDown if high => load(How::Pulls, "pulled down in reset", &reset.source),
            ResetState::High if !high => load(How::Drives, "driven high in reset", &reset.source),
            ResetState::Low if high => load(How::Drives, "driven low in reset", &reset.source),
            _ => None,
        };
    }
    if let Some(pull) = &model.pull
        && StrapLevel::from(pull.value.side) != level
    {
        let text = if high {
            "pulled down inside"
        } else {
            "pulled up inside"
        };
        return load(How::Pulls, text, &pull.source);
    }
    // The receive output of a bus transceiver on an MCU's boot pin is MUX-4's
    let bus = strapped.is_programmable() && matches!(class, PartClass::Transceiver { .. });
    let drive = model.drive.as_ref()?;
    if drive.value != Drive::PushPull || class.is_programmable() || bus {
        return None;
    }
    let sends = functions(&cx.board().pin(pin).name)
        .iter()
        .any(|f| f.function == PinFunction::UartTx);
    if sends && !high {
        return load(How::Drives, "a UART output, high while idle", &drive.source);
    }
    (cx.pins().what(pin) == Some(PinUse::ClockOut))
        .then(|| load(How::Drives, "a clock output", &drive.source))
        .flatten()
}

fn finding(cx: &Ctx, (_, other, how, high): Cause, loaded: &[(Strap, Load)]) -> Finding {
    let b = cx.board();
    let straps: Vec<PinId> = loaded.iter().map(|(s, _)| s.pin).collect();
    let loads: BTreeSet<PinId> = loaded.iter().map(|(_, l)| l.pin).collect();
    let resistors: BTreeSet<PartId> = loaded
        .iter()
        .filter_map(|(s, _)| s.outside.as_ref())
        .flat_map(|(parts, _)| parts.iter().copied())
        .collect();
    let level = if high { "high" } else { "low" };
    let holder = if resistors.is_empty() {
        "the pull inside the part".to_owned()
    } else {
        designators(cx, resistors.iter().copied())
    };
    let straps_text = pin_list(cx, &straps);
    let loads_text = pin_list(cx, &loads.iter().copied().collect::<Vec<_>>());
    let (noun, verb) = match straps.len() {
        1 => ("strap", "is"),
        _ => ("straps", "are"),
    };
    let (message, fix) = match how {
        How::Pulls => (
            format!(
                "{noun} {straps_text} {verb} held {level} at reset only by {holder}, and a pull inside another part, at {loads_text}, works against it: the level read is not certain"
            ),
            format!("a strap resistor of a few kΩ to the {level} level on each of these pins"),
        ),
        How::Drives => (
            format!(
                "{noun} {straps_text} {verb} held {level} at reset by {holder}, but {loads_text} drives the line without enough resistance in between, so the strap does not win"
            ),
            format!(
                "a series resistor towards {} of several times the strap resistor, or another pin for the signal",
                b.part(other).designator
            ),
        ),
    };
    let mut f = cx
        .finding(&META)
        .pins(straps)
        .related_pins(loads)
        .related_parts(resistors)
        .related_parts([other])
        .message(message)
        .fix(fix);
    for (strap, load) in loaded {
        let (value, source) = &strap.fact;
        f = f.fact(b.pin_name(strap.pin), value, source.clone()).fact(
            b.pin_name(load.pin),
            load.text,
            load.source.clone(),
        );
        if let Some((parts, ohms)) = &strap.outside {
            let name = designators(cx, parts.iter().copied());
            f = f
                .fact(
                    format!("{name} strap resistance"),
                    format_si(*ohms, Unit::Ohm),
                    Provenance::Derived {
                        rule: "sum of the resistors to the rail or ground".into(),
                    },
                )
                .input(format!("{name}.value"), ohms);
        }
    }
    f.build()
}

inventory::submit!(Registered(&Boot9));

#[cfg(test)]
mod tests {
    #[test]
    fn loaded_straps() {
        // The MODE straps of U1 on GPIOs of U2 that are pulled down in reset, BOOT0 of U7 on the UART output of
        // U8. Right or not judged: U3 with strap resistors, U5 on GPIOs that are open in reset, U9 with a series
        // resistor of ten times the strap resistor
        let found = crate::testing::fingerprints(&super::Boot9, "boot-9_loaded_straps");
        assert_eq!(
            found,
            ["BOOT-9:pin U1.6|pin U1.7|pin U1.8", "BOOT-9:pin U7.61"],
            "{found:?}"
        );
    }
}

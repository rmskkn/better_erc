//! `BOOT-2` Strapping pin shared with a signal that another device may drive at reset

use super::boot_9::{How, Strap, line, loses, straps};
use super::boot_pins::with_role;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pin_name::{PinFunction, functions};
use erc_analysis::pins::{Drive, PinUse, named_pins};
use erc_analysis::value::format_si;
use erc_model::part_data::ResetRole;
use erc_model::{PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Boot2;

static META: CheckMeta = CheckMeta {
    id: "BOOT-2",
    category: "BOOT",
    severity: Severity::Error,
    tier: Tier::Hard,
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
    params: &[],
};

/// Pins whose output says nothing against a strap: a UART output idles high and a clock runs (`BOOT-9`), a data
/// output of an SPI device is off until it is selected, a flag output only pulls low when there is something to tell
const LEFT_OUT: [PinFunction; 7] = [
    PinFunction::UartTx,
    PinFunction::UartRts,
    PinFunction::SpiMiso,
    PinFunction::Interrupt,
    PinFunction::PowerGood,
    PinFunction::Fault,
    PinFunction::ClockOut,
];

/// An output on the line of a strap, with the source of its being one
struct Output {
    pin: PinId,
    source: Provenance,
}

impl Check for Boot2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The straps that share their line with a push-pull output of another IC that nothing says the reset level of,
    /// with too little resistance in between for the strap to win: one finding for each pair of parts
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let own = own_straps(cx);
        let mut pairs: BTreeMap<(PartId, PartId), Vec<(Strap, Output)>> = BTreeMap::new();
        for strap in straps(cx) {
            if only_boot(cx, strap.pin) {
                continue;
            }
            if let Some(output) = output(cx, &strap, &own) {
                let pair = (b.pin(strap.pin).part, b.pin(output.pin).part);
                pairs.entry(pair).or_default().push((strap, output));
            }
        }
        pairs
            .into_iter()
            .map(|((_, other), shared)| finding(cx, other, &shared))
            .collect()
    }
}

/// Whether a pin does nothing but choose the boot memory: what drives a BOOT0 pin without a GPIO is there to choose
fn only_boot(cx: &Ctx, pin: PinId) -> bool {
    with_role(cx, ResetRole::Boot0).any(|p| p == pin) && !cx.mcu_pins().pins.contains_key(&pin)
}

/// The strap pins of all parts: they are inputs while the part is in reset, whatever they drive later
fn own_straps(cx: &Ctx) -> BTreeSet<PinId> {
    cx.part_data()
        .entries
        .iter()
        .flat_map(|(part, entry)| {
            entry
                .data
                .pins
                .iter()
                .filter(|data| data.strap.is_some())
                .flat_map(|data| &data.names)
                .flat_map(move |name| named_pins(cx.view(), *part, std::slice::from_ref(name)))
        })
        .collect()
}

/// The first output on the line of a strap that the strap does not win against
fn output(cx: &Ctx, strap: &Strap, own: &BTreeSet<PinId>) -> Option<Output> {
    let b = cx.board();
    let strapped = b.pin(strap.pin).part;
    line(cx, strap.net).into_iter().find_map(|(net, series)| {
        if !loses(cx, strap, How::Drives, series?) {
            return None;
        }
        net_pins(b, net)
            .filter(|p| b.pin(*p).part != strapped && cx.fitted(b.pin(*p).part))
            .filter(|p| !own.contains(p))
            .find_map(|pin| {
                let source = drives(cx, pin, cx.classes().get(strapped))?;
                Some(Output { pin, source })
            })
    })
}

/// Where a pin is said to be a push-pull output of a part that may drive either level while the strap is read. `None`
/// for one with a known state in reset (`BOOT-9`), one that firmware sets up, and one that passes on a level of
/// another net.
fn drives(cx: &Ctx, pin: PinId, strapped: PartClass) -> Option<Provenance> {
    let class = cx.classes().get(cx.board().pin(pin).part);
    let passes_on = matches!(
        class,
        PartClass::Translator { .. }
            | PartClass::Isolator
            | PartClass::AnalogSwitch
            | PartClass::Logic { .. }
    );
    // The receive output of a bus transceiver on an MCU's boot pin is MUX-4's
    let bus = strapped.is_programmable() && matches!(class, PartClass::Transceiver { .. });
    if !class.is_ic() || class.is_programmable() || passes_on || bus {
        return None;
    }
    let model = cx.pins().get(pin)?;
    let drive = model.drive.as_ref()?;
    let left_out = functions(&cx.board().pin(pin).name)
        .iter()
        .any(|f| LEFT_OUT.contains(&f.function))
        || cx.pins().what(pin) == Some(PinUse::ClockOut);
    let unknown = model.reset.is_none() && model.pull.is_none();
    (drive.value == Drive::PushPull && unknown && !left_out).then(|| drive.source.clone())
}

fn finding(cx: &Ctx, other: PartId, shared: &[(Strap, Output)]) -> Finding {
    let b = cx.board();
    let straps: Vec<PinId> = shared.iter().map(|(s, _)| s.pin).collect();
    let outputs: BTreeSet<PinId> = shared.iter().map(|(_, o)| o.pin).collect();
    let resistors: BTreeSet<PartId> = shared
        .iter()
        .filter_map(|(s, _)| s.outside.as_ref())
        .flat_map(|(parts, _)| parts.iter().copied())
        .collect();
    let (noun, verb) = match straps.len() {
        1 => ("strap", "shares its line"),
        _ => ("straps", "share their lines"),
    };
    let holder = if resistors.is_empty() {
        "the pull inside the part".to_owned()
    } else {
        designators(cx, resistors.iter().copied())
    };
    let mut f = cx
        .finding(&META)
        .pins(straps.iter().copied())
        .related_pins(outputs.iter().copied())
        .related_parts(resistors)
        .related_parts([other])
        .message(format!(
            "{noun} {} {verb} with an output of another part, {}: if that part drives it while the strap is read at reset, {holder} does not win",
            pin_list(cx, &straps),
            pin_list(cx, &outputs.iter().copied().collect::<Vec<_>>())
        ))
        .fix(format!(
            "move the signal to another pin, keep {} in reset or its output off until the strap is read, or put a series resistor of several times the strap resistor towards it",
            b.part(other).designator
        ));
    for (strap, output) in shared {
        let (value, source) = &strap.fact;
        f = f
            .fact(b.pin_name(strap.pin), value, source.clone())
            .fact(
                b.pin_name(output.pin),
                "a push-pull output",
                output.source.clone(),
            )
            .input(
                format!("{} level", b.pin_name(strap.pin)),
                strap.level.name(),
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

inventory::submit!(Registered(&Boot2));

#[cfg(test)]
mod tests {
    // The BOOT0 of U1, also a GPIO, on the time pulse of U2; the MTDI strap of U5, held by the pull inside it, on that
    // of U6. Right: U3 with a series resistor of ten times the strap resistor, and the other straps of U5 on an
    // open-collector output, an SPI data output and a pull-up.
    #[test]
    fn straps_shared_with_an_output() {
        let found = crate::testing::fingerprints(&super::Boot2, "boot-2_shared_straps");
        assert_eq!(found, ["BOOT-2:pin U1.61", "BOOT-2:pin U5.14"], "{found:?}");
    }
}

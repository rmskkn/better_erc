//! `LIB-7` Pin name hides a shared special function

use crate::boot::boot_pins::role_source;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_degree;
use erc_model::part_data::ResetRole;
use erc_model::{PartId, PinId};
use std::collections::BTreeMap;

pub struct Lib7;

static META: CheckMeta = CheckMeta {
    id: "LIB-7",
    category: "LIB",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PinFunctions],
    overlaps: &[],
    params: &[],
};

impl Check for Lib7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The connected GPIOs of an MCU that are its reset input, a boot pin it reads or its SWD port as delivered,
    /// when neither the symbol's pin name, an alternate function of the pin nor the net's name says so. One finding
    /// per part.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut hidden: BTreeMap<PartId, Vec<(PinId, &'static str)>> = BTreeMap::new();
        for pin in cx.mcu_pins().pins.keys() {
            let inst = b.pin(*pin);
            if inst.net.is_none_or(|net| net_degree(b, net) < 2) {
                continue;
            }
            for role in cx.mcu_pins().at_reset(*pin) {
                if let Some((name, words)) = named(*role)
                    && !visible(cx, *pin, words)
                {
                    hidden.entry(inst.part).or_default().push((*pin, name));
                }
            }
        }
        hidden
            .into_iter()
            .map(|(part, pins)| finding(cx, part, &pins))
            .collect()
    }
}

/// The name of a role in ST's datasheets and the words that tell a reader of it. The JTAG pins beside SWD are left
/// out: they are free as soon as SWD is used.
fn named(role: ResetRole) -> Option<(&'static str, &'static [&'static str])> {
    match role {
        ResetRole::Reset => Some(("NRST", &["NRST"])),
        ResetRole::Boot0 => Some(("BOOT0", &["BOOT"])),
        ResetRole::Swdio => Some(("SWDIO", &["SWD", "TMS"])),
        ResetRole::Swclk => Some(("SWCLK", &["SWCLK", "SWCK", "TCK"])),
        _ => None,
    }
}

/// Whether the schematic shows one of the words at a pin
fn visible(cx: &Ctx, pin: PinId, words: &[&str]) -> bool {
    let b = cx.board();
    let inst = b.pin(pin);
    let says = |text: &str| {
        let text = text.to_uppercase();
        words.iter().any(|w| text.contains(w))
    };
    let mut alternates = b
        .part(inst.part)
        .symbol
        .into_iter()
        .flat_map(|s| &b.symbols[s.index()].pins)
        .filter(|d| d.number == inst.number)
        .flat_map(|d| &d.alternates);
    says(&inst.name)
        || inst.net.is_some_and(|net| says(&b.net(net).name))
        || alternates.any(|a| says(&a.name))
}

fn finding(cx: &Ctx, part: PartId, pins: &[(PinId, &'static str)]) -> Finding {
    let b = cx.board();
    let name = |pin: &PinId| &b.pin(*pin).name;
    let listed: Vec<String> = pins
        .iter()
        .map(|(pin, role)| format!("{} ({}) is {role}", b.pin_name(*pin), name(pin)))
        .collect();
    let renamed: Vec<String> = pins
        .iter()
        .map(|(pin, role)| format!("{}-{role}", name(pin)))
        .collect();
    let mut f = cx
        .finding(&META)
        .part(part)
        .pins(pins.iter().map(|(pin, _)| *pin))
        .message(format!(
            "{} from reset on, which its symbol does not say",
            and_list(&listed)
        ));
    for (pin, role) in pins {
        f = f.fact(
            format!("{} at reset", b.pin_name(*pin)),
            role,
            role_source(),
        );
    }
    f.fix(format!("name the symbol's pins {}", and_list(&renamed)))
        .build()
}

inventory::submit!(Registered(&Lib7));

#[cfg(test)]
mod tests {
    #[test]
    fn hidden_reset_functions() {
        // U1 with PF2 and PA13 on nets that say nothing of their roles, U2 with PB8. Right or not judged: U3 with
        // full names, U4 whose symbol has them as alternate functions, U5 whose nets name them, U6 with PF2 open
        let found = crate::testing::fingerprints(&super::Lib7, "lib-7_hidden_reset_function");
        assert_eq!(
            found,
            [
                "LIB-7:part U1|pin U1.10|pin U1.35",
                "LIB-7:part U2|pin U2.61"
            ],
            "{found:?}"
        );
    }
}

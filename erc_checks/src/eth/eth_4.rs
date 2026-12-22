//! `ETH-4` PHY address straps unset, duplicate or 0

use super::eth_straps::{Held, Phy, StrapPin, datasheet, held, others, phys};
use crate::mem::line_nets;
use crate::meta::*;
use crate::text::{and_list, designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::interface::is_mdio;
use erc_model::part_data::{PinData, PullSide, StrapLevel, StrapSets};
use erc_model::{NetId, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Eth4;

static META: CheckMeta = CheckMeta {
    id: "ETH-4",
    category: "ETH",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Eth4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The PHYs the part database gives address straps for: straps that nothing holds, or that only the internal
    /// pull holds although the datasheet asks for a resistor beside a load; the address the straps make, against
    /// those of the other PHYs on the MDIO bus and against the one the part gives a special meaning
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let phys = phys(cx);
        let mut out: Vec<Finding> = phys.iter().filter_map(|phy| unset(cx, phy)).collect();
        let addressed: Vec<(&Phy, u32)> = phys
            .iter()
            .filter_map(|phy| Some((phy, address(cx, phy)?)))
            .collect();
        out.extend(
            addressed
                .iter()
                .filter_map(|(phy, address)| reserved(cx, phy, *address)),
        );
        out.extend(duplicates(cx, &addressed));
        out
    }
}

/// The bit of the address a pin sets
fn address_bit(data: &PinData) -> Option<u8> {
    match data.strap.as_ref()?.sets? {
        StrapSets::PhyAddress(bit) => Some(bit),
        _ => None,
    }
}

/// The address straps of a PHY that the symbol has, with their bits
fn address_straps<'p, 'c>(phy: &'p Phy<'c>) -> impl Iterator<Item = (u8, &'p StrapPin<'c>)> {
    phy.straps
        .iter()
        .filter_map(|s| Some((address_bit(s.data)?, s)))
}

/// The address a PHY is strapped to; `None` when a strap is missing on the symbol or its level is not clear
fn address(cx: &Ctx, phy: &Phy) -> Option<u32> {
    let described = phy.entry.data.pins.iter();
    let count = described.filter(|p| address_bit(p).is_some()).count();
    let mut found = 0;
    let mut address = 0;
    for (bit, strap) in address_straps(phy) {
        found += 1;
        if held(cx, strap).level()? == StrapLevel::High {
            address |= 1_u32.checked_shl(bit.into())?;
        }
    }
    (found > 0 && found == count).then_some(address)
}

/// The finding on address straps that no resistor sets where the datasheet needs one
fn unset(cx: &Ctx, phy: &Phy) -> Option<Finding> {
    let mut open: Vec<&StrapPin> = Vec::new();
    let mut loaded: Vec<&StrapPin> = Vec::new();
    let mut loads: BTreeSet<PinId> = BTreeSet::new();
    for (_, strap) in address_straps(phy) {
        match held(cx, strap) {
            Held::Open => open.push(strap),
            Held::Inside(_) if strap.strap.resistor_with_load => {
                let on_line: Vec<PinId> = connected(cx, strap.pin)
                    .into_iter()
                    .flat_map(|net| others(cx, strap.pin, net))
                    .collect();
                if !on_line.is_empty() {
                    loaded.push(strap);
                    loads.extend(on_line);
                }
            }
            _ => {}
        }
    }
    let pins = |straps: &[&StrapPin]| straps.iter().map(|s| s.pin).collect::<Vec<PinId>>();
    let mut what = Vec::new();
    if !open.is_empty() {
        what.push(format!(
            "nothing sets {} at reset",
            pin_list(cx, &pins(&open))
        ));
    }
    if !loaded.is_empty() {
        let loads: Vec<PinId> = loads.iter().copied().collect();
        what.push(format!(
            "only the internal pull sets {} beside the load {}, and the datasheet asks for a resistor there",
            pin_list(cx, &pins(&loaded)),
            pin_list(cx, &loads)
        ));
    }
    if what.is_empty() {
        return None;
    }
    let mut f = cx
        .finding(&META)
        .part(phy.part)
        .pins(pins(&open))
        .pins(pins(&loaded))
        .related_pins(loads)
        .message(format!(
            "PHY address of {}: {}",
            designators(cx, [phy.part]),
            and_list(&what)
        ));
    for strap in open.iter().chain(&loaded) {
        f = f.fact(
            format!("{} strap", cx.board().pin_name(strap.pin)),
            strap
                .data
                .pull
                .as_ref()
                .map_or("no internal pull", |p| match p.side {
                    PullSide::Up => "internal pull-up",
                    PullSide::Down => "internal pull-down",
                }),
            datasheet(&strap.data.doc),
        );
    }
    Some(
        f.fix("a pull resistor on each address strap, of the value the datasheet gives, to the level of the address wanted")
            .build(),
    )
}

/// The finding on a PHY strapped to the address its datasheet gives a special meaning
fn reserved(cx: &Ctx, phy: &Phy, address: u32) -> Option<Finding> {
    let figure = phy.entry.data.figures.get("phy_address_reserved")?;
    if figure.typ? != f64::from(address) {
        return None;
    }
    Some(
        with_straps(cx, cx.finding(&META).part(phy.part), phy)
            .message(format!(
                "{} is strapped to MDIO address {address}, which the datasheet gives a special meaning",
                designators(cx, [phy.part])
            ))
            .fact("special address", address, datasheet(&figure.doc))
            .input("address", address)
            .fix("straps for another address")
            .build(),
    )
}

/// The nets of the MDIO pins of a PHY, with those one series resistor away
fn mdio_line(cx: &Ctx, part: PartId) -> BTreeSet<NetId> {
    let b = cx.board();
    b.part(part)
        .pins
        .iter()
        .filter(|p| is_mdio(&b.pin(**p).name))
        .filter_map(|p| connected(cx, *p))
        .filter(|net| !cx.power().is_power_net(*net))
        .flat_map(|net| line_nets(cx, net))
        .collect()
}

/// The nets of an MDIO bus and the PHYs on it
type Bus<'p, 'c> = (BTreeSet<NetId>, Vec<&'p Phy<'c>>);

/// The PHYs on one MDIO bus with one address, a finding for each such group
fn duplicates(cx: &Ctx, phys: &[(&Phy, u32)]) -> Vec<Finding> {
    let mut by_address: BTreeMap<u32, Vec<Bus>> = BTreeMap::new();
    for (phy, address) in phys {
        let mut line = mdio_line(cx, phy.part);
        let mut members = vec![*phy];
        let buses = by_address.entry(*address).or_default();
        // The buses this PHY's line touches are one bus
        let mut apart = Vec::new();
        for (nets, mut on_bus) in std::mem::take(buses) {
            if nets.is_disjoint(&line) {
                apart.push((nets, on_bus));
            } else {
                line.extend(nets);
                on_bus.append(&mut members);
                members = on_bus;
            }
        }
        apart.push((line, members));
        *buses = apart;
    }
    let mut out = Vec::new();
    for (address, buses) in by_address {
        for (_, members) in buses.into_iter().filter(|(_, m)| m.len() > 1) {
            let parts = members.iter().map(|phy| phy.part);
            let mut f = cx
                .finding(&META)
                .parts(parts.clone())
                .message(format!(
                    "{} share one MDIO bus and are all strapped to address {address}: they answer together",
                    designators(cx, parts)
                ))
                .input("address", address);
            for phy in members {
                f = with_straps(cx, f, phy);
            }
            out.push(
                f.fix("different address straps on each PHY of the bus")
                    .build(),
            );
        }
    }
    out
}

/// Adds the level of each address strap, the resistors that set it and its place in the datasheet
fn with_straps<'c, 'a>(
    cx: &Ctx,
    mut f: crate::finding::FindingBuilder<'c, 'a>,
    phy: &Phy,
) -> crate::finding::FindingBuilder<'c, 'a> {
    for (_, strap) in address_straps(phy) {
        let held = held(cx, strap);
        let Some(level) = held.level() else {
            continue;
        };
        let by = match &held {
            Held::Outside(_, parts) if parts.is_empty() => "tied".to_owned(),
            Held::Outside(_, parts) => designators(cx, parts.iter().copied()),
            _ => "internal pull".to_owned(),
        };
        if let Held::Outside(_, parts) = held {
            f = f.related_parts(parts);
        }
        f = f.related_pins([strap.pin]).fact(
            pin_list(cx, &[strap.pin]),
            format!("{} ({by})", level.name()),
            datasheet(&strap.data.doc),
        );
    }
    f
}

inventory::submit!(Registered(&Eth4));

#[cfg(test)]
mod tests {
    #[test]
    fn address_straps() {
        // Right: U5 and U6 at 0 and 1 on one bus, U7 at address 1 on a bus of its own by its internal pulls
        let found = crate::testing::fingerprints(&super::Eth4, "eth-4_phy_address");
        assert_eq!(
            found,
            [
                "ETH-4:part U2|part U3",
                "ETH-4:part U8",
                "ETH-4:part U9|pin U9.10",
            ],
            "{found:?}"
        );
    }
}

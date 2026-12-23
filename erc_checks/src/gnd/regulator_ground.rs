//! The local ground of a single regulator, which `GND-1` and `GND-3` leave alone

use super::isolation::Isolation;
use crate::Ctx;
use erc_analysis::graph::{net_parts, part_nets};
use erc_analysis::power_tree::ConverterKind;
use erc_model::{NetId, PartClass, PartId};
use std::collections::{BTreeMap, BTreeSet};

/// Whether a ground is the local one of a single regulator, as its datasheet asks for: the regulator and its own parts
/// alone are on it, and one joint takes it to the ground of the regulator's other pins
pub(super) fn is_regulator_ground(cx: &Ctx, ground: NetId, isolation: &Isolation) -> bool {
    let b = cx.board();
    let on: BTreeSet<PartId> = net_parts(b, &[ground])
        .into_iter()
        .filter(|p| cx.fitted(*p))
        .collect();
    let mut regulators = cx
        .power_tree()
        .converters
        .iter()
        .filter(|c| !matches!(c.kind, ConverterKind::LoadSwitch | ConverterKind::Charger))
        .map(|c| c.part)
        .filter(|p| on.contains(p));
    let Some(regulator) = regulators.next() else {
        return false;
    };
    if regulators.any(|p| p != regulator) {
        return false;
    }
    let pins = part_nets(b, regulator);
    let ties: BTreeMap<PartId, &BTreeSet<NetId>> = isolation
        .joints
        .iter()
        .filter(|(part, grounds)| *part != regulator && grounds.contains(&ground))
        .map(|(part, grounds)| (*part, grounds))
        .collect();
    let one_joint = ties.len() <= 1
        && ties.values().all(|grounds| {
            let mut far = grounds.iter().filter(|g| **g != ground);
            far.all(|g| pins.contains(g))
        });
    one_joint
        && on
            .iter()
            .filter(|p| **p != regulator && !ties.contains_key(p))
            .all(|p| serves(cx, *p, &pins, &mut BTreeSet::from([ground])))
}

/// Whether a part is a passive one of the regulator with these nets: its other end is on a pin of the regulator, or on
/// a net that leads to more such parts and nowhere else (the middle of a compensation network)
fn serves(cx: &Ctx, part: PartId, pins: &BTreeSet<NetId>, seen: &mut BTreeSet<NetId>) -> bool {
    let class = cx.classes().get(part);
    let passive = class.is_resistor()
        || class.is_thermistor()
        || class.is_capacitor()
        || class == PartClass::TestPoint;
    passive
        && part_nets(cx.board(), part).into_iter().all(|net| {
            if pins.contains(&net) || !seen.insert(net) {
                return true;
            }
            !cx.power().is_power_net(net)
                && net_parts(cx.board(), &[net])
                    .into_iter()
                    .filter(|p| cx.fitted(*p))
                    .all(|p| serves(cx, p, pins, seen))
        })
}

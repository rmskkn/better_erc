//! What a rail that is off gets from one that is on, back through a converter or a switch: shared by `BKF-4`, `BKF-5`
//! and `RAIL-13`

use crate::losses::rail_of;
use crate::meta::CheckMeta;
use crate::text::first_of;
use crate::{Ctx, Finding};
use erc_analysis::power_states::OffWhile;
use erc_model::part_data::Behaviour;
use erc_model::{Fact, NetId, PartClass, PartId, Provenance, natural_cmp};
use std::collections::BTreeSet;

/// Most parts a message names on the rail that is fed
const NAMED_MAX: usize = 4;

/// A rail that is fed while it is off
pub(crate) struct Backfed {
    pub why: Fact<OffWhile>,
    /// The parts that take power from it then
    pub takers: BTreeSet<PartId>,
}

/// Whether `off` can be off while `on` is on, with something on it besides `through` that takes power. A net with
/// capacitors and the input of a regulator alone may be fed: nothing on it runs.
pub(crate) fn backfed(cx: &Ctx, through: PartId, off: NetId, on: NetId) -> Option<Backfed> {
    let states = cx.power_states();
    let why = states.off_while(off, on)?;
    let nets: BTreeSet<NetId> = rail_of(cx, off, Some(through))
        .into_iter()
        .filter(|net| *net == off || states.off_while(*net, on).is_some())
        .collect();
    let takers = takers(cx, &nets, through);
    (!takers.is_empty()).then_some(Backfed { why, takers })
}

/// The fitted parts with a supply pin on the nets, the connectors and the batteries, without `except`
fn takers(cx: &Ctx, nets: &BTreeSet<NetId>, except: PartId) -> BTreeSet<PartId> {
    let b = cx.board();
    let loads = nets
        .iter()
        .filter_map(|net| cx.power_tree().loads.get(net))
        .flatten()
        .map(|pin| b.pin(*pin).part);
    let outside = cx.view().fitted_components().filter(|part| {
        let class = cx.classes().get(*part);
        (class.is_connector() || class == PartClass::Battery)
            && b.part(*part)
                .pins
                .iter()
                .any(|pin| b.pin(*pin).net.is_some_and(|net| nets.contains(&net)))
    });
    loads
        .chain(outside)
        .filter(|part| *part != except)
        .collect()
}

/// Where a statement of the part data about a part comes from
pub(crate) fn stated(behaviour: &Behaviour) -> Provenance {
    Provenance::Datasheet {
        doc: behaviour.doc.clone(),
    }
}

/// The finding about the current through `parts` from the rail that is on into the one that is off
pub(crate) fn finding(
    cx: &Ctx,
    meta: &'static CheckMeta,
    parts: &BTreeSet<PartId>,
    fed: &Backfed,
    path: (&str, Provenance),
    fix: &str,
) -> Finding {
    let b = cx.board();
    let why = &fed.why.value;
    let (off, on) = (&b.net(why.off).name, &b.net(why.on).name);
    let mut takers: Vec<&str> = fed
        .takers
        .iter()
        .map(|part| b.part(*part).designator.as_str())
        .collect();
    takers.sort_by(|a, b| natural_cmp(a, b));
    let (way, source) = path;
    cx.finding(meta)
        .nets([why.off, why.on])
        .parts(parts.iter().copied())
        .related_parts(fed.takers.iter().copied())
        .related_parts(why.parts(b))
        .related_pins(why.pins())
        .message(format!(
            "{off} is off when {}, while {on} is on: {on} feeds {off} through {way}, and with it {}",
            why.reason(b),
            first_of(&takers, NAMED_MAX),
        ))
        .fact(
            format!("{off} off while {on} is on"),
            &why.state,
            fed.why.source.clone(),
        )
        .fact("path", way, source)
        .input("state", &why.state)
        .fix(fix)
        .build()
}

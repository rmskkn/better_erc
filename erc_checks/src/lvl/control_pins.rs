//! What sets the level of a direction or enable pin: a rail, a pull, firmware, or nothing. Shared by `LVL-12`,
//! `LVL-13` and `LVL-14`.

use crate::Ctx;
use erc_analysis::conduction::{Element, Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::part_data::{PullSide, ResetState, WhenOpen};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};

/// What a control pin is on
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Control {
    /// Nothing drives or pulls it
    Open,
    /// Only these pins of parts that run firmware: high-impedance from reset until the firmware sets them
    Firmware(Vec<PinId>),
    Held(Held),
    /// Something whose level at power-up is not known
    Other,
}

/// A level from a power net
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Held {
    pub high: bool,
    /// The rail or ground it is held to
    pub to: NetId,
    /// The resistors on the way; none for a direct connection
    pub through: Vec<PartId>,
    /// Firmware can drive against it
    pub firmware: bool,
}

/// Parts whose pin on a net neither drives nor says where the net goes: their far end is followed instead
pub(super) fn is_passive(class: PartClass) -> bool {
    class.is_resistor()
        || class.is_capacitor()
        || matches!(
            class,
            PartClass::FerriteBead | PartClass::NetTie | PartClass::TestPoint
        )
}

/// What sets the level of `pin`, on its net and behind up to two resistors, ferrites or net ties
pub(super) fn control(cx: &Ctx, pin: PinId) -> Control {
    let b = cx.board();
    let power = cx.power();
    let Some(net) = b.pin(pin).net else {
        return Control::Open;
    };
    let held = |to: NetId, through: Vec<PartId>| Held {
        high: power.is_rail(to),
        to,
        through,
        firmware: false,
    };
    if power.is_power_net(net) {
        return Control::Held(held(net, Vec::new()));
    }
    let graph = cx.conduction();
    let limits = Limits {
        parts_max: 2,
        stop_at_power: true,
    };
    let mut nets = vec![net];
    let mut holds = Vec::new();
    for path in graph.reach(power, net, Mode::Dc, limits) {
        let plain = path.edges.iter().all(|i| {
            matches!(
                graph.edges[*i].element,
                Element::Resistor(_) | Element::Ferrite | Element::Short
            )
        });
        if !plain {
            return Control::Other;
        }
        if power.is_power_net(path.end) {
            holds.push(held(path.end, graph.parts(&path).collect()));
        } else {
            nets.push(path.end);
        }
    }
    let mut firmware = Vec::new();
    for other in nets.iter().flat_map(|n| net_pins(b, *n)) {
        let part = b.pin(other).part;
        let class = cx.classes().get(part);
        let listens = (class.is_ic() || class.is_transistor())
            && cx.pins().drive(other) == Some(Drive::Input);
        if other == pin || !cx.fitted(part) || is_passive(class) || listens {
            continue;
        }
        if !(class.is_programmable() && high_z_at_reset(cx, other)) {
            return Control::Other;
        }
        firmware.push(other);
    }
    let same_level = holds.windows(2).all(|w| w[0].high == w[1].high);
    match holds.into_iter().next() {
        Some(_) if !same_level => Control::Other,
        Some(hold) => Control::Held(Held {
            firmware: !firmware.is_empty(),
            ..hold
        }),
        None if firmware.is_empty() => Control::Open,
        None => Control::Firmware(firmware),
    }
}

/// Whether a controller's pin neither drives nor pulls until firmware sets it: the state of a GPIO in reset, unless
/// the part data states another
fn high_z_at_reset(cx: &Ctx, pin: PinId) -> bool {
    cx.pins().get(pin).is_none_or(|p| {
        let state = p.reset.as_ref().map(|r| r.value);
        p.pull.is_none() && matches!(state, None | Some(ResetState::HighZ | ResetState::Analog))
    })
}

/// The level a pin stays at: held with nothing to drive against it, or open with a pull inside the part
pub(super) fn fixed_level(cx: &Ctx, pin: PinId) -> Option<bool> {
    match control(cx, pin) {
        Control::Held(held) => (!held.firmware).then_some(held.high),
        Control::Open => {
            let pull = cx.pins().get(pin)?.pull.as_ref()?;
            Some(pull.value.side == PullSide::Up)
        }
        Control::Firmware(_) | Control::Other => None,
    }
}

/// Whether the part takes care of the pin when nothing drives it
pub(super) fn may_be_open(cx: &Ctx, pin: PinId) -> bool {
    cx.pins().get(pin).is_some_and(|p| {
        p.pull.is_some() || p.when_open.as_ref().map(|w| w.value) == Some(WhenOpen::Allowed)
    })
}

/// Where it is known from that the pin must not be left open, for a finding's facts: the part data, else the
/// assumption that a pin without a stated pull has none
pub(super) fn open_source(cx: &Ctx, pin: PinId) -> Provenance {
    cx.pins()
        .get(pin)
        .and_then(|p| p.when_open.as_ref())
        .map_or_else(
            || Provenance::Assumed {
                rule: "no pull inside the part is known".into(),
            },
            |w| w.source.clone(),
        )
}

/// Whether the part's outputs are on all the time: every enable pin it has stays at its active level
pub(super) fn always_on(cx: &Ctx, part: PartId) -> bool {
    cx.pins()
        .of_part(cx.view(), part, |u| {
            u.is_enable() || matches!(u, PinUse::OutputEnable { .. })
        })
        .all(|pin| {
            let active = cx.pins().what(pin).and_then(PinUse::runs_high);
            active.is_some() && fixed_level(cx, pin) == active
        })
}

/// `tied to GND`, `held at +3V3 through R4`
pub(super) fn held_text(cx: &Ctx, held: &Held) -> String {
    let net = &cx.board().net(held.to).name;
    if held.through.is_empty() {
        format!("tied to {net}")
    } else {
        let parts = crate::text::designators(cx, held.through.iter().copied());
        format!("held at {net} through {parts}")
    }
}

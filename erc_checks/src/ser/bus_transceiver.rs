//! The CAN and RS-485 transceivers of a board, by the names of their pins, and the nets a pin is wired to over
//! parts in series.

use crate::Ctx;
use erc_analysis::conduction::Element;
use erc_analysis::interface::can_line;
use erc_analysis::names::{Half, active_low};
use erc_model::class::TransceiverKind;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

/// One function a pin name states: `DE/~{RE}` has two
pub(super) struct Function {
    /// Upper case, without marks and separators
    pub name: String,
    pub active_low: bool,
}

/// The functions of a pin's name, one per `/`-separated part
pub(super) fn functions(cx: &Ctx, pin: PinId) -> Vec<Function> {
    let raw = &cx.board().pin(pin).name;
    raw.split(['/', '(', ')'])
        .filter_map(|part| {
            let marked = active_low(part);
            let base = marked.as_ref().map_or(part, |m| m.base.as_str());
            let name: String = base
                .to_uppercase()
                .chars()
                .filter(char::is_ascii_alphanumeric)
                .collect();
            (!name.is_empty()).then_some(Function {
                name,
                active_low: marked.is_some(),
            })
        })
        .collect()
}

/// The pins of a part that state the function `name`, in pin order
fn pins_named(cx: &Ctx, part: PartId, name: &str) -> Vec<PinId> {
    let pins = &cx.board().part(part).pins;
    pins.iter()
        .copied()
        .filter(|p| functions(cx, *p).iter().any(|f| f.name == name))
        .collect()
}

/// The fitted ICs with both lines of a CAN bus
pub(super) fn can_transceivers(cx: &Ctx) -> Vec<PartId> {
    let has = |part: PartId, half: Half| can_pin(cx, part, half).is_some();
    cx.view()
        .fitted_components()
        .filter(|p| cx.classes().get(*p).is_ic())
        .filter(|p| has(*p, Half::Pos) && has(*p, Half::Neg))
        .collect()
}

/// The fitted ICs with both lines of an RS-485 receiver or half-duplex bus, `A` and `B`. A part whose class does
/// not say RS-485 needs a driver enable and a receiver enable beside them; LVDS transceivers have the same pins.
pub(super) fn rs485_transceivers(cx: &Ctx) -> Vec<PartId> {
    let has = |part: PartId, name: &str| !pins_named(cx, part, name).is_empty();
    cx.view()
        .fitted_components()
        .filter(|p| cx.classes().get(*p).is_ic())
        .filter(|p| has(*p, "A") && has(*p, "B"))
        .filter(|p| match cx.classes().get(*p) {
            PartClass::Transceiver { kind: Some(kind) } => kind == TransceiverKind::Rs485,
            _ => has(*p, "DE") && has(*p, "RE") && !says_lvds(cx, *p),
        })
        .collect()
}

fn says_lvds(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let p = b.part(part);
    let symbol = p.symbol.map(|s| &b.symbols[s.index()]);
    [
        p.lib_id.as_str(),
        cx.view().value_text(part).unwrap_or(""),
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str()),
        p.field("Description").unwrap_or(""),
    ]
    .iter()
    .any(|text| text.to_lowercase().contains("lvd"))
}

fn can_pin(cx: &Ctx, part: PartId, half: Half) -> Option<PinId> {
    let b = cx.board();
    let mut pins = b.part(part).pins.iter().copied();
    pins.find(|p| can_line(&b.pin(*p).name) == Some(half))
}

/// The nets of a transceiver's CANH and CANL pins
pub(super) fn can_lines(cx: &Ctx, part: PartId) -> Option<[NetId; 2]> {
    let net = |half: Half| cx.board().pin(can_pin(cx, part, half)?).net;
    Some([net(Half::Pos)?, net(Half::Neg)?])
}

/// The nets of a transceiver's A and B pins
pub(super) fn rs485_lines(cx: &Ctx, part: PartId) -> Option<[NetId; 2]> {
    let net = |name: &str| {
        let mut pins = pins_named(cx, part, name).into_iter();
        pins.find_map(|p| cx.board().pin(p).net)
    };
    Some([net("A")?, net("B")?])
}

/// Whether a transceiver has a pin that switches a termination inside it (`TE`, `TERM`, `TERM_RX`)
pub(super) fn terminates_itself(cx: &Ctx, part: PartId) -> bool {
    ["TE", "TERM", "TERMEN", "TERMRX", "TERMTX"]
        .iter()
        .any(|name| !pins_named(cx, part, name).is_empty())
}

/// The nets joined to `start` by windings, ferrites, fuses, ties and resistors up to `ohms_max`, `start` among
/// them; rails, grounds and jumpers end the way
pub(super) fn wired(cx: &Ctx, start: NetId, ohms_max: f64) -> BTreeSet<NetId> {
    let mut nets = BTreeSet::from([start]);
    let mut open = vec![start];
    while let Some(net) = open.pop() {
        for edge in cx.conduction().edges_at(net) {
            let passes = match edge.element {
                Element::Resistor(Some(ohms)) => ohms <= ohms_max,
                Element::Inductor | Element::Ferrite | Element::Short | Element::Fuse => {
                    cx.classes().get(edge.part) != PartClass::Jumper
                }
                _ => false,
            };
            let far = edge.far(net);
            if passes && !cx.power().is_power_net(far) && nets.insert(far) {
                open.push(far);
            }
        }
    }
    nets
}

//! `LIB-2` Connector pinout against its standard

use crate::conn::{connectors, contacts};
use crate::internals::{InternalsDef, Spec, builtin, named};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::connector::is_shell_pin;
use erc_analysis::names::{Half, Interface, Signal, diff_half, name_signals, pair_halves};
use erc_model::class::ConnectorKind;
use erc_model::system::primary_name;
use erc_model::{
    Facts, NetId, PartClass, PartId, PinId, PinRole, Provenance, RoleKind, natural_cmp,
};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lib2;

static META: CheckMeta = CheckMeta {
    id: "LIB-2",
    category: "LIB",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[],
};

/// Built-in pinouts of debug headers, which `CONN-15` compares
const DEBUG_HEADERS: [&str; 3] = ["swd-10", "jtag-20", "tc2030"];

/// The pinout a connector should have
struct Pinout {
    /// For the message: `the SATA pinout`
    name: String,
    /// The role of each pin that has one, and where it is stated
    roles: BTreeMap<PinId, (PinRole, Provenance)>,
}

/// What a connector's pin carries against what its pinout has there
struct Clash {
    pin: PinId,
    net: NetId,
    wanted: String,
}

impl Check for Lib2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted connector with a known pinout: a ground on another net's pin, a supply on a ground or signal pin,
    /// one interface signal on the pin of another, or the two lines of a pair exchanged. The pinout is the one its
    /// internals state, else a built-in one its symbol or footprint claims.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        connectors(cx)
            .into_iter()
            .filter_map(|part| {
                let pinout = stated(cx, part).or_else(|| claimed(cx, part))?;
                let clashes = clashes(cx, part, &pinout);
                (!clashes.is_empty()).then(|| finding(cx, part, &pinout, clashes))
            })
            .collect()
    }
}

/// The pinout the part's internals or the project file's pin roles state. USB connectors and card sockets, whose
/// pins other checks judge, and debug headers have none here.
fn stated(cx: &Ctx, part: PartId) -> Option<Pinout> {
    let b = cx.board();
    let PartClass::Connector { kind } = cx.classes().get(part) else {
        return None;
    };
    if matches!(
        kind,
        Some(
            ConnectorKind::UsbA
                | ConnectorKind::UsbB
                | ConnectorKind::UsbMicro
                | ConnectorKind::UsbC
                | ConnectorKind::Card
        )
    ) {
        return None;
    }
    let host = cx.board_id.index() == 0;
    let entry = named(b.part(part), cx.config(), host).and_then(|(text, _)| Spec::parse(&text));
    if entry
        .as_ref()
        .is_some_and(|spec| DEBUG_HEADERS.contains(&spec.name.as_str()))
    {
        return None;
    }
    let roles: BTreeMap<PinId, (PinRole, Provenance)> = b
        .part(part)
        .pins
        .iter()
        .filter_map(|pin| {
            let role = b.internals.roles.get(pin).and_then(Facts::resolve)?;
            Some((*pin, (role.value.clone(), role.source.clone())))
        })
        .collect();
    let name = entry.map_or_else(
        || "the pinout stated for it".to_owned(),
        |spec| format!("the {spec} pinout"),
    );
    (!roles.is_empty()).then_some(Pinout { name, roles })
}

/// The built-in pinout a connector claims by what it is: a SATA or DisplayPort connector by its symbol or footprint
/// and its number of contacts, a 4-pin JST SH that carries SDA, SCL, a supply and a ground by its form
fn claimed(cx: &Ctx, part: PartId) -> Option<Pinout> {
    let b = cx.board();
    let numbers: BTreeSet<&str> = b
        .part(part)
        .pins
        .iter()
        .map(|p| b.pin(*p))
        .filter(|p| !is_shell_pin(p))
        .map(|p| p.number.as_str())
        .collect();
    let (entry, what, by) = if is_qwiic(cx, part) {
        (
            "qwiic",
            "the Qwiic and STEMMA QT pinout",
            "a 4-pin JST SH connector with SDA, SCL, a supply and a ground",
        )
    } else {
        let words = words(cx, part);
        let has = |word: &str| words.iter().any(|w| w == word);
        if has("sata") || has("esata") {
            (
                "sata-data",
                "the Serial ATA pinout",
                "symbol or footprint named SATA",
            )
        } else if has("displayport") && !has("mini") && !has("embedded") {
            (
                "displayport",
                "the DisplayPort pinout",
                "symbol or footprint named DisplayPort",
            )
        } else {
            return None;
        }
    };
    let def: &InternalsDef = builtin::get(entry)?;
    let same_pins = numbers.len() == def.pins.len()
        && numbers.iter().all(|number| def.pins.contains_key(*number));
    let roles = b
        .part(part)
        .pins
        .iter()
        .filter_map(|pin| {
            let role = def.pins.get(&b.pin(*pin).number)?.role.clone();
            let rule = by.to_owned();
            Some((*pin, (role, Provenance::Derived { rule })))
        })
        .collect();
    same_pins.then(|| Pinout {
        name: what.to_owned(),
        roles,
    })
}

/// The words of a part's symbol name, description, keywords and footprint, in lower case
fn words(cx: &Ctx, part: PartId) -> Vec<String> {
    let b = cx.board();
    let p = b.part(part);
    let symbol = p.symbol.map(|s| &b.symbols[s.index()]);
    [
        p.lib_id.as_str(),
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str()),
        cx.view().field(part, "Footprint").unwrap_or(""),
    ]
    .iter()
    .flat_map(|text| text.split(|c: char| !c.is_ascii_alphanumeric()))
    .filter(|w| !w.is_empty())
    .map(str::to_lowercase)
    .collect()
}

fn is_qwiic(cx: &Ctx, part: PartId) -> bool {
    let footprint = cx.view().field(part, "Footprint").unwrap_or("");
    if !(footprint.contains("JST_SH_") && footprint.contains("_1x04")) {
        return false;
    }
    let contacts = contacts(cx, part);
    let carries = |signal: Signal| {
        contacts
            .iter()
            .any(|(_, net)| signals(cx, *net).contains(&signal))
    };
    carries(Signal::Sda)
        && carries(Signal::Scl)
        && contacts.iter().any(|(_, net)| cx.power().is_ground(*net))
        && contacts.iter().any(|(_, net)| cx.power().is_rail(*net))
}

/// The interface signals a net's name states; none for a rail or ground
fn signals(cx: &Ctx, net: NetId) -> Vec<Signal> {
    if cx.power().is_power_net(net) {
        return Vec::new();
    }
    name_signals(primary_name(&cx.board().net(net).name))
}

/// The halves of the differential pairs on a connector's contacts, by their net names
fn halves(cx: &Ctx, contacts: &[(PinId, NetId)]) -> BTreeMap<NetId, Half> {
    let b = cx.board();
    let nets: BTreeSet<NetId> = contacts.iter().map(|(_, net)| *net).collect();
    let nets: Vec<NetId> = nets
        .into_iter()
        .filter(|net| !cx.power().is_power_net(*net))
        .collect();
    let names: Vec<&str> = nets
        .iter()
        .map(|net| primary_name(&b.net(*net).name))
        .collect();
    pair_halves(&names)
        .0
        .into_iter()
        .flat_map(|pair| [(nets[pair.pos], Half::Pos), (nets[pair.neg], Half::Neg)])
        .collect()
}

fn clashes(cx: &Ctx, part: PartId, pinout: &Pinout) -> Vec<Clash> {
    let b = cx.board();
    let contacts = contacts(cx, part);
    let halves = halves(cx, &contacts);
    let mut out: Vec<Clash> = contacts
        .iter()
        .filter_map(|&(pin, net)| {
            let (role, _) = pinout.roles.get(&pin)?;
            let clash = kind_clashes(cx, role, net)
                || signal_clashes(cx, role, net)
                || half_clashes(role, &b.pin(pin).name, halves.get(&net).copied());
            let wanted = if role.signal.is_empty() {
                role.kind.name().to_owned()
            } else {
                role.signal.clone()
            };
            clash.then_some(Clash { pin, net, wanted })
        })
        .collect();
    out.sort_by(|x, y| natural_cmp(&b.pin(x.pin).number, &b.pin(y.pin).number));
    out
}

/// A supply or a known signal on a ground pin, a ground or a known signal on a supply pin, and a supply or ground on
/// an output or on the pin of a known signal. A ground pin on a net of any other name may be switched (a fan's).
fn kind_clashes(cx: &Ctx, role: &PinRole, net: NetId) -> bool {
    let power = cx.power();
    let signal = !signals(cx, net).is_empty();
    match role.kind {
        RoleKind::Ground => power.is_rail(net) || signal,
        kind if kind.is_power() => power.is_ground(net) || signal,
        RoleKind::Output => power.is_power_net(net),
        RoleKind::Shield | RoleKind::NotConnected => false,
        _ => {
            let bus = |s: &Signal| matches!(s.interface(), Interface::I2c | Interface::Can);
            let differential = diff_half(&role.signal).is_some();
            power.is_power_net(net) && (differential || name_signals(&role.signal).iter().any(bus))
        }
    }
}

/// Another signal than the pinout has. TX and RX, chip selects and SPI data are named from either side, and swapped
/// lines of CAN are `SER-12`'s.
fn signal_clashes(cx: &Ctx, role: &PinRole, net: NetId) -> bool {
    let plain =
        |s: &Signal| s.interface() != Interface::Uart && !matches!(s, Signal::SpiData | Signal::Cs);
    let wanted = name_signals(&role.signal);
    let carried = signals(cx, net);
    let known = !wanted.is_empty()
        && !carried.is_empty()
        && wanted.iter().all(plain)
        && carried.iter().all(plain);
    let can = |list: &[Signal]| list.iter().all(|s| s.interface() == Interface::Can);
    known
        && !(can(&wanted) && can(&carried))
        && !carried.iter().any(|c| wanted.iter().any(|w| c.fits(*w)))
}

/// The other line of the pair the pinout has. A pin whose symbol names the right line is left to the checks that
/// follow the pair by pin names (`HS-2`, `HS-10`).
fn half_clashes(role: &PinRole, pin_name: &str, carried: Option<Half>) -> bool {
    let line = |name: &str| diff_half(name).map(|d| d.half);
    // `TX-` reads as a UART line too
    let is_bus = name_signals(&role.signal)
        .iter()
        .any(|s| s.interface() != Interface::Uart);
    match (line(&role.signal), carried) {
        (Some(wanted), Some(carried)) if !is_bus => {
            wanted != carried && line(pin_name) != Some(wanted)
        }
        _ => false,
    }
}

fn finding(cx: &Ctx, part: PartId, pinout: &Pinout, clashes: Vec<Clash>) -> Finding {
    let b = cx.board();
    let list: Vec<String> = clashes
        .iter()
        .map(|c| {
            format!(
                "pin {} is {}, not {}",
                b.pin(c.pin).number,
                b.net(c.net).name,
                c.wanted
            )
        })
        .collect();
    let mut finding = cx
        .finding(&META)
        .part(part)
        .related_pins(clashes.iter().map(|c| c.pin))
        .related_nets(clashes.iter().map(|c| c.net))
        .message(format!(
            "connector {} does not follow {}: {}; what is made to the standard and plugged in connects the wrong lines",
            b.part(part).designator,
            pinout.name,
            and_list(&list)
        ));
    for clash in clashes {
        if let Some((_, source)) = pinout.roles.get(&clash.pin) {
            finding = finding.fact(
                format!("{} by the pinout", b.pin_name(clash.pin)),
                clash.wanted,
                source.clone(),
            );
        }
    }
    finding
        .fix("wire the pins as the pinout has them; for a pinout of its own, a connector that no standard cable fits, or the pin roles under [parts.REF.pins] in the project file")
        .build()
}

inventory::submit!(Registered(&Lib2));

#[cfg(test)]
mod tests {
    #[test]
    fn standard_pinouts() {
        // J1 a Qwiic connector the other way round, J3 SATA with the receive lines exchanged, J6 a UART cable header
        // the other way round, J7 DisplayPort with DP_PWR and its return exchanged. Right: J2, J4, J5 and J8
        let found = crate::testing::fingerprints(&super::Lib2, "lib-2_standard_pinouts");
        assert_eq!(
            found,
            [
                "LIB-2:part J1",
                "LIB-2:part J3",
                "LIB-2:part J6",
                "LIB-2:part J7",
            ],
            "{found:?}"
        );
    }
}

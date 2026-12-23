//! Strap pins of Ethernet PHYs: which pins the part database marks as straps, the level each is read at with the
//! resistors on this board, and the LEDs that load it. What `ETH-4`, `ETH-6` and `ETH-7` share.

use crate::Ctx;
use crate::mem::line_nets;
use crate::usb::connected;
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::interface::is_mdio;
use erc_analysis::pins::{Drive, named_pins};
use erc_analysis::pull::pulls;
use erc_model::part_data::{PartEntry, PinData, Strap, StrapLevel, StrapSets};
use erc_model::{NetId, PartId, PinId, Provenance};

/// A strap pin of a PHY
pub(super) struct StrapPin<'c> {
    pub pin: PinId,
    pub data: &'c PinData,
    pub strap: &'c Strap,
}

/// A fitted Ethernet PHY the part database knows
pub(super) struct Phy<'c> {
    pub part: PartId,
    pub entry: &'c PartEntry,
    /// The straps whose pin the symbol has
    pub straps: Vec<StrapPin<'c>>,
}

/// The one pin of `part` that `data` describes
pub(super) fn pin_of(cx: &Ctx, part: PartId, data: &PinData) -> Option<PinId> {
    match named_pins(cx.view(), part, &data.names)[..] {
        [pin] => Some(pin),
        _ => None,
    }
}

/// The fitted parts with an MDIO pin and an entry that describes strap pins
pub(super) fn phys<'c>(cx: &'c Ctx<'_>) -> Vec<Phy<'c>> {
    let b = cx.board();
    cx.part_data()
        .entries
        .iter()
        .filter(|(part, entry)| {
            cx.fitted(**part)
                && entry.data.pins.iter().any(|p| p.strap.is_some())
                && b.part(**part).pins.iter().any(|p| is_mdio(&b.pin(*p).name))
        })
        .map(|(part, entry)| Phy {
            part: *part,
            entry,
            straps: entry
                .data
                .pins
                .iter()
                .filter_map(|data| {
                    Some(StrapPin {
                        pin: pin_of(cx, *part, data)?,
                        data,
                        strap: data.strap.as_ref()?,
                    })
                })
                .collect(),
        })
        .collect()
}

/// What holds a strap pin at reset
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Held {
    /// These resistors, or a direct tie without any
    Outside(StrapLevel, Vec<PartId>),
    /// The PHY's internal pull alone
    Inside(StrapLevel),
    /// Nothing
    Open,
    /// Pulls both ways, a driver or an LED that works against the pull
    Unclear,
}

impl Held {
    pub fn level(&self) -> Option<StrapLevel> {
        match self {
            Held::Outside(level, _) | Held::Inside(level) => Some(*level),
            Held::Open | Held::Unclear => None,
        }
    }
}

/// What the resistors on the board do to a strap pin, LEDs left out of account. `Inside` and `Open` say that there
/// is none.
pub(super) fn pulled(cx: &Ctx, strap: &StrapPin) -> Held {
    let inside = match &strap.data.pull {
        Some(pull) => Held::Inside(pull.side.into()),
        None => Held::Open,
    };
    let Some(net) = connected(cx, strap.pin) else {
        return inside;
    };
    if cx.power().is_rail(net) {
        return Held::Outside(StrapLevel::High, Vec::new());
    }
    if cx.power().is_ground(net) {
        return Held::Outside(StrapLevel::Low, Vec::new());
    }
    let found = pulls(
        cx.view(),
        cx.classes(),
        cx.values(),
        cx.power(),
        cx.feeds(),
        net,
    );
    let parts = |pulls: &[erc_analysis::pull::Pull]| pulls.iter().map(|p| p.part).collect();
    match (&found.up[..], &found.down[..], &found.switched[..]) {
        ([], [], []) => inside,
        (up, [], []) => Held::Outside(StrapLevel::High, parts(up)),
        ([], down, []) => Held::Outside(StrapLevel::Low, parts(down)),
        _ => Held::Unclear,
    }
}

/// The level a strap pin is read at, and what holds it there
pub(super) fn held(cx: &Ctx, strap: &StrapPin) -> Held {
    let held = pulled(cx, strap);
    let Some(net) = connected(cx, strap.pin) else {
        return held;
    };
    let level = held.level();
    let against = leds(cx, net).iter().any(|led| Some(led.side) != level);
    if against || driven(cx, strap.pin, net) {
        Held::Unclear
    } else {
        held
    }
}

/// Whether another part's push-pull output is on the pin's line
pub(super) fn driven(cx: &Ctx, pin: PinId, net: NetId) -> bool {
    others(cx, pin, net).any(|p| cx.pins().drive(p) == Some(Drive::PushPull))
}

/// The pins of other fitted ICs on the pin's net or one series resistor away
pub(super) fn others<'c>(cx: &'c Ctx, pin: PinId, net: NetId) -> impl Iterator<Item = PinId> + 'c {
    let b = cx.board();
    let own = b.pin(pin).part;
    line_nets(cx, net)
        .into_iter()
        .flat_map(move |n| net_pins(b, n))
        .filter(move |p| {
            let part = b.pin(*p).part;
            part != own && cx.fitted(part) && cx.classes().get(part).is_ic()
        })
}

/// An LED on a net, with or without its resistor in between
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Led {
    /// The LED, or the connector with the LED in it
    pub part: PartId,
    /// The rail or ground the LED leads to
    pub to: NetId,
    /// The level it pulls the net to
    pub side: StrapLevel,
}

/// The LEDs between `net` and a rail or a ground, each forward biased from the rail or to the ground
pub(super) fn leds(cx: &Ctx, net: NetId) -> Vec<Led> {
    let graph = cx.conduction();
    let mut nodes = vec![net];
    nodes.extend(resistors(cx, net).filter(|n| !cx.power().is_power_net(*n)));
    let mut out: Vec<Led> = Vec::new();
    for node in nodes {
        for edge in graph.edges_at(node) {
            let class = cx.classes().get(edge.part);
            // A diode in a connector is a jack's LED
            if edge.element != Element::Diode || !(class.is_led() || class.is_connector()) {
                continue;
            }
            let (part, cathode, far) = (edge.part, node == edge.b, edge.far(node));
            let ends = |n: NetId| {
                if cathode {
                    cx.power().is_rail(n)
                } else {
                    cx.power().is_ground(n)
                }
            };
            let to = if cx.power().is_power_net(far) {
                Some(far).filter(|n| ends(*n))
            } else {
                resistors(cx, far).find(|n| ends(*n))
            };
            if let Some(to) = to {
                let side = if cathode {
                    StrapLevel::High
                } else {
                    StrapLevel::Low
                };
                out.push(Led { part, to, side });
            }
        }
    }
    out.sort_by_key(|led| (led.part, led.to));
    out.dedup();
    out
}

/// The nets one resistor or tie away from `net`
fn resistors<'c>(cx: &'c Ctx, net: NetId) -> impl Iterator<Item = NetId> + 'c {
    cx.conduction()
        .edges_at(net)
        .filter(|e| matches!(e.element, Element::Resistor(_) | Element::Short))
        .map(move |e| e.far(net))
}

/// How a PHY is strapped for a setting that one or more straps make together
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Setting {
    /// The PHY has no strap for it
    None,
    On,
    Off,
    Unclear,
}

/// Whether every strap that `level_of` gives a level for is read at that level
pub(super) fn setting(
    cx: &Ctx,
    phy: &Phy,
    level_of: impl Fn(StrapSets) -> Option<StrapLevel>,
) -> Setting {
    let wanted = |strap: &Strap| strap.sets.and_then(&level_of);
    let described = phy.entry.data.pins.iter();
    let count = described
        .filter(|p| p.strap.as_ref().and_then(wanted).is_some())
        .count();
    if count == 0 {
        return Setting::None;
    }
    let read: Vec<Option<bool>> = phy
        .straps
        .iter()
        .filter_map(|s| {
            let level = wanted(s.strap)?;
            Some(held(cx, s).level().map(|l| l == level))
        })
        .collect();
    if read.contains(&Some(false)) {
        Setting::Off
    } else if read.len() < count || read.contains(&None) {
        Setting::Unclear
    } else {
        Setting::On
    }
}

/// The source of a datasheet fact
pub(super) fn datasheet(doc: &str) -> Provenance {
    Provenance::Datasheet {
        doc: doc.to_owned(),
    }
}

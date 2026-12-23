//! `ETH-2` RGMII delay missing or doubled

use super::eth_14::{internal, supply};
use super::eth_straps::{StrapPin, datasheet, driven, leds, pin_of};
use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::project_file::rgmii::DelaySide;
use crate::text::and_list;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::interface::is_mdio;
use erc_analysis::pull::pulls;
use erc_model::part_data::{PartEntry, PullSide, RgmiiSkew};
use erc_model::{PartId, PinId, Provenance};

pub struct Eth2;

static META: CheckMeta = CheckMeta {
    id: "ETH-2",
    category: "ETH",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
        Need::Project("parts.rgmii_delay"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "min_delay",
            default: 1.0,
            unit: "ns",
            doc: "the least delay of the clock against the data at the receiver (TskewR of RGMII 2.0)",
            choices: &[],
        },
        Param {
            name: "max_delay",
            default: 2.6,
            unit: "ns",
            doc: "the largest delay of the clock against the data at the receiver (TskewR of RGMII 2.0)",
            choices: &[],
        },
        Param {
            name: "other_delay",
            default: 1.5,
            unit: "ns",
            doc: "the least delay that a MAC or a longer clock trace adds (RGMII 2.0, note 1 of table 2)",
            choices: &[],
        },
    ],
};

/// The share of its supply that the resistors and the internal pull put a strap pin at. `None` when an LED, another
/// part or a resistor of unknown value has a say in it.
fn share(cx: &Ctx, strap: &StrapPin) -> Option<f64> {
    let pull = strap.data.pull.as_ref()?;
    let alone = match pull.side {
        PullSide::Up => 1.0,
        PullSide::Down => 0.0,
    };
    let Some(net) = connected(cx, strap.pin) else {
        return Some(alone);
    };
    if cx.power().is_ground(net) {
        return Some(0.0);
    }
    if cx.power().is_rail(net) {
        return Some(1.0);
    }
    if !leds(cx, net).is_empty() || driven(cx, strap.pin, net) {
        return None;
    }
    let found = pulls(
        cx.view(),
        cx.classes(),
        cx.values(),
        cx.power(),
        cx.feeds(),
        net,
    );
    if !found.switched.is_empty() {
        return None;
    }
    if found.up.is_empty() && found.down.is_empty() {
        return Some(alone);
    }
    let rail = supply(cx, strap)?;
    if found.up.iter().any(|p| p.to != rail) {
        return None;
    }
    let siemens = |side: &[erc_analysis::pull::Pull]| {
        side.iter().try_fold(0.0, |sum, p| {
            let ohms = p
                .ohms(cx.classes(), cx.values())
                .filter(|ohms| *ohms > 0.0)?;
            Some(sum + 1.0 / ohms)
        })
    };
    let (mut up, mut down) = (siemens(&found.up)?, siemens(&found.down)?);
    let inside = 1.0 / internal(pull.ohms.as_ref()?)?.nominal;
    match pull.side {
        PullSide::Up => up += inside,
        PullSide::Down => down += inside,
    }
    Some(up / (up + down))
}

/// The delay the PHY adds in one direction, ns, with the strap pins that select it
fn added(cx: &Ctx, part: PartId, entry: &PartEntry, skew: &RgmiiSkew) -> Option<(f64, Vec<PinId>)> {
    let mut modes = Vec::with_capacity(skew.straps.len());
    let mut pins = Vec::with_capacity(skew.straps.len());
    for name in &skew.straps {
        let data = entry.data.pins.iter().find(|p| p.names.contains(name))?;
        let strap = StrapPin {
            pin: pin_of(cx, part, data)?,
            data,
            strap: data.strap.as_ref()?,
        };
        modes.push(skew.mode(share(cx, &strap)?)?);
        pins.push(strap.pin);
    }
    Some((skew.at(&modes)?, pins))
}

/// One direction of the link with a delay that does not fit what the project states
struct Fault<'c> {
    clock: &'static str,
    direction: &'static str,
    side: DelaySide,
    ns: f64,
    pins: Vec<PinId>,
    skew: &'c RgmiiSkew,
}

impl Fault<'_> {
    fn text(&self) -> String {
        let Fault { clock, ns, .. } = self;
        match self.side {
            DelaySide::Phy if *ns == 0.0 => {
                format!("the PHY is to delay {clock} and adds nothing, so that no side does")
            }
            DelaySide::Phy => format!("the PHY is to delay {clock} and adds {ns} ns"),
            DelaySide::Mac => {
                format!("the MAC delays {clock} and the PHY adds {ns} ns more")
            }
            DelaySide::Trace => {
                format!("the clock trace delays {clock} and the PHY adds {ns} ns more")
            }
        }
    }
}

fn judge(cx: &Ctx, part: PartId, entry: &PartEntry) -> Option<Finding> {
    let phy = entry.data.ethernet_phy.as_ref()?;
    let who = &cx.board().part(part).designator;
    let directions = [
        ("the transmit clock", "tx", phy.rgmii_tx_delay.as_ref()),
        ("the receive clock", "rx", phy.rgmii_rx_delay.as_ref()),
    ];
    if directions.iter().all(|(_, _, skew)| skew.is_none()) {
        return None;
    }
    let settings = cx.config().parts.get(who);
    let Some(stated) = settings.and_then(|p| p.rgmii_delay) else {
        cx.note(format!(
            "ETH-2: {who} is not judged: the project file does not set parts.{who}.rgmii_delay"
        ));
        return None;
    };
    let [min, max, other] =
        ["min_delay", "max_delay", "other_delay"].map(|name| cx.param(&META, name));
    let faults: Vec<Fault> = directions
        .into_iter()
        .zip([stated.tx, stated.rx])
        .filter_map(|((clock, direction, skew), side)| {
            let skew = skew?;
            let (ns, pins) = added(cx, part, entry, skew)?;
            let fits = match side {
                DelaySide::Phy => (min..=max).contains(&ns),
                DelaySide::Mac | DelaySide::Trace => ns + other <= max,
            };
            (!fits).then_some(Fault {
                clock,
                direction,
                side,
                ns,
                pins,
                skew,
            })
        })
        .collect();
    if faults.is_empty() {
        return None;
    }
    let texts: Vec<String> = faults.iter().map(Fault::text).collect();
    let mut f = cx
        .finding(&META)
        .part(part)
        .related_pins(faults.iter().flat_map(|f| f.pins.iter().copied()))
        .message(format!(
            "RGMII link of {who}: {}. The receiver wants its clock {min} to {max} ns after the data",
            and_list(&texts)
        ))
        .input("other_delay", other);
    for fault in &faults {
        f = f
            .fact(
                format!("delay of {}", fault.clock),
                fault.side.name(),
                Provenance::ProjectFile {
                    file: cx.config().file.clone().unwrap_or_default(),
                    key: format!("parts.{}.rgmii_delay", toml_key(who)),
                },
            )
            .fact(
                format!("{} delay of the PHY out of reset", fault.direction),
                format!("{} ns", fault.ns),
                datasheet(&fault.skew.doc),
            )
            .input(format!("{}.ns", fault.direction), fault.ns);
    }
    for name in ["min_delay", "max_delay"] {
        f = f.fact(
            name,
            format!("{} ns", cx.param(&META, name)),
            cx.param_source(&META, name),
        );
    }
    Some(
        f.fix("one side that delays each clock: change the PHY's straps, or the MAC's setting with the devicetree's phy-mode; if the firmware sets the PHY's delay registers, waive this")
            .build(),
    )
}

impl Check for Eth2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The fitted PHYs with a stated `rgmii_delay`: in each direction the delay that the straps select, against the
    /// side that is to add it
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        cx.part_data()
            .entries
            .iter()
            .filter(|(part, _)| {
                cx.fitted(**part) && b.part(**part).pins.iter().any(|p| is_mdio(&b.pin(*p).name))
            })
            .filter_map(|(part, entry)| judge(cx, *part, entry))
            .collect()
    }
}

inventory::submit!(Registered(&Eth2));

#[cfg(test)]
mod tests {
    #[test]
    fn delays_missing_and_doubled() {
        // U1: MAC and PHY both; U3: the PHY is to, and its straps select 0 ns. Right: U2, U4, U5. U6 states nothing,
        // U7 has an LED on a strap
        let found = crate::testing::fingerprints(&super::Eth2, "eth-2_rgmii_delay");
        assert_eq!(found, ["ETH-2:part U1", "ETH-2:part U3"], "{found:?}");
    }
}

//! `I2C-6` I2C over a coarse connector

use super::lines;
use crate::component;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::part_on_net;
use erc_analysis::i2c::{BusIdx, Node};
use erc_analysis::package::Package;
use erc_model::class::{ConnectorKind, TranslatorClass};
use erc_model::{PartClass, PartId, Provenance};
use std::collections::BTreeSet;

pub struct I2c6;

static META: CheckMeta = CheckMeta {
    id: "I2C-6",
    category: "I2C",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses],
    overlaps: &[],
    params: &[Param {
        name: "max_fine_pitch",
        default: 0.8,
        unit: "mm",
        doc: "largest contact pitch of a connector taken as a short board-to-board or flex link",
        choices: &[],
    }],
};

impl Check for I2c6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Fitted connectors with both lines of a bus on them that are for a cable by their kind, or whose footprint
    /// name gives a pitch over `max_fine_pitch`. A bus behind a buffer or isolator is left out, and so is a
    /// connector whose kind and footprint do not tell.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let i2c = cx.i2c();
        let mut out = Vec::new();
        for segment in &i2c.direct_segments {
            if buffered(cx, segment) {
                continue;
            }
            for bus in segment.iter().map(|i| &i2c.buses[*i]) {
                for node in &bus.nodes {
                    let Node::Connector(connector) = *node else {
                        continue;
                    };
                    if !lines(bus).iter().all(|n| part_on_net(b, connector, *n)) {
                        continue;
                    }
                    let Some(coarse) = coarse(cx, connector) else {
                        continue;
                    };
                    let designator = &b.part(connector).designator;
                    let mut f = cx
                        .finding(&META)
                        .nets(lines(bus))
                        .part(connector)
                        .message(format!(
                            "I2C bus {} leaves the board through {designator}, {}: no termination, a 400 pF budget and no recovery from a glitch on the cable",
                            bus.name, coarse.what
                        ))
                        .fact(
                            format!("{designator} {}", coarse.from),
                            &coarse.value,
                            coarse.source,
                        );
                    if coarse.by_pitch {
                        f = f.fact(
                            "max_fine_pitch",
                            format!("{} mm", cx.param(&META, "max_fine_pitch")),
                            cx.param_source(&META, "max_fine_pitch"),
                        );
                    }
                    out.push(
                        f.fix("keep I2C on the board; over a cable a bus buffer (PCA9511, P82B96 class) or another interface: CAN, RS-485, UART")
                            .build(),
                    );
                }
            }
        }
        out
    }
}

/// Why a connector is taken as coarse
struct Coarse {
    /// `a USB-A connector`, `a 2.54 mm pitch connector`
    what: String,
    /// What says so: `kind` or `footprint`
    from: &'static str,
    value: String,
    source: Provenance,
    by_pitch: bool,
}

/// Whether a connector is for a cable or of a coarse pitch; `None` when it is not, or nothing tells. HDMI carries I2C
/// by its standard (DDC).
fn coarse(cx: &Ctx, part: PartId) -> Option<Coarse> {
    let class = cx.classes().fact(part);
    let PartClass::Connector { kind } = class.value else {
        return None;
    };
    match kind {
        Some(
            ConnectorKind::TerminalBlock
            | ConnectorKind::Rj45
            | ConnectorKind::UsbA
            | ConnectorKind::UsbB
            | ConnectorKind::UsbMicro
            | ConnectorKind::UsbC,
        ) => {
            let kind = class.value.describe();
            Some(Coarse {
                what: format!("a connector for a cable ({kind})"),
                from: "kind",
                value: kind,
                source: class.source.clone(),
                by_pitch: false,
            })
        }
        Some(ConnectorKind::Header) | None => {
            let package = Package::of(cx.board(), part)?;
            let pitch = pitch_mm(&package)?;
            (pitch > cx.param(&META, "max_fine_pitch")).then(|| Coarse {
                what: format!("a {pitch} mm pitch connector"),
                from: "footprint",
                source: component::field(cx, part, "Footprint").map_or_else(
                    || Provenance::Derived {
                        rule: "the board file's footprint".to_owned(),
                    },
                    |f| f.source,
                ),
                value: package.name,
                by_pitch: true,
            })
        }
        Some(_) => None,
    }
}

/// The contact pitch a footprint name gives (`JST_SH_SM04B-SRSS-TB_1x04-1MP_P1.00mm_Horizontal`); `None` without one,
/// and for an FFC or FPC connector, which is a short flex link at any pitch
fn pitch_mm(package: &Package) -> Option<f64> {
    let flex = [&package.library, &package.name].iter().any(|n| {
        let n = n.to_uppercase();
        n.contains("FPC") || n.contains("FFC")
    });
    if flex {
        return None;
    }
    package
        .name
        .split('_')
        .find_map(|t| t.strip_prefix('P')?.strip_suffix("mm")?.parse().ok())
}

/// Whether a bus buffer or an isolator stands between the segment and the rest of the bus: one is on it and the
/// controller is not. A pass-FET translator does not count, it joins both sides' capacitance.
fn buffered(cx: &Ctx, segment: &BTreeSet<BusIdx>) -> bool {
    let mut buffer = false;
    for node in segment.iter().flat_map(|i| &cx.i2c().buses[*i].nodes) {
        let (Node::Device(part) | Node::Translator { part, .. }) = *node else {
            continue;
        };
        match cx.classes().get(part) {
            PartClass::Isolator => buffer = true,
            PartClass::Translator { class } => {
                buffer |= class != Some(TranslatorClass::PassFet);
            }
            c if c.is_programmable() => return false,
            _ => {}
        }
    }
    buffer
}

inventory::submit!(Registered(&I2c6));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::fingerprints;

    #[test]
    fn coarse_connectors() {
        // J1 2.54 mm header and J5 screw terminal; J2 an FPC connector, J3 a 0.4 mm board-to-board one, J4 without a
        // footprint
        assert_eq!(
            fingerprints(&I2c6, "i2c-6_coarse_connectors"),
            [
                "I2C-6:net /SCL1|net /SDA1|part J1",
                "I2C-6:net /SCL5|net /SDA5|part J5"
            ]
        );
    }

    #[test]
    fn pitches() {
        let pitch = |f: &str| pitch_mm(&Package::from_footprint(f).unwrap());
        assert_eq!(
            pitch("Connector_PinHeader_2.54mm:PinHeader_1x04_P2.54mm_Vertical"),
            Some(2.54)
        );
        assert_eq!(
            pitch("Connector_JST:JST_SH_SM04B-SRSS-TB_1x04-1MP_P1.00mm_Horizontal"),
            Some(1.0)
        );
        assert_eq!(
            pitch("Connector_FFC-FPC:TE_1-1734839-0_1x10-1MP_P0.5mm_Horizontal"),
            None
        );
        assert_eq!(pitch("Fixture:Plug"), None);
    }
}

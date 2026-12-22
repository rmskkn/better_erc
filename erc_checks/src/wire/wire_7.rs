//! `WIRE-7` No-connect flag on a pin that also has a wire

use super::pin_point::pins_at;
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding, Location};
use erc_analysis::graph::net_pins;
use erc_analysis::scene::Scene;
use erc_model::geometry::DrawnWire;
use erc_model::{Board, NetId, NetKind, PinId, Pt, SheetId};
use std::collections::BTreeSet;

pub struct Wire7;

/// Up to this many other pins are named in the message, more are counted
const NAMED_MAX: usize = 4;

static META: CheckMeta = CheckMeta {
    id: "WIRE-7",
    category: "WIRE",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Drawing, Need::Geometry],
    overlaps: &[],
    params: &[],
};

/// The pins a no-connect flag speaks for
struct Flagged {
    pins: Vec<PinId>,
    /// The flag sits on the pins' own connection point, not on the far end of their wire
    direct: bool,
}

fn ends_at(w: &DrawnWire, p: Pt) -> bool {
    !w.segment().is_empty() && (w.a == p || w.b == p)
}

/// The pins under the flag at `at`, or those at the first pin of the wire it ends; `None` for a flag on no pin
fn flagged(b: &Board, scene: &Scene, sheet: SheetId, at: Pt) -> Option<Flagged> {
    let pins = pins_at(b, scene, sheet, at);
    if !pins.is_empty() {
        return Some(Flagged { pins, direct: true });
    }
    let g = scene.geometry;
    let tie = scene
        .ties
        .iter()
        .find(|t| t.wires.iter().any(|w| ends_at(&g.wires[*w], at)))?;
    let points: BTreeSet<Pt> = tie
        .pins
        .iter()
        .map(|p| g.symbols[p.symbol].pins[p.pin].at)
        .filter(|p| tie.wires.iter().any(|w| ends_at(&g.wires[*w], *p)))
        .collect();
    let pins = points
        .into_iter()
        .map(|p| pins_at(b, scene, sheet, p))
        .filter(|pins| pins.iter().any(|p| b.pin(*p).no_connect))
        .min()?;
    Some(Flagged {
        pins,
        direct: false,
    })
}

/// What flagged pins connect to
#[derive(Default)]
struct Connection {
    /// As the message says it
    text: String,
    /// The net the text names
    net: Option<NetId>,
    /// The pins the text names
    pins: Vec<PinId>,
}

/// What the flagged pins connect to; `None` when the flag is right
fn connected_to(cx: &Ctx, scene: &Scene, flagged: &Flagged, at: Pt) -> Option<Connection> {
    let b = cx.board();
    if let Some(id) = flagged.pins.first().and_then(|p| b.pin(*p).net) {
        let net = b.net(id);
        let symbol = net.labels.iter().any(|l| b.label(*l).kind.is_power());
        if net.kind == NetKind::Power && symbol {
            return Some(Connection {
                text: format!("the power net {}", net.name),
                net: Some(id),
                ..Connection::default()
            });
        }
        let others: Vec<PinId> = net_pins(b, id)
            .filter(|p| !flagged.pins.contains(p))
            .collect();
        if others.len() > NAMED_MAX {
            return Some(Connection {
                text: format!("{} other pins on {}", others.len(), net.name),
                net: Some(id),
                ..Connection::default()
            });
        }
        if !others.is_empty() {
            return Some(Connection {
                text: pin_list(cx, &others),
                pins: others,
                ..Connection::default()
            });
        }
    }
    if !flagged.direct {
        return None;
    }
    let g = scene.geometry;
    let text = if let Some(l) = g.labels.iter().find(|l| l.at == at) {
        format!("the label `{}`", l.text.text)
    } else if g.wires.iter().any(|w| ends_at(w, at)) {
        "a wire".to_owned()
    } else {
        return None;
    };
    Some(Connection {
        text,
        ..Connection::default()
    })
}

impl Check for Wire7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per flag, the pins it sits on or whose wire it ends. Another pin (not one stacked at the same point) or a
    /// power symbol on their net contradicts it wherever the flag is; a wire or label at the pin does when the flag
    /// is on the pin itself. A flag on the far end of a stub that reaches nothing marks the stub as open and is fine.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut seen: BTreeSet<Vec<PinId>> = BTreeSet::new();
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let Some(sheet) = scene.sheet else { continue };
            for at in &scene.geometry.no_connects {
                let Some(flagged) = flagged(b, scene, sheet, *at) else {
                    continue;
                };
                let Some(other) = connected_to(cx, scene, &flagged, *at) else {
                    continue;
                };
                if !seen.insert(flagged.pins.clone()) {
                    continue;
                }
                let verbs = if flagged.pins.len() == 1 {
                    ("has", "connects")
                } else {
                    ("have", "connect")
                };
                out.push(
                    cx.finding(&META)
                        .message(format!(
                            "{} {} a no-connect flag and also {} to {}",
                            pin_list(cx, &flagged.pins),
                            verbs.0,
                            verbs.1,
                            other.text
                        ))
                        .pins(flagged.pins)
                        .nets(other.net)
                        .related_pins(other.pins)
                        .location(Location {
                            file: scene.geometry.file.clone(),
                            what: "no-connect flag".to_owned(),
                            line: None,
                            at: Some((at.x as f64 / 1e6, at.y as f64 / 1e6)),
                            related: None,
                        })
                        .fix("delete the flag or the connection, whichever is stale")
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Wire7));

#[cfg(test)]
mod tests {
    #[test]
    fn flags_on_wired_pins() {
        // Quiet: the flag alone on J1.2, on the ends of J2.1's bare and R4.1's labelled stubs, and on U1's stacked
        // ground pins
        assert_eq!(
            crate::testing::fingerprints(&super::Wire7, "wire-7_flag_on_wired_pin"),
            [
                "WIRE-7:net GND|pin R5.2",
                "WIRE-7:pin J1.1",
                "WIRE-7:pin J2.2",
                "WIRE-7:pin R2.1",
                "WIRE-7:pin U1.3",
            ]
        );
    }
}

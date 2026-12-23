//! `CONN-20` Exposed metal of a button, an encoder or a potentiometer with no path for a discharge

use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::power::GroundKind;
use erc_model::{NetId, PartId, PinId, PinInst};
use std::collections::BTreeSet;

pub struct Conn20;

static META: CheckMeta = CheckMeta {
    id: "CONN-20",
    category: "CONN",
    severity: Severity::Warning,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// Controls by the words of their symbol, beside the parts classed as switches
const CONTROLS: &[&str] = &["encoder", "potentiometer", "joystick"];

impl Check for Conn20 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Fitted switches, encoders, potentiometers and joysticks with pins for their frame that are unconnected or on a
    /// net with no way to a ground, a supply or another part that could be the chassis. Connectors are `CONN-16`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        cx.view()
            .fitted_components()
            .filter(|part| is_control(cx, *part))
            .filter_map(|part| {
                let frame: Vec<PinId> = b
                    .part(part)
                    .pins
                    .iter()
                    .copied()
                    .filter(|p| is_frame_pin(b.pin(*p)))
                    .collect();
                let nets: BTreeSet<NetId> = frame.iter().filter_map(|p| b.pin(*p).net).collect();
                // One grounded pin grounds the whole frame
                if frame.is_empty() || nets.iter().any(|net| has_path(cx, *net)) {
                    return None;
                }
                let name = &b.part(part).designator;
                Some(
                    cx.finding(&META)
                        .part(part)
                        .pins(frame.iter().copied())
                        .message(format!(
                            "{name}: the frame at {} has no path to ground: where a user can touch it, a discharge jumps to the contacts or the nearest trace",
                            pin_list(cx, &frame)
                        ))
                        .fix("tie the frame to the ground or the chassis, close to the part")
                        .candidate()
                        .build(),
                )
            })
            .collect()
    }
}

/// A part that a user works by hand: a switch, or one that its symbol names so. A digital potentiometer or an encoder
/// IC is none.
fn is_control(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let class = cx.classes().get(part);
    if class.is_switch() {
        return true;
    }
    if class.is_ic() || class.is_connector() {
        return false;
    }
    let p = b.part(part);
    let symbol = p.symbol.map(|s| &b.symbols[s.index()]);
    [
        p.lib_id.as_str(),
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str()),
    ]
    .iter()
    .any(|text| {
        let text = text.to_lowercase();
        CONTROLS.iter().any(|word| text.contains(word))
    })
}

/// A pin of the frame, the shield or a mounting tab, by its name or its number. `S1` is an encoder's button.
fn is_frame_pin(pin: &PinInst) -> bool {
    let is = |text: &str| {
        let text = text.to_uppercase().replace(['_', ' ', '-'], "");
        matches!(
            text.trim_end_matches(|c: char| c.is_ascii_digit()),
            "SHIELD"
                | "SHELL"
                | "SH"
                | "MP"
                | "MH"
                | "MOUNTPIN"
                | "MOUNTINGPIN"
                | "MOUNT"
                | "MOUNTING"
                | "CASE"
                | "FRAME"
                | "EH"
        )
    };
    is(&pin.name) || is(&pin.number)
}

/// Whether a frame's net leads to a ground or a supply through passive parts, or to a part that may be the chassis:
/// a mounting hole, a connector, a clip
fn has_path(cx: &Ctx, frame: NetId) -> bool {
    let b = cx.board();
    let mut seen = BTreeSet::from([frame]);
    let mut open = vec![frame];
    while let Some(net) = open.pop() {
        // The name of a net makes it a chassis (`FRAME`, `SHIELD`): that alone is no path
        let chassis = cx
            .power()
            .grounds
            .get(&net)
            .is_some_and(|g| g.kind == GroundKind::Chassis);
        if cx.power().is_power_net(net) && !chassis {
            return true;
        }
        let mut passed = BTreeSet::new();
        for edge in cx.conduction().edges_at(net) {
            let passes = matches!(
                edge.element,
                Element::Resistor(_)
                    | Element::Capacitor(_)
                    | Element::Inductor
                    | Element::Ferrite
                    | Element::Short
                    | Element::Fuse
                    | Element::Diode
                    | Element::Zener
                    | Element::Clamp
            );
            if passes {
                passed.insert(edge.part);
                let far = edge.far(net);
                if seen.insert(far) {
                    open.push(far);
                }
            }
        }
        let elsewhere = net_pins(b, net).any(|pin| {
            let part = b.pin(pin).part;
            cx.fitted(part)
                && !passed.contains(&part)
                && !(is_control(cx, part) && is_frame_pin(b.pin(pin)))
        });
        if elsewhere {
            return true;
        }
    }
    false
}

inventory::submit!(Registered(&Conn20));

#[cfg(test)]
mod tests {
    #[test]
    fn floating_frames() {
        // SW1 leaves its frame open, SW3 both tabs of an encoder, RV2 joins its tabs to each other only, on a net
        // that its name makes a chassis. Right or not
        // judged: SW2 on ground, RV1 on ground through 1 MΩ and 1 nF, SW4 on a mounting hole, U1, a digital
        // potentiometer with a pin SH
        let found = crate::testing::fingerprints(&super::Conn20, "conn-20_floating_frames");
        assert_eq!(
            found,
            [
                "CONN-20:part RV2|pin RV2.MP1|pin RV2.MP2",
                "CONN-20:part SW1|pin SW1.SH",
                "CONN-20:part SW3|pin SW3.MP1|pin SW3.MP2",
            ],
            "{found:?}"
        );
    }
}

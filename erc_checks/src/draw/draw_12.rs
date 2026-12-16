//! `DRAW-12` Symbol placed so its inputs face right and its outputs left, against the sheet's left-to-right flow

use super::{at, body_of, one};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::EcadPinType as T;
use erc_model::geometry::{Dir, DrawnPin, DrawnSymbol};

pub struct Draw12;

static META: CheckMeta = CheckMeta {
    id: "DRAW-12",
    category: "DRAW",
    severity: Severity::Info,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[],
};

/// Which way a pin carries the signal: into the part or out of it
#[derive(Clone, Copy, PartialEq, Eq)]
enum Flow {
    In,
    Out,
}

/// The flow of a signal pin by its type
fn signal(p: &DrawnPin) -> Option<Flow> {
    match p.etype {
        T::Input => Some(Flow::In),
        T::Output | T::TriState | T::OpenCollector | T::OpenEmitter => Some(Flow::Out),
        _ => None,
    }
}

/// The flow of a power pin: supply in, supply out
fn power(p: &DrawnPin) -> Option<Flow> {
    match p.etype {
        T::PowerIn => Some(Flow::In),
        T::PowerOut => Some(Flow::Out),
        _ => None,
    }
}

/// The names of the shown pins of this flow that leave the body on this side
fn names(pins: &[(&DrawnPin, Flow)], f: Flow, side: Dir) -> Vec<String> {
    let on = pins.iter().filter(|(p, g)| *g == f && p.outward == side);
    let mut out: Vec<String> = Vec::new();
    for (p, _) in on {
        let name = pin_name(p);
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// `IN+`, or `pin 1` when the pin has no name
fn pin_name(p: &DrawnPin) -> String {
    let unnamed = p.name.is_empty() || p.name == "~";
    if unnamed {
        format!("pin {}", p.number)
    } else {
        p.name.clone()
    }
}

/// The input names on the right and the output names on the left, when the symbol's main path reads right to left.
/// The main path is the power path (supply in to supply out) when a shown supply output leaves the body to a side, as
/// on a regulator or load switch, whose control inputs may sit on either side; otherwise the signal pins. A symbol in
/// its library orientation is the library's choice and is left alone.
fn backwards(s: &DrawnSymbol) -> Option<(Vec<String>, Vec<String>)> {
    if s.mirror.is_none() && s.rotation.rem_euclid(360) == 0 {
        return None;
    }
    let shown: Vec<&DrawnPin> = s.pins.iter().filter(|p| !p.hidden).collect();
    let sideways = |p: &&&DrawnPin| matches!(p.outward, Dir::Left | Dir::Right);
    let supplies = shown
        .iter()
        .filter(sideways)
        .any(|p| p.etype == T::PowerOut);
    let flow = if supplies { power } else { signal };
    let pins: Vec<(&DrawnPin, Flow)> = shown.iter().filter_map(|p| Some((*p, flow(p)?))).collect();
    let count = |f: Flow, side: Dir| {
        pins.iter()
            .filter(|(p, g)| *g == f && p.outward == side)
            .count()
    };
    let wrong = count(Flow::In, Dir::Right) > count(Flow::In, Dir::Left)
        && count(Flow::Out, Dir::Left) > count(Flow::Out, Dir::Right);
    wrong.then(|| {
        (
            names(&pins, Flow::In, Dir::Right),
            names(&pins, Flow::Out, Dir::Left),
        )
    })
}

impl Check for Draw12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each mirrored or turned symbol's shown signal pins by their side after rotation and mirror: more inputs leave
    /// the body to the right than to the left, and more outputs to the left than to the right.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for scene in cx.scenes() {
            for (i, s) in scene.geometry.symbols.iter().enumerate() {
                if s.power {
                    continue;
                }
                let Some(((ins, outs), item)) = backwards(s).zip(body_of(scene, i)) else {
                    continue;
                };
                let placed = match (s.mirror, s.rotation.rem_euclid(360)) {
                    (Some(m), 0) => format!("mirrored ({m})"),
                    (Some(m), r) => format!("mirrored ({m}), turned {r}°"),
                    (None, r) => format!("turned {r}°"),
                };
                out.push(
                    one(cx, &META, scene, item, s.at)
                        .message(format!(
                            "{} reads right to left: inputs {} on its right, outputs {} on its left ({placed})",
                            at(cx, item, s.at),
                            ins.join(", "),
                            outs.join(", ")
                        ))
                        .fix("mirror or turn it back so inputs face left and outputs right; keep it only where the sheet reads better this way")
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw12));

#[cfg(test)]
mod tests {
    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw12, "draw-12_right_to_left"),
            [
                "DRAW-12:item U2 body|sheet /",
                "DRAW-12:item U3 body|sheet /"
            ]
        );
    }
}

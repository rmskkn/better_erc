//! `DRAW-53` Sheet whose parts are joined by labels more than by wires

use super::links::{Link, placed};
use super::sheet_subject;
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Draw53;

const SHARE_MAX: Param = Param {
    name: "share_max",
    default: 0.4,
    unit: "",
    doc: "largest share of a sheet's joined pins that may reach their net by a label rather than a wire",
    choices: &[],
};

const PINS_MIN: Param = Param {
    name: "pins_min",
    default: 20.0,
    unit: "",
    doc: "fewest joined pins a sheet needs before its share is judged",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-53",
    category: "DRAW",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry, Need::PartClasses],
    overlaps: &[],
    params: &[SHARE_MAX, PINS_MIN],
};

impl Check for Draw53 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet, the pins of its parts that reach another part by wire against those that reach their net only
    /// through a local or global label. Connectors and test points, pins on power symbols or hierarchical labels
    /// alone, and open pins count neither way.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let share_max = cx.param(&META, SHARE_MAX.name);
        let pins_min = cx.param(&META, PINS_MIN.name) as usize;
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let parts = placed(cx, scene);
            let links = parts
                .iter()
                .filter(|p| !p.expected)
                .flat_map(|p| &p.pins)
                .map(|(_, l)| *l);
            let (mut wired, mut labelled) = (0usize, 0usize);
            for l in links {
                match l {
                    Link::Wired => wired += 1,
                    Link::Labelled => labelled += 1,
                    Link::Interface | Link::Power | Link::Open => {}
                }
            }
            let joined = wired + labelled;
            if joined < pins_min.max(1) {
                continue;
            }
            let share = labelled as f64 / joined as f64;
            if share <= share_max {
                continue;
            }
            let sheet = sheet_subject(cx, scene);
            let percent = (share * 100.0).round();
            out.push(
                cx.finding(&META)
                    .subject(sheet)
                    .message(format!(
                        "{labelled} of {joined} joined pins ({percent}%) reach their net by a label, not a wire: \
                         more than {}%",
                        (share_max * 100.0).round()
                    ))
                    .fix("wire the parts of each function to each other; keep labels for links between sections and sheets")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Draw53));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with};

    #[test]
    fn label_share() {
        assert_eq!(
            fingerprints(&super::Draw53, "draw-53_label_share"),
            ["DRAW-53:sheet /"]
        );
    }

    #[test]
    fn wired_sheet_is_quiet() {
        // Two of five joined pins by label: under the default share, over a lower one
        let opts = |share: f64| {
            let mut o = crate::RunOptions::default();
            o.config.set("DRAW-53.pins_min", 1.0).unwrap();
            o.config.set("DRAW-53.share_max", share).unwrap();
            o
        };
        let sheet = "draw-54_scattered_parts";
        assert!(fingerprints_with(&super::Draw53, sheet, &opts(0.4)).is_empty());
        assert_eq!(
            fingerprints_with(&super::Draw53, sheet, &opts(0.3)),
            ["DRAW-53:sheet /"]
        );
    }

    #[test]
    fn small_sheet_is_not_judged() {
        assert!(fingerprints(&super::Draw53, "draw-54_scattered_parts").is_empty());
    }
}

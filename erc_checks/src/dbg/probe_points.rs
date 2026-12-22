//! Where a probe or an analyser goes on a line, for `DBG-14`, `DBG-18` and `TEST-5`: a test point or a connector on
//! the net or one series part away. A connector counts by the rule of `berc probe-access`
//! ([`erc_analysis::access::out_of_reach`]): not one that is shielded or fine pitch by nature (USB, HDMI, RJ45, card
//! socket, FPC, coax), and any other only with a wide enough pad pitch.

use crate::Ctx;
use crate::component;
use crate::finding::FindingBuilder;
use crate::meta::{CheckMeta, Param};
use crate::text::and_list;
use erc_analysis::access::{
    CONNECTOR_PITCH_MM_MIN, OutOfReach, out_of_reach, part_pitch_mm, reach,
};
use erc_model::{NetId, PartId, Provenance, natural_cmp};
use std::collections::BTreeMap;

/// The narrowest connector pitch that counts as access
pub(crate) const MIN_CONNECTOR_PITCH: Param = Param {
    name: "min_connector_pitch",
    default: CONNECTOR_PITCH_MM_MIN,
    unit: "mm",
    doc: "the narrowest pad pitch of a connector that a probe or a soldered wire still goes to",
    choices: &[],
};

/// The connectors on a line that no probe goes to, and why
pub(crate) type PassedOver = BTreeMap<PartId, OutOfReach>;

/// Whether a probe reaches `net`; the connectors on it that do not count are added to `passed_over`. `meta` declares
/// [`MIN_CONNECTOR_PITCH`].
pub(crate) fn probed(cx: &Ctx, meta: &CheckMeta, net: NetId, passed_over: &mut PassedOver) -> bool {
    let b = cx.board();
    let pitch_mm_min = cx.param(meta, MIN_CONNECTOR_PITCH.name);
    let mut found = false;
    for r in reach(cx.view(), cx.classes(), cx.power(), net) {
        let part = b.pin(r.pin).part;
        match out_of_reach(cx.classes().get(part), part_pitch_mm(b, part), pitch_mm_min) {
            Some(why) => {
                passed_over.insert(part, why);
            }
            None => found = true,
        }
    }
    found
}

/// `; no probe goes to J2 (FPC connector) and J3 (0.5 mm pitch)`: the end of a message about missing access; empty when
/// no connector was passed over
pub(crate) fn note(cx: &Ctx, passed_over: &PassedOver) -> String {
    if passed_over.is_empty() {
        return String::new();
    }
    let mut names: Vec<String> = passed_over
        .iter()
        .map(|(part, why)| {
            let what = match why {
                OutOfReach::Kind(_) => cx.classes().get(*part).describe(),
                OutOfReach::Pitch(pitch_mm) => format!("{pitch_mm} mm pitch"),
            };
            format!("{} ({what})", cx.board().part(*part).designator)
        })
        .collect();
    names.sort_by(|a, b| natural_cmp(a, b));
    format!("; no probe goes to {}", and_list(&names))
}

/// Adds the connectors that were passed over to a finding: as related parts, with what rules each out
pub(crate) fn with_passed_over<'c, 'a>(
    cx: &Ctx,
    meta: &CheckMeta,
    f: FindingBuilder<'c, 'a>,
    passed_over: &PassedOver,
) -> FindingBuilder<'c, 'a> {
    let mut f = f.related_parts(passed_over.keys().copied());
    for (part, why) in passed_over {
        let designator = &cx.board().part(*part).designator;
        f = match why {
            OutOfReach::Kind(_) => {
                let class = cx.classes().fact(*part);
                f.fact(
                    format!("{designator} kind"),
                    class.value.describe(),
                    class.source.clone(),
                )
            }
            OutOfReach::Pitch(pitch_mm) => f.fact(
                format!("{designator} pitch"),
                format!("{pitch_mm} mm"),
                footprint_source(cx, *part),
            ),
        };
    }
    if passed_over
        .values()
        .any(|why| matches!(why, OutOfReach::Pitch(_)))
    {
        f = f.fact(
            MIN_CONNECTOR_PITCH.name,
            format!("{} mm", cx.param(meta, MIN_CONNECTOR_PITCH.name)),
            cx.param_source(meta, MIN_CONNECTOR_PITCH.name),
        );
    }
    f
}

/// What a pad pitch was read from: the footprint on the board, else the Footprint field
fn footprint_source(cx: &Ctx, part: PartId) -> Provenance {
    let placed = cx
        .board()
        .layout
        .as_ref()
        .is_some_and(|l| l.footprints.iter().any(|f| f.part == Some(part)));
    let field = component::field(cx, part, "Footprint").filter(|_| !placed);
    field.map_or_else(
        || Provenance::Derived {
            rule: "the board file's footprint".to_owned(),
        },
        |f| f.source,
    )
}

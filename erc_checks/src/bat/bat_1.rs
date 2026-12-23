//! `BAT-1` Rechargeable lithium cell without protection (overvoltage, undervoltage, overcurrent), on the pack or the
//! board

use super::lithium::{Pack, Protection, packs};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};

pub struct Bat1;

/// The setting that says whether the packs of the design protect themselves
pub(super) const PACK: &str = "pack";
/// The setting that bounds the resistor in front of a protector
pub(super) const PROTECTOR_FEED: &str = "protector_feed";

pub(super) static META: CheckMeta = CheckMeta {
    id: "BAT-1",
    category: "BAT",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: PACK,
            default: 0.0,
            unit: "",
            doc: "protected: the cells or packs have a protection circuit of their own; bare: they have none; unstated: a cell on the board counts as bare, a pack on a connector is only noted",
            choices: &["unstated", "protected", "bare"],
        },
        Param {
            name: PROTECTOR_FEED,
            default: 10e3,
            unit: "ohm",
            doc: "the largest resistor between a cell and the supply or sense pin of its protector",
            choices: &[],
        },
    ],
};

impl Check for Bat1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The lithium cells of the board and the packs on its chargers with no protector and no statement that they
    /// have their own; a pack nothing is said of is a note
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for pack in packs(cx) {
            match pack.protection(cx) {
                Protection::Present => {}
                Protection::Missing => out.push(finding(cx, &pack)),
                Protection::Unstated => cx.note(format!(
                    "BAT-1: nothing says whether the battery on {} has a protection circuit: set `pack` under `[checks.\"BAT-1\"]` in the project file",
                    designators(cx, pack.parts())
                )),
            }
        }
        out
    }
}

fn finding(cx: &Ctx, pack: &Pack) -> Finding {
    let names = designators(cx, pack.parts());
    let mut f = cx
        .finding(&META)
        .parts(pack.parts())
        .related_parts(pack.charger);
    let what = match (pack.cells.as_slice(), pack.charger) {
        ([], Some(charger)) => format!(
            "the battery on {names}, charged by {}, has",
            designators(cx, [charger])
        ),
        ([cell], _) => format!(
            "{names} ({}) is a rechargeable lithium cell with",
            cell.kind
        ),
        _ => format!("{names} are rechargeable lithium cells with"),
    };
    for cell in &pack.cells {
        let name = &cx.board().part(cell.part).designator;
        f = f
            .fact(format!("{name} type"), &cell.kind, cell.source.clone())
            .input(format!("{name}.type"), &cell.kind);
    }
    let setting = cx.choice(&META, PACK);
    f.fact("pack", setting, cx.param_source(&META, PACK))
        .input("pack", setting)
        .message(format!(
            "{what} no protection circuit: nothing stops an overcharge, a deep discharge or a short circuit"
        ))
        .fix("a protector IC with its two FETs at the cell, or a protected pack, stated with `pack = \"protected\"` under `[checks.\"BAT-1\"]` in the project file")
        .build()
}

inventory::submit!(Registered(&Bat1));

#[cfg(test)]
mod tests {
    use super::Bat1;
    use crate::RunOptions;
    use crate::testing::{fingerprints, fingerprints_with, report_with};

    const SCHEMATIC: &str = "bat-1_bare_cells";

    fn with_pack(word: &str) -> RunOptions {
        let mut opts = RunOptions::default();
        opts.config.set_text("BAT-1.pack", word).unwrap();
        opts
    }

    #[test]
    fn bare_cells() {
        // BT1 on a charger, BT2 and BT3 in series, BT8 (non-protected), BT10 (an LDO with thermal protection is no
        // protector), BT11 (without PCM). Right: BT4 (a protector behind 330 Ω), BT5 (its text says it is
        // protected), BT6 (a primary cell), BT7 and BT9 (no type stated), J2 (a pack nothing is said of)
        let found = fingerprints(&Bat1, SCHEMATIC);
        assert_eq!(
            found,
            [
                "BAT-1:part BT1",
                "BAT-1:part BT10",
                "BAT-1:part BT11",
                "BAT-1:part BT2|part BT3",
                "BAT-1:part BT8",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_pack_on_a_connector_is_noted() {
        let report = report_with(&Bat1, SCHEMATIC, &RunOptions::default());
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.message.contains("battery on J2")),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn the_project_states_the_packs() {
        let bare = fingerprints_with(&Bat1, SCHEMATIC, &with_pack("bare"));
        assert_eq!(
            bare,
            [
                "BAT-1:part BT1",
                "BAT-1:part BT10",
                "BAT-1:part BT11",
                "BAT-1:part BT2|part BT3",
                "BAT-1:part BT8",
                "BAT-1:part J2",
            ],
            "{bare:?}"
        );
        let protected = fingerprints_with(&Bat1, SCHEMATIC, &with_pack("protected"));
        assert!(protected.is_empty(), "{protected:?}");
    }
}

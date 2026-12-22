//! `DRAW-20` Sheets of one project with different revisions in their title blocks

use super::sheet_frame::{Variables, most_common, odd_one, sheet_list};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::Scene;
use erc_model::Provenance;

pub struct Draw20;

static META: CheckMeta = CheckMeta {
    id: "DRAW-20",
    category: "DRAW",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[],
};

/// A revision without its spelling: `Rev B`, `rev. b` and `B` are one
fn plain(rev: &str) -> String {
    let r = rev.trim().to_lowercase();
    let short = r
        .strip_prefix("revision")
        .or_else(|| r.strip_prefix("rev"))
        .unwrap_or(&r)
        .trim_start_matches(['.', ' ', ':']);
    if short.is_empty() {
        r
    } else {
        short.to_owned()
    }
}

impl Check for Draw20 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The revision of each sheet file, its text variables replaced, against the most common one (the first sheet's
    /// among equals). A sheet without a revision is `DRAW-19`'s; one whose variables have no known value is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let vars = Variables::of(cx.board());
        let mut sheets: Vec<(&Scene, String)> = Vec::new();
        for scene in cx.scenes() {
            let block = &scene.geometry.title_block;
            let rev = vars.shown(block, &block.rev).text.trim().to_owned();
            if !rev.is_empty() && !rev.contains("${") && !rev.contains("@{") {
                sheets.push((scene, rev));
            }
        }
        let keys: Vec<String> = sheets.iter().map(|(_, rev)| plain(rev)).collect();
        let Some(usual) = most_common(&keys) else {
            return Vec::new();
        };
        let (_, usual_rev) = &sheets[usual];
        let others: Vec<&Scene> = sheets
            .iter()
            .zip(&keys)
            .filter(|(_, key)| **key == keys[usual])
            .map(|((scene, _), _)| *scene)
            .collect();
        sheets
            .iter()
            .zip(&keys)
            .filter(|(_, key)| **key != keys[usual])
            .map(|((scene, rev), _)| {
                odd_one(cx, &META, scene, &others)
                    .message(format!(
                        "the title block says revision {rev}, but revision {usual_rev} on {}",
                        sheet_list(cx, &others)
                    ))
                    .fact(
                        "revision",
                        rev,
                        Provenance::Schematic {
                            file: scene.geometry.file.clone(),
                        },
                    )
                    .fix(
                        "give every sheet the same revision; a text variable of the project \
                         keeps them together",
                    )
                    .build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Draw20));

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn spellings_of_a_revision() {
        for r in ["B", "b", " Rev B", "REV.B", "rev: b", "Revision B"] {
            assert_eq!(plain(r), "b", "{r}");
        }
        assert_eq!(plain("Rev"), "rev");
        assert_ne!(plain("1.0"), plain("1.1"));
    }

    #[test]
    fn different_revisions() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw20, "draw-20_mixed_revisions"),
            ["DRAW-20:sheet /Power/"]
        );
    }
}

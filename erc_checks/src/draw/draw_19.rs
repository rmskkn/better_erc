//! `DRAW-19` Title block without a title, revision or date, or with a text variable that does not resolve

use super::sheet_frame::Variables;
use super::sheet_subject;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};

pub struct Draw19;

static META: CheckMeta = CheckMeta {
    id: "DRAW-19",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[],
};

impl Check for Draw19 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The title block of each sheet file, its text variables replaced: a title, revision or date that prints empty,
    /// and variables in any of its texts that neither KiCad nor the project file defines. Without a project file
    /// the variables are not judged.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let vars = Variables::of(cx.board());
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let block = &scene.geometry.title_block;
            let named = [
                ("title", block.title.as_str()),
                ("revision", block.rev.as_str()),
                ("date", block.date.as_str()),
            ];
            let mut empty: Vec<String> = Vec::new();
            for (name, text) in named {
                if vars.shown(block, text).text.trim().is_empty() {
                    empty.push(format!("no {name}"));
                }
            }
            let mut undefined: Vec<String> = Vec::new();
            let more = block.comments.iter().map(|(_, text)| text.as_str());
            for text in named
                .into_iter()
                .map(|(_, text)| text)
                .chain([block.company.as_str()])
                .chain(more)
            {
                for name in vars.shown(block, text).undefined {
                    let reference = format!("${{{name}}}");
                    if !undefined.contains(&reference) {
                        undefined.push(reference);
                    }
                }
            }
            let mut wrong = Vec::new();
            let mut fix = Vec::new();
            if !empty.is_empty() {
                wrong.push(format!("the title block has {}", and_list(&empty)));
                fix.push("fill in the title block in the page settings");
            }
            if !undefined.is_empty() {
                wrong.push(format!(
                    "the title block prints {} as written: the project defines no such text variable",
                    and_list(&undefined)
                ));
                fix.push("correct the variable's name, or define it in the project settings");
            }
            if wrong.is_empty() {
                continue;
            }
            out.push(
                cx.finding(&META)
                    .subject(sheet_subject(cx, scene))
                    .message(wrong.join("; "))
                    .fix(fix.join("; "))
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Draw19));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, report_with};

    const CASE: &str = "draw-19_title_blocks";

    #[test]
    fn title_blocks() {
        assert_eq!(
            fingerprints(&super::Draw19, CASE),
            [
                "DRAW-19:sheet /Blank variable/",
                "DRAW-19:sheet /Misspelt variable/",
                "DRAW-19:sheet /No date/",
                "DRAW-19:sheet /No title block/",
            ]
        );
    }

    #[test]
    fn messages_say_what_is_missing() {
        let report = report_with(&super::Draw19, CASE, &crate::RunOptions::default());
        let mut messages: Vec<&str> = report.findings.iter().map(|f| f.message.as_str()).collect();
        messages.sort_unstable();
        assert_eq!(
            messages,
            [
                "the title block has no date",
                "the title block has no revision",
                "the title block has no title, no revision and no date",
                "the title block prints ${PRODCUT} as written: the project defines no such text variable",
            ]
        );
    }
}

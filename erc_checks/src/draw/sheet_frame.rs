//! What stands in a sheet's frame, for the checks that compare the sheets of a project (`DRAW-19`, `DRAW-20`,
//! `DRAW-21`): the title block with its text variables replaced, and which sheets differ from the rest

use super::sheet_subject;
use crate::Ctx;
use crate::finding::FindingBuilder;
use erc_analysis::scene::Scene;
use erc_model::Board;
use erc_model::geometry::TitleBlock;
use std::collections::BTreeMap;

/// The text variables KiCad sets by itself when it draws a title block, those of the block's own texts aside
const BUILT_IN: &[&str] = &[
    "#",
    "##",
    "CURRENT_DATE",
    "CURRENT_TIME_HH_MM_SS",
    "CURRENT_TIME_LOCALE",
    "FILENAME",
    "FILEPATH",
    "KICAD_VERSION",
    "LAYER",
    "PAPER",
    "PROJECTNAME",
    "SHEETNAME",
    "SHEETPATH",
    "VARIANT",
    "VARIANTNAME",
    "VARIANT_DESC",
    "VCSHASH",
    "VCSSHORTHASH",
];

/// Most variables replaced in one text: a variable that names itself ends here
const REPLACED_MAX: usize = 64;

/// The text variables a project defines
pub(super) struct Variables<'a> {
    project: BTreeMap<&'a str, &'a str>,
    /// Whether the project file was read: without it nothing says that a variable is not defined
    project_read: bool,
}

/// A title block text as KiCad prints it
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Shown {
    /// The text; a variable without a known value stays as written, `${NAME}`
    pub text: String,
    /// The names of the variables neither KiCad nor the project defines
    pub undefined: Vec<String>,
}

impl<'a> Variables<'a> {
    pub fn of(board: &'a Board) -> Self {
        Variables {
            project: board
                .settings
                .text_vars
                .iter()
                .filter_map(|v| Some((v.key.as_str(), v.value.get()?.as_str())))
                .collect(),
            project_read: board.source.files.iter().any(|f| f.ends_with(".kicad_pro")),
        }
    }

    /// `text` of the title block `block` with its variables replaced
    pub fn shown(&self, block: &TitleBlock, text: &str) -> Shown {
        let mut out = String::new();
        let mut undefined: Vec<String> = Vec::new();
        let mut rest = text.to_owned();
        let mut replaced = 0;
        while let Some(at) = rest.find("${") {
            let Some(len) = reference_len(&rest[at..]) else {
                break;
            };
            out.push_str(&rest[..at]);
            let reference = &rest[at..at + len];
            let after = &rest[at + len..];
            let name = &reference[2..len - 1];
            // `\${NAME}` prints the reference itself
            let escaped = out.ends_with('\\');
            let value = if escaped || replaced == REPLACED_MAX {
                None
            } else {
                self.value(block, name)
            };
            rest = if let Some(value) = value {
                replaced += 1;
                format!("{value}{after}")
            } else {
                out.push_str(reference);
                if !escaped
                    && self.is_undefined(block, name)
                    && !undefined.iter().any(|u| u == name)
                {
                    undefined.push(name.to_owned());
                }
                after.to_owned()
            };
        }
        out.push_str(&rest);
        Shown {
            text: out,
            undefined,
        }
    }

    /// What a variable stands for: a text of the block itself, else the project's
    fn value<'b>(&'b self, block: &'b TitleBlock, name: &str) -> Option<&'b str> {
        if BUILT_IN.contains(&name) {
            return None;
        }
        match name {
            "TITLE" => Some(&block.title),
            "ISSUE_DATE" => Some(&block.date),
            "REVISION" => Some(&block.rev),
            "COMPANY" => Some(&block.company),
            _ => comment(block, name).or_else(|| self.project.get(name).copied()),
        }
    }

    /// Whether nothing defines a variable. A reference to another item (`R1:VALUE`), an expression and a KiCad
    /// directive (`ERC_WARNING ...`) are not judged.
    fn is_undefined(&self, block: &TitleBlock, name: &str) -> bool {
        let plain = !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ' '));
        let directive = ["ERC_", "DRC_"].iter().any(|p| name.starts_with(p));
        self.project_read
            && plain
            && !directive
            && !BUILT_IN.contains(&name)
            && self.value(block, name).is_none()
    }
}

/// The text of `COMMENT1` to `COMMENT9`, empty for a comment the block does not have
fn comment<'b>(block: &'b TitleBlock, name: &str) -> Option<&'b str> {
    let number = name
        .strip_prefix("COMMENT")
        .filter(|n| n.len() == 1)?
        .parse::<u32>()
        .ok()
        .filter(|n| *n > 0)?;
    let text = block.comments.iter().find(|(n, _)| *n == number);
    Some(text.map_or("", |(_, t)| t.as_str()))
}

/// The length of the `${...}` that `text` starts with, braces inside it included; `None` when it does not end
fn reference_len(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (i, c) in text.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// The first item among those with the most common key; `None` without items
pub(super) fn most_common<K: PartialEq>(keys: &[K]) -> Option<usize> {
    let count = |i: usize| keys.iter().filter(|k| **k == keys[i]).count();
    // `max_by_key` keeps the last of equals
    (0..keys.len()).rev().max_by_key(|i| count(*i))
}

/// `/`, `/ and /MCU/`, `/ and 3 more sheets`
pub(super) fn sheet_list(cx: &Ctx, scenes: &[&Scene]) -> String {
    let names: Vec<String> = scenes
        .iter()
        .map(|s| {
            s.sheet
                .map_or_else(|| s.geometry.file.clone(), |id| cx.board().sheet_path(id))
        })
        .collect();
    match names.as_slice() {
        [first, rest @ ..] if rest.len() > 1 => format!("{first} and {} more sheets", rest.len()),
        few => crate::text::and_list(few),
    }
}

/// A finding on `scene`, which differs from `others`: those are related, so an editor points at them too
pub(super) fn odd_one<'c, 'a>(
    cx: &'c Ctx<'a>,
    meta: &'static crate::CheckMeta,
    scene: &Scene,
    others: &[&Scene],
) -> FindingBuilder<'c, 'a> {
    let f = cx.finding(meta).subject(sheet_subject(cx, scene));
    others
        .iter()
        .fold(f, |f, s| f.related(sheet_subject(cx, s)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variables(
        project: &[(&'static str, &'static str)],
        project_read: bool,
    ) -> Variables<'static> {
        Variables {
            project: project.iter().copied().collect(),
            project_read,
        }
    }

    fn block() -> TitleBlock {
        TitleBlock {
            title: "Sensor board".to_owned(),
            rev: "B".to_owned(),
            comments: vec![(2, "for ${CUSTOMER}".to_owned())],
            ..TitleBlock::default()
        }
    }

    #[test]
    fn variables_are_replaced() {
        let v = variables(&[("CUSTOMER", "ACME"), ("EMPTY", "")], true);
        let text = |t: &str| v.shown(&block(), t).text;
        assert_eq!(
            text("${TITLE} ${REVISION}, ${COMMENT2}"),
            "Sensor board B, for ACME"
        );
        assert_eq!(text("${EMPTY}${ISSUE_DATE}${COMMENT1}"), "");
        assert_eq!(text("${CURRENT_DATE}"), "${CURRENT_DATE}");
        assert_eq!(text("open ${CUSTOMER"), "open ${CUSTOMER");
        assert_eq!(text(r"\${CUSTOMER}"), r"\${CUSTOMER}");
    }

    #[test]
    fn undefined_variables() {
        let v = variables(&[("CUSTOMER", "ACME"), ("NESTED", "${NOBODY}")], true);
        let undefined = |t: &str| v.shown(&block(), t).undefined;
        assert_eq!(
            undefined("${CUSTMER} ${CUSTMER} ${NESTED}"),
            ["CUSTMER", "NOBODY"]
        );
        assert!(undefined("${#}/${##} ${VCSHASH} ${COMMENT9} ${CUSTOMER}").is_empty());
        assert!(undefined(r"${R1:VALUE} \${CUSTMER} ${ERC_WARNING check this}").is_empty());
        let alone = variables(&[], false);
        assert!(alone.shown(&block(), "${CUSTMER}").undefined.is_empty());
    }

    #[test]
    fn variable_naming_itself_ends() {
        let v = variables(&[("LOOP", "${LOOP}")], true);
        let shown = v.shown(&block(), "${LOOP}");
        assert_eq!(shown.text, "${LOOP}");
        assert!(shown.undefined.is_empty());
    }

    #[test]
    fn first_of_the_most_common() {
        assert_eq!(most_common::<&str>(&[]), None);
        assert_eq!(most_common(&["B", "A"]), Some(0));
        assert_eq!(most_common(&["C", "B", "B"]), Some(1));
    }
}

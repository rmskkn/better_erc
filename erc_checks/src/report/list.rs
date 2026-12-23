//! A list of findings as the text and Markdown reports show it: consequences under the finding that names their
//! [cause](crate::cause), and findings that say the same in one block ([`super::alike`]).

use super::alike::{self, Statement};
use crate::finding::Finding;
use crate::meta::Severity;
use std::collections::BTreeMap;

/// A finding with the consequences folded under it
pub(crate) struct Shown<'a> {
    pub finding: &'a Finding,
    pub consequences: Vec<&'a Finding>,
}

/// Findings shown together: one in full, or several that say the same
pub(crate) struct Lines<'a> {
    /// The message, with gaps where several differ
    pub message: String,
    /// Never empty. Each with what it says in the gaps
    pub shown: Vec<(Shown<'a>, Vec<String>)>,
}

impl Lines<'_> {
    pub fn check(&self) -> &str {
        &self.shown[0].0.finding.check
    }

    pub fn severity(&self) -> Severity {
        self.shown[0].0.finding.severity
    }

    /// The fix, where all have the same one
    pub fn fix(&self) -> Option<&str> {
        let first = self.shown[0].0.finding.fix.as_deref();
        first.filter(|_| {
            let mut all = self.shown.iter();
            all.all(|(s, _)| s.finding.fix.as_deref() == first)
        })
    }

    /// The findings, consequences included
    fn count(&self) -> usize {
        self.shown
            .iter()
            .map(|(s, _)| 1 + s.consequences.len())
            .sum()
    }
}

/// The lines of the style checks ([`crate::STYLE`]), which a report shows in a group of their own
pub(crate) struct StyleGroup<'a> {
    pub lines: Vec<Lines<'a>>,
    /// The findings in the group
    pub count: usize,
}

/// `lines` without those of the style checks, and those as a group; both keep their order. The group comes last, so
/// an error of a style check stays among the others.
pub(crate) fn split_style(lines: Vec<Lines<'_>>) -> (Vec<Lines<'_>>, StyleGroup<'_>) {
    let is_style = |l: &Lines| crate::is_style(l.check()) && l.severity() != Severity::Error;
    let (style, rest): (Vec<_>, Vec<_>) = lines.into_iter().partition(is_style);
    let count = style.iter().map(Lines::count).sum();
    (
        rest,
        StyleGroup {
            lines: style,
            count,
        },
    )
}

/// `findings` as a list shows them. A consequence whose cause is not in the list stands on its own. Without `merge`
/// every finding is by itself.
pub(crate) fn lines(findings: &[Finding], merge: bool) -> Vec<Lines<'_>> {
    let shown = nested(findings);
    if !merge {
        let alone = shown.into_iter().map(|s| Lines {
            message: s.finding.message.clone(),
            shown: vec![(s, Vec::new())],
        });
        return alone.collect();
    }
    let statements: Vec<Statement> = shown
        .iter()
        .map(|s| Statement {
            check: &s.finding.check,
            severity: s.finding.severity,
            message: &s.finding.message,
            names: names(s.finding).collect(),
        })
        .collect();
    let blocks = alike::blocks(&statements);
    drop(statements);
    let mut shown: Vec<Option<Shown>> = shown.into_iter().map(Some).collect();
    blocks
        .into_iter()
        .map(|b| Lines {
            message: b.message,
            shown: b
                .members
                .into_iter()
                .map(|m| {
                    let of = shown[m.at].take().expect("a finding is in one block");
                    (of, m.values)
                })
                .collect(),
        })
        .collect()
}

fn names(f: &Finding) -> impl Iterator<Item = &str> {
    f.subjects.iter().chain(&f.related).map(|s| s.name.as_str())
}

fn nested(findings: &[Finding]) -> Vec<Shown<'_>> {
    let key = |f: &'_ Finding, fingerprint: &str| {
        (
            f.board.clone(),
            f.variant.clone(),
            f.state.clone(),
            fingerprint.to_owned(),
        )
    };
    let mut out: Vec<Shown> = Vec::new();
    let mut places = BTreeMap::new();
    let mut folded = Vec::new();
    for finding in findings {
        if finding.folded_into.is_some() {
            folded.push(finding);
            continue;
        }
        places
            .entry(key(finding, &finding.fingerprint))
            .or_insert(out.len());
        out.push(Shown {
            finding,
            consequences: Vec::new(),
        });
    }
    let mut alone = false;
    for finding in folded {
        let cause = finding.folded_into.as_ref();
        let cause = cause.and_then(|c| places.get(&key(finding, &c.fingerprint)));
        if let Some(at) = cause {
            out[*at].consequences.push(finding);
        } else {
            alone = true;
            out.push(Shown {
                finding,
                consequences: Vec::new(),
            });
        }
    }
    if alone {
        let place = |s: &Shown| findings.iter().position(|f| std::ptr::eq(f, s.finding));
        out.sort_by_cached_key(place);
    }
    out
}

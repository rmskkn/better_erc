//! The report as Markdown for a pull request comment: a headline with the counts, the baseline delta, a table of
//! the findings worst first, and the style checks' findings, fixed findings, candidates, not-run checks and notes folded away.

use super::merge::{self, Item};
use super::{Render, Report, plural};
use crate::finding::{BaselineState, Confidence, Finding};
use crate::meta::Severity;
use std::fmt::Write;

impl Report {
    /// GitHub-flavoured Markdown, for a PR comment
    pub fn to_markdown(&self) -> String {
        self.to_markdown_with(Render::default())
    }

    /// [`Report::to_markdown`] with or without the related subjects, repeats merged or not (`render.color` is not
    /// used)
    pub fn to_markdown_with(&self, render: Render) -> String {
        let s = &self.summary;
        let mut out = String::new();
        let headline = if s.errors + s.warnings + s.suggestions + s.infos == 0 {
            "no findings".to_string()
        } else {
            format!(
                "{}, {}, {}",
                plural(s.errors, "error"),
                plural(s.warnings, "warning"),
                plural(s.suggestions, "suggestion")
            )
        };
        writeln!(out, "### better_erc: {headline}\n").unwrap();
        for b in &s.boards {
            let variant = s
                .variant
                .as_ref()
                .map_or(String::new(), |v| format!(", variant `{v}`"));
            writeln!(
                out,
                "**{}** ({}: {} sheets, {} parts, {} nets{}{variant})  ",
                cell(&b.name),
                b.tool,
                b.sheets,
                b.parts,
                b.nets,
                if b.layout { ", layout" } else { "" }
            )
            .unwrap();
        }
        if let Some(d) = &self.baseline {
            writeln!(
                out,
                "Against the baseline ({}): **{} new**, {} unchanged, {} fixed",
                d.tool,
                d.new,
                d.unchanged,
                d.fixed.len()
            )
            .unwrap();
        }
        if !self.findings.is_empty() {
            out.push('\n');
            let (items, style) = merge::split_style(merge::items(&self.findings, render.merge));
            if !items.is_empty() {
                rows(&mut out, items, render);
            }
            if style.count > 0 {
                details(&mut out, &format!("Drawing style ({})", style.count), |o| {
                    rows(o, style.items, render);
                });
            }
        }
        if let Some(d) = &self.baseline
            && !d.fixed.is_empty()
        {
            details(
                &mut out,
                &format!("Fixed since the baseline ({})", d.fixed.len()),
                |o| table(o, &d.fixed, render),
            );
        }
        if !self.candidates.is_empty() {
            details(
                &mut out,
                &format!("Candidates to judge ({})", self.candidates.len()),
                |o| table(o, &self.candidates, render),
            );
        }
        let not_run: Vec<_> = self.not_run().collect();
        if !not_run.is_empty() {
            details(&mut out, &format!("Not run ({})", not_run.len()), |o| {
                for n in &not_run {
                    writeln!(o, "- `{}` needs {}: {}", n.check, n.need, n.hint).unwrap();
                }
            });
        }
        for t in &self.needles {
            details(&mut out, &cell(&super::needles::heading(t)), |o| {
                super::needles::markdown(o, t, cell);
            });
        }
        if !self.notes.is_empty() {
            details(&mut out, &format!("Notes ({})", self.notes.len()), |o| {
                for n in &self.notes {
                    writeln!(o, "- {} {}: {}", n.kind, n.at, n.message).unwrap();
                }
            });
        }
        let merged = match self.merged(render) {
            0 => String::new(),
            n => format!(" · {n} merged (`--no-merge` shows all)"),
        };
        writeln!(
            out,
            "\n<sub>{} · checks: {} ran, {} not run, {} planned{merged} · `berc explain ID` for any check</sub>",
            self.tool, s.ran, s.not_run, s.planned
        )
        .unwrap();
        out
    }
}

fn table(out: &mut String, findings: &[Finding], render: Render) {
    rows(out, merge::items(findings, render.merge), render);
}

fn rows(out: &mut String, items: Vec<Item>, render: Render) {
    writeln!(out, "| | Check | Finding | Subjects |").unwrap();
    writeln!(out, "|---|---|---|---|").unwrap();
    for item in items {
        let f = match item {
            Item::Full(f) => f,
            Item::Rest(r) => {
                let new = if r.new > 0 {
                    format!(" (**{} new**)", r.new)
                } else {
                    String::new()
                };
                writeln!(
                    out,
                    "| {} | `{}` | {} more of the same{new}{} | {} |",
                    severity_emoji(r.severity),
                    r.check,
                    r.count,
                    r.names_count(),
                    cell(&r.subjects())
                )
                .unwrap();
                continue;
            }
        };
        let mut message = cell(&f.message);
        if f.confidence == Confidence::Estimate {
            message += " *(estimate)*";
        }
        if !f.also.is_empty() {
            write!(message, " (also {})", f.also.join(", ")).unwrap();
        }
        if f.baseline == Some(BaselineState::New) {
            message += " **new**";
        }
        if let Some(w) = &f.waiver {
            let state = if w.applied() {
                "waived"
            } else {
                "waiver stale or expired"
            };
            write!(
                message,
                "<br>*{state}: {} ({})*",
                cell(&w.reason),
                cell(&w.who)
            )
            .unwrap();
        }
        if let Some(fix) = &f.fix {
            write!(message, "<br>Fix: {}", cell(fix)).unwrap();
        }
        let subjects: Vec<String> = f.subjects.iter().map(|s| s.to_string()).collect();
        let mut subjects = cell(&subjects.join(", "));
        if render.related && !f.related.is_empty() {
            let names: Vec<String> = f.related.iter().map(|s| s.to_string()).collect();
            write!(
                subjects,
                "<br><sub>related: {}</sub>",
                cell(&names.join(", "))
            )
            .unwrap();
        }
        writeln!(
            out,
            "| {} | `{}` `#{}` | {message} | {subjects} |",
            emoji(f),
            f.check,
            f.short_id,
        )
        .unwrap();
    }
}

fn details(out: &mut String, summary: &str, body: impl FnOnce(&mut String)) {
    writeln!(out, "\n<details><summary>{summary}</summary>\n").unwrap();
    body(out);
    writeln!(out, "\n</details>").unwrap();
}

/// The catalogue's severity marks
fn emoji(f: &Finding) -> &'static str {
    if f.confidence == Confidence::Candidate {
        return "🔎";
    }
    severity_emoji(f.severity)
}

fn severity_emoji(s: Severity) -> &'static str {
    match s {
        Severity::Error => "🛑",
        Severity::Warning => "⚠️",
        Severity::Suggestion => "💡",
        Severity::Info => "ℹ️",
    }
}

/// Text safe in a table cell: one line, `|` and HTML escaped
fn cell(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('|', "\\|")
        .replace('\n', " ")
}

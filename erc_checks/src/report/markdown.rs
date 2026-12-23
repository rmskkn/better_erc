//! The report as Markdown for a pull request comment: a headline with the counts, the baseline delta, a table of
//! the findings worst first, and the style checks' findings, fixed findings, candidates, not-run checks and notes folded away.

use super::list::{self, Lines, Shown};
use super::text::Said;
use super::{Render, Report, plural};
use crate::finding::{BaselineState, Confidence, Finding};
use crate::meta::Severity;
use std::fmt::Write;

impl Report {
    /// GitHub-flavoured Markdown, for a PR comment
    pub fn to_markdown(&self) -> String {
        self.to_markdown_with(Render::default())
    }

    /// [`Report::to_markdown`] with or without the related subjects, similar ones in blocks or not (`render.color` is not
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
            ) + &match s.folded {
                0 => String::new(),
                n => format!(", {n} under their cause"),
            }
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
            let (lines, style) = list::split_style(list::lines(&self.findings, render.merge));
            if !lines.is_empty() {
                rows(&mut out, &lines, render);
            }
            if style.count > 0 {
                details(&mut out, &format!("Drawing style ({})", style.count), |o| {
                    rows(o, &style.lines, render);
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
        writeln!(
            out,
            "\n<sub>{} · checks: {} ran, {} not run, {} planned · `berc explain ID` for any check</sub>",
            self.tool, s.ran, s.not_run, s.planned
        )
        .unwrap();
        out
    }
}

fn table(out: &mut String, findings: &[Finding], render: Render) {
    rows(out, &list::lines(findings, render.merge), render);
}

fn rows(out: &mut String, lines: &[Lines], render: Render) {
    writeln!(out, "| | Check | Finding | Subjects |").unwrap();
    writeln!(out, "|---|---|---|---|").unwrap();
    for l in lines {
        let first = l.shown[0].0.finding;
        let mut message = cell(&l.message);
        if let [(one, _)] = &l.shown[..] {
            message += &marks(first);
            if let Some(fix) = &first.fix {
                write!(message, "<br>Fix: {}", cell(fix)).unwrap();
            }
            message += &consequences(one);
            writeln!(
                out,
                "| {} | `{}` `#{}` | {message} | {} |",
                emoji(first),
                first.check,
                first.short_id,
                subjects(first, render.related)
            )
            .unwrap();
            continue;
        }
        if let Some(fix) = l.fix() {
            write!(message, "<br>Fix: {}", cell(fix)).unwrap();
        }
        let each: Vec<String> = l
            .shown
            .iter()
            .map(|(shown, values)| member(shown, values, l, render))
            .collect();
        writeln!(
            out,
            "| {} | `{}` ({}) | {message} | {} |",
            emoji(first),
            first.check,
            l.shown.len(),
            each.join("<br>")
        )
        .unwrap();
    }
}

/// One finding of a block
fn member(shown: &Shown, values: &[String], of: &Lines, render: Render) -> String {
    let f = shown.finding;
    let said = Said::of(f, &of.message, values);
    let mut out = format!("`#{}` {}{}", f.short_id, cell(&said.what), marks(f));
    if render.related && !said.related.is_empty() {
        write!(
            out,
            " <sub>related: {}</sub>",
            cell(&said.related.join(", "))
        )
        .unwrap();
    }
    if let Some(fix) = f.fix.as_ref().filter(|_| of.fix().is_none()) {
        write!(out, "<br>Fix: {}", cell(fix)).unwrap();
    }
    out + &consequences(shown)
}

/// The findings folded under one
fn consequences(shown: &Shown) -> String {
    let mut out = String::new();
    for f in &shown.consequences {
        write!(
            out,
            "<br>Leads to {} `{}` `#{}`: {}{} ({})",
            emoji(f),
            f.check,
            f.short_id,
            cell(&f.message),
            marks(f),
            subjects(f, false)
        )
        .unwrap();
    }
    out
}

/// What sets a finding apart, after its message
fn marks(f: &Finding) -> String {
    let mut out = String::new();
    if f.confidence == Confidence::Estimate {
        out += " *(estimate)*";
    }
    if !f.also.is_empty() {
        write!(out, " (also {})", f.also.join(", ")).unwrap();
    }
    if let Some(own) = f.own_severity {
        write!(out, " ({} by itself)", own.name()).unwrap();
    }
    if f.baseline == Some(BaselineState::New) {
        out += " **new**";
    }
    if let Some(w) = &f.waiver {
        let state = if w.applied() {
            "waived"
        } else {
            "waiver stale or expired"
        };
        write!(out, "<br>*{state}: {} ({})*", cell(&w.reason), cell(&w.who)).unwrap();
    }
    out
}

fn subjects(f: &Finding, related: bool) -> String {
    let names = |refs: &[crate::SubjectRef]| {
        let names: Vec<String> = refs.iter().map(ToString::to_string).collect();
        cell(&names.join(", "))
    };
    let mut out = names(&f.subjects);
    if related && !f.related.is_empty() {
        write!(out, "<br><sub>related: {}</sub>", names(&f.related)).unwrap();
    }
    out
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
    match f.severity {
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

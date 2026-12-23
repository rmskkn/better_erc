//! The findings of the text report: one in full, a block of similar ones, and the consequences under a cause.

use super::Render;
use super::list::{self, Lines, Shown};
use crate::finding::{BaselineState, Confidence, Finding};
use crate::meta::Severity;
use crate::project_file::waiver::{WaiverStatus, day};
use anstyle::{AnsiColor, Style};
use std::fmt::Write;

/// The start of a line that goes on with a finding
const INDENT: &str = "                            ";

/// The colours of the text rendering; all plain without colour
pub(super) struct Styles {
    pub bold: Style,
    new: Style,
    dim: Style,
    error: Style,
    warning: Style,
    suggestion: Style,
}

impl Styles {
    pub fn new(color: bool) -> Styles {
        let s = |style: Style| if color { style } else { Style::new() };
        Styles {
            bold: s(Style::new().bold()),
            new: s(AnsiColor::Magenta.on_default().bold()),
            dim: s(Style::new().dimmed()),
            error: s(AnsiColor::Red.on_default().bold()),
            warning: s(AnsiColor::Yellow.on_default().bold()),
            suggestion: s(AnsiColor::Cyan.on_default()),
        }
    }

    fn severity(&self, s: Severity) -> Style {
        match s {
            Severity::Error => self.error,
            Severity::Warning => self.warning,
            Severity::Suggestion => self.suggestion,
            Severity::Info => self.dim,
        }
    }
}

impl Finding {
    /// The finding as the text report writes it, without colours: severity, check, message, subjects, related
    /// subjects, facts, fix
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        write_finding(&mut out, self, &Styles::new(false), true);
        out
    }
}

/// A list of findings as `render` says
pub(super) fn write_findings(out: &mut String, findings: &[Finding], st: &Styles, render: Render) {
    for l in list::lines(findings, render.merge) {
        write_lines(out, &l, st, render);
    }
}

pub(super) fn write_lines(out: &mut String, lines: &Lines, st: &Styles, render: Render) {
    if let [(one, _)] = &lines.shown[..] {
        write_finding(out, one.finding, st, render.related);
        write_consequences(out, one, st, render);
        return;
    }
    let sev = st.severity(lines.severity());
    writeln!(
        out,
        "  {}{:<10}{} {:<14} {}",
        sev.render(),
        lines.severity().name(),
        sev.render_reset(),
        format!("{} ({})", lines.check(), lines.shown.len()),
        lines.message
    )
    .unwrap();
    let fix = lines.fix();
    if let Some(fix) = fix {
        writeln!(out, "{INDENT}fix: {fix}").unwrap();
    }
    for (shown, values) in &lines.shown {
        let f = shown.finding;
        let said = Said::of(f, &lines.message, values);
        let related = if render.related && !said.related.is_empty() {
            format!(
                " {}related: {}{}",
                st.dim.render(),
                said.related.join(", "),
                st.dim.render_reset()
            )
        } else {
            String::new()
        };
        writeln!(
            out,
            "{INDENT}#{:<4} {}{related}{}",
            f.short_id,
            said.what,
            tags(f, st)
        )
        .unwrap();
        if let Some(own) = f.fix.as_ref().filter(|_| fix.is_none()) {
            writeln!(out, "{INDENT}      fix: {own}").unwrap();
        }
        write_waiver(out, f);
        write_consequences(out, shown, st, render);
    }
}

/// What a line of a block says of one finding
pub(super) struct Said {
    /// Its values in the gaps of the message, then the subjects that neither has
    pub what: String,
    /// The related subjects that neither has
    pub related: Vec<String>,
}

impl Said {
    pub fn of(f: &Finding, message: &str, values: &[String]) -> Said {
        let is_new =
            |name: &str| !message.contains(name) && !values.iter().any(|v| v.contains(name));
        let left = |refs: &[crate::SubjectRef]| -> Vec<String> {
            let left = refs.iter().filter(|s| is_new(&s.name));
            left.map(ToString::to_string).collect()
        };
        let mut what = values.join(" · ");
        let mut subjects = left(&f.subjects);
        if what.is_empty() && subjects.is_empty() {
            subjects = f.subjects.iter().map(ToString::to_string).collect();
        }
        if !subjects.is_empty() {
            let subjects = subjects.join(", ");
            what = if what.is_empty() {
                subjects
            } else {
                format!("{what} ({subjects})")
            };
        }
        Said {
            what,
            related: left(&f.related),
        }
    }
}

/// `leads to error RAIL-9 #x4t: message` for each consequence, whole without `render.merge`
fn write_consequences(out: &mut String, shown: &Shown, st: &Styles, render: Render) {
    for f in &shown.consequences {
        let sev = st.severity(f.severity);
        writeln!(
            out,
            "{INDENT}leads to {}{}{} {} #{}: {}{}",
            sev.render(),
            f.severity.name(),
            sev.render_reset(),
            f.check,
            f.short_id,
            f.message,
            tags(f, st)
        )
        .unwrap();
        if render.merge {
            let unnamed: Vec<String> = f
                .subjects
                .iter()
                .filter(|s| !f.message.contains(&s.name))
                .map(ToString::to_string)
                .collect();
            if !unnamed.is_empty() {
                writeln!(out, "{INDENT}  {}", unnamed.join(", ")).unwrap();
            }
            write_waiver(out, f);
        } else {
            write_details(out, f, st, render.related);
        }
    }
}

/// What sets a finding apart, after its message
fn tags(f: &Finding, st: &Styles) -> String {
    let mut out = String::new();
    if f.confidence == Confidence::Estimate {
        out += " (estimate)";
    }
    if !f.also.is_empty() {
        write!(out, " (also {})", f.also.join(", ")).unwrap();
    }
    if let Some(own) = f.own_severity {
        write!(out, " ({} by itself)", own.name()).unwrap();
    }
    if f.baseline == Some(BaselineState::New) {
        write!(out, " {}[new]{}", st.new.render(), st.new.render_reset()).unwrap();
    }
    out += match f.waiver.as_ref().map(|w| &w.status) {
        Some(WaiverStatus::Applied) => " [waived]",
        Some(WaiverStatus::Stale { .. }) => " [waiver stale]",
        Some(WaiverStatus::Expired) => " [waiver expired]",
        None => "",
    };
    out
}

fn write_finding(out: &mut String, f: &Finding, st: &Styles, related: bool) {
    let sev = st.severity(f.severity);
    writeln!(
        out,
        "  {}{:<10}{} {:<14} {}{}",
        sev.render(),
        f.severity.name(),
        sev.render_reset(),
        format!("{} #{}", f.check, f.short_id),
        f.message,
        tags(f, st)
    )
    .unwrap();
    write_details(out, f, st, related);
}

/// The lines under a finding's message
fn write_details(out: &mut String, f: &Finding, st: &Styles, related: bool) {
    let subjects: Vec<String> = f.subjects.iter().map(|s| s.to_string()).collect();
    writeln!(out, "  {:<10} {:<14} {}", "", "", subjects.join(", ")).unwrap();
    if related && !f.related.is_empty() {
        let names: Vec<String> = f.related.iter().map(|s| s.to_string()).collect();
        writeln!(
            out,
            "  {:<10} {:<14} {}related: {}{}",
            "",
            "",
            st.dim.render(),
            names.join(", "),
            st.dim.render_reset()
        )
        .unwrap();
    }
    for fact in &f.facts {
        writeln!(
            out,
            "  {:<10} {:<14} {}{} = {} ({}){}",
            "",
            "",
            st.dim.render(),
            fact.name,
            fact.value,
            fact.source,
            st.dim.render_reset()
        )
        .unwrap();
    }
    if let Some(fix) = &f.fix {
        writeln!(out, "  {:<10} {:<14} fix: {fix}", "", "").unwrap();
    }
    if let Some(h) = &f.input_hash {
        writeln!(
            out,
            "  {:<10} {:<14} {}input {h}{}",
            "",
            "",
            st.dim.render(),
            st.dim.render_reset()
        )
        .unwrap();
    }
    write_waiver(out, f);
}

fn write_waiver(out: &mut String, f: &Finding) {
    if let Some(w) = &f.waiver {
        let verb = if w.applied() { "waived" } else { "was waived" };
        writeln!(
            out,
            "  {:<10} {:<14} {verb} by {} on {}: {}",
            "",
            "",
            w.who,
            day(w.date),
            w.reason
        )
        .unwrap();
    }
}

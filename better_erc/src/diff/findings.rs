//! What two berc versions find on the same designs, the library side of `berc checks compare`: the findings gone and
//! added per design and per check, matched by board and fingerprint as a baseline matches them.
//!
//! Only the fields the comparison needs are read from a JSON report, so a report of an older or a newer version
//! reads as long as those stay.

use anstyle::{AnsiColor, Style};
use erc_checks::{Finding, Report};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::PathBuf;

/// The version of the JSON shape of [`FindingsDiff`]
pub const SCHEMA_VERSION: u32 = 1;

/// A finding as the comparison reads it from a report
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Found {
    /// `I2C-1`
    pub check: String,
    /// `error`, `warning`, `suggestion`, `info`
    pub severity: String,
    /// The board's name in the design
    pub board: String,
    pub fingerprint: String,
    pub message: String,
}

impl Found {
    fn of(f: &Finding) -> Found {
        Found {
            check: f.check.clone(),
            severity: f.severity.to_string(),
            board: f.board.clone(),
            fingerprint: f.fingerprint.clone(),
            message: f.message.clone(),
        }
    }
}

/// The findings of a run on one design
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Findings {
    pub findings: Vec<Found>,
}

impl Findings {
    /// The findings of a report; the candidates of the judgement checks are left out
    pub fn of(report: &Report) -> Findings {
        Findings {
            findings: report.findings.iter().map(Found::of).collect(),
        }
    }

    /// The findings of a JSON report (`berc check --format json`) of any version that has the fields of [`Found`]
    pub fn from_json(text: &str) -> Result<Findings, serde_json::Error> {
        serde_json::from_str(text)
    }

    /// Keeps the findings of these check ids and categories (`I2C-3`, `BOM`); an empty list keeps all
    pub fn keep(&mut self, only: &[String]) {
        let picked = |check: &str| {
            let category = check.rsplit_once('-').map_or(check, |(c, _)| c);
            only.is_empty() || only.iter().any(|o| o == check || o == category)
        };
        self.findings.retain(|f| picked(&f.check));
    }
}

/// What changed on one design
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesignFindings {
    /// The path the design was asked for by
    pub path: PathBuf,
    /// Why the design was not compared: a version could not check it. The rest is then empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The findings both versions have
    pub same: usize,
    /// The old version's findings the new one lacks
    pub gone: Vec<Found>,
    /// The new version's findings the old one lacks
    pub added: Vec<Found>,
}

impl DesignFindings {
    /// Compares the findings of two runs on the design at `path`
    pub fn of(path: PathBuf, old: &Findings, new: &Findings) -> DesignFindings {
        let gone = without(&old.findings, &new.findings);
        let added = without(&new.findings, &old.findings);
        DesignFindings {
            path,
            error: None,
            same: new.findings.len() - added.len(),
            gone,
            added,
        }
    }

    /// A design a version could not check
    pub fn failed(path: PathBuf, error: String) -> DesignFindings {
        DesignFindings {
            path,
            error: Some(error),
            ..DesignFindings::default()
        }
    }
}

/// The findings of `all` with no match in `other`; a fingerprint found twice needs two matches
fn without(all: &[Found], other: &[Found]) -> Vec<Found> {
    let mut left: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for f in other {
        *left.entry((&f.board, &f.fingerprint)).or_default() += 1;
    }
    all.iter()
        .filter(
            |f| match left.get_mut(&(f.board.as_str(), f.fingerprint.as_str())) {
                Some(n) if *n > 0 => {
                    *n -= 1;
                    false
                }
                _ => true,
            },
        )
        .cloned()
        .collect()
}

/// What changed for one check over all designs
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckDelta {
    pub check: String,
    pub gone: usize,
    pub added: usize,
    /// The designs with a finding gone or added
    pub designs: usize,
}

/// What two versions find on the same designs
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindingsDiff {
    /// [`SCHEMA_VERSION`]
    pub schema: u32,
    /// The old version's version line, `berc 0.12.0 (a96fb016, commit ...)`
    pub old: String,
    /// The new version's version line
    pub new: String,
    /// The checks with a finding gone or added, in natural order
    pub checks: Vec<CheckDelta>,
    /// In the order asked for
    pub designs: Vec<DesignFindings>,
}

impl FindingsDiff {
    /// The comparison of several designs, counted per check
    pub fn new(old: String, new: String, designs: Vec<DesignFindings>) -> FindingsDiff {
        let mut deltas: BTreeMap<&str, CheckDelta> = BTreeMap::new();
        for d in &designs {
            for f in &d.gone {
                deltas.entry(&f.check).or_default().gone += 1;
            }
            for f in &d.added {
                deltas.entry(&f.check).or_default().added += 1;
            }
            let touched: BTreeSet<&str> =
                d.gone.iter().chain(&d.added).map(|f| &*f.check).collect();
            for check in touched {
                deltas.entry(check).or_default().designs += 1;
            }
        }
        let mut checks: Vec<CheckDelta> = deltas
            .into_iter()
            .map(|(check, delta)| CheckDelta {
                check: check.to_owned(),
                ..delta
            })
            .collect();
        checks.sort_by(|a, b| erc_model::natural_cmp(&a.check, &b.check));
        FindingsDiff {
            schema: SCHEMA_VERSION,
            old,
            new,
            checks,
            designs,
        }
    }

    /// Whether no finding is gone or added on the designs compared
    pub fn is_empty(&self) -> bool {
        self.checks.is_empty()
    }

    /// Whether both versions checked every design
    pub fn is_complete(&self) -> bool {
        self.designs.iter().all(|d| d.error.is_none())
    }

    /// The comparison as text: each design with its findings gone and added, then the counts per check. In colour
    /// when `colour`: gone red, added green.
    pub fn render(&self, colour: bool) -> String {
        let style = |s: Style| if colour { s } else { Style::new() };
        let bold = style(Style::new().bold());
        let red = style(AnsiColor::Red.on_default().bold());
        let green = style(AnsiColor::Green.on_default().bold());
        let mut out = format!("old: {}\nnew: {}\n\n", self.old, self.new);
        for d in &self.designs {
            let path = d.path.display();
            if let Some(e) = &d.error {
                let _ = writeln!(out, "{bold}{path}{bold:#}: {red}not compared{red:#}: {e}");
                continue;
            }
            let _ = writeln!(
                out,
                "{bold}{path}{bold:#}: {} gone, {} added, {} same",
                d.gone.len(),
                d.added.len(),
                d.same
            );
            for (what, color, findings) in [("gone", red, &d.gone), ("added", green, &d.added)] {
                for f in findings {
                    let _ = writeln!(
                        out,
                        "  {color}{what:<5}{color:#}  {:<10}  {:<8}  {}",
                        f.severity, f.check, f.message
                    );
                }
            }
        }
        out.push('\n');
        if !self.checks.is_empty() {
            let _ = writeln!(out, "{bold}check      gone  added  designs{bold:#}");
            for c in &self.checks {
                let _ = writeln!(
                    out,
                    "{:<8}  {:>5}  {:>5}  {:>7}",
                    c.check, c.gone, c.added, c.designs
                );
            }
            out.push('\n');
        }
        let failed = self.designs.iter().filter(|d| d.error.is_some()).count();
        let _ = writeln!(
            out,
            "{} designs compared, {failed} not: {} findings gone, {} added",
            self.designs.len() - failed,
            self.checks.iter().map(|c| c.gone).sum::<usize>(),
            self.checks.iter().map(|c| c.added).sum::<usize>()
        );
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(check: &str, board: &str, subject: &str) -> Found {
        Found {
            check: check.to_owned(),
            severity: "warning".to_owned(),
            board: board.to_owned(),
            fingerprint: format!("{check}:{subject}"),
            message: format!("{subject} is wrong"),
        }
    }

    fn findings(findings: &[Found]) -> Findings {
        Findings {
            findings: findings.to_vec(),
        }
    }

    /// Findings match by board and fingerprint, whatever the message; one found twice needs two matches
    #[test]
    fn gone_and_added() {
        let (r1, r2) = (found("BOM-5", "a", "R1"), found("BOM-5", "a", "R2"));
        let other_board = found("BOM-5", "b", "R1");
        let reworded = Found {
            message: "another text".to_owned(),
            ..r1.clone()
        };
        let old = findings(&[r1.clone(), r1.clone(), r2.clone()]);
        let new = findings(&[reworded, r2, other_board.clone()]);
        let d = DesignFindings::of("a".into(), &old, &new);
        assert_eq!(d.same, 2);
        assert_eq!(d.gone, [r1]);
        assert_eq!(d.added, [other_board]);
    }

    #[test]
    fn counted_per_check() {
        let (a, b) = (found("I2C-10", "a", "R1"), found("I2C-9", "a", "R1"));
        let none = Findings::default();
        let d = FindingsDiff::new(
            "berc 1".to_owned(),
            "berc 2".to_owned(),
            vec![
                DesignFindings::of("x".into(), &findings(&[a.clone(), b.clone()]), &none),
                DesignFindings::of("y".into(), &none, &findings(&[a])),
                DesignFindings::failed("z".into(), "old: no such file".to_owned()),
            ],
        );
        let delta = |check: &str, gone, added, designs| CheckDelta {
            check: check.to_owned(),
            gone,
            added,
            designs,
        };
        assert_eq!(
            d.checks,
            [delta("I2C-9", 1, 0, 1), delta("I2C-10", 1, 1, 2)]
        );
        assert!(!d.is_empty());
        assert!(!d.is_complete());
        let text = d.render(false);
        assert!(text.contains("x: 2 gone, 0 added, 0 same\n"), "{text}");
        assert!(
            text.contains("z: not compared: old: no such file\n"),
            "{text}"
        );
        assert!(
            text.ends_with("2 designs compared, 1 not: 2 findings gone, 1 added\n"),
            "{text}"
        );
    }

    /// A report of another version reads by the few fields compared
    #[test]
    fn reads_the_fields_it_needs() {
        let mut f = Findings::from_json(
            r#"{"schema": 7, "findings": [
                {"check": "I2C-1", "severity": "error", "board": "a", "fingerprint": "I2C-1:net /SDA",
                 "message": "no pull-up", "unknown": {"a": 1}},
                {"check": "BOM-5", "severity": "warning", "board": "a", "fingerprint": "BOM-5:part R1",
                 "message": "no value"}
            ]}"#,
        )
        .expect("a report");
        f.keep(&["I2C".to_owned()]);
        assert_eq!(f.findings.len(), 1);
        f.keep(&["I2C-10".to_owned()]);
        assert!(f.findings.is_empty());
    }
}

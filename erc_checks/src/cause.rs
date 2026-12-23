//! One cause, one finding. Several checks can report what one mistake does: a regulator of the wrong voltage is
//! misnamed (`RAIL-3`) and has no headroom (`RAIL-9`). The finding that names the root cause is shown, the others
//! are folded under it as its consequences.
//!
//! This is not an overlap (`≈`, [`crate::CheckMeta::overlaps`]): two checks that overlap say the same thing and
//! one of them is dropped. A consequence says something else, so it is kept.
//!
//! - **Who says so.** [`CONSEQUENCES`] lists the pairs of checks, with what two findings must have in common. A pair
//!   belongs there only when correcting the cause always settles the consequence. Both findings must be on one
//!   board, in one variant and one power state.
//! - **Who is shown.** The root: a consequence of a consequence belongs to the finding at the start of the chain. A
//!   finding with several causes belongs to the first in the order of the list.
//! - **Severity.** The shown finding has the highest severity of itself and its consequences, so an error never
//!   hides under a warning. [`Finding::own_severity`] keeps what its own check gave it.
//! - **Reports.** A folded finding stays in [`Report::findings`](crate::Report::findings), JSON and SARIF, marked
//!   with the finding it belongs to ([`Finding::folded_into`]). Text and Markdown list it under that finding. The
//!   severity counts leave it out.
//! - **Waivers.** Each finding keeps its fingerprint and its own waiver. A waived consequence stays folded and no
//!   longer raises the severity. A waived cause is no cause: its consequences stand on their own again.
//! - **Baselines and the verdict.** Every finding is compared, and judged by its own severity, folded or not. Folding
//!   changes neither what is new nor the exit code.
//! - **Selecting checks.** A cause that is disabled, not selected by `--only` or not run gives no finding, so its
//!   consequences stand on their own. `--only '#k3f'` keeps the consequences of the finding it picks, and shows a
//!   folded finding it picks on its own.
//! - **Candidates** of judgement checks are neither causes nor consequences.

use crate::finding::{Finding, FindingRef};
use std::collections::{BTreeMap, BTreeSet};

/// A check whose findings can follow from another check's
#[derive(Clone, Copy, Debug)]
pub struct Consequence {
    /// The check whose finding is folded
    pub check: &'static str,
    /// The check that names the root cause
    pub cause: &'static str,
    /// Kinds of subjects ([`crate::SubjectRef::kind`]) of which the cause has every one the consequence has. A finding
    /// with no subject of a kind is compared by the related ones.
    pub every: &'static [&'static str],
    /// Kinds of which a subject of the cause is among the consequence's subjects or related ones
    pub some: &'static [&'static str],
}

const fn follows(
    check: &'static str,
    cause: &'static str,
    every: &'static [&'static str],
    some: &'static [&'static str],
) -> Consequence {
    Consequence {
        check,
        cause,
        every,
        some,
    }
}

/// Every pair of checks where one names the cause of the other's finding. For one check the first pair that holds
/// decides. The pairs form no cycle.
pub static CONSEQUENCES: &[Consequence] = &[
    // The wrong regulator, by the voltage in the name of its rail: another part has another output and dropout
    follows("RAIL-9", "RAIL-3", &["part"], &["net"]),
    // A label named like a rail puts the pin on the rail
    follows("SHORT-6", "WIRE-5", &["net", "pin"], &[]),
    // A reset or boot pin used as a GPIO: what it was to drive stays in reset
    follows("BOOT-6", "MUX-4", &[], &["pin"]),
    follows("IO-13", "MUX-4", &["net"], &["pin"]),
    // The part on the way to the bootloader is held in reset
    follows("BOOT-6", "IO-13", &[], &["pin"]),
    // A label without a partner leaves its one pin without a supply or a driver
    follows("RAIL-1", "WIRE-1", &["net"], &[]),
    follows("IO-1", "WIRE-1", &["net"], &[]),
    // The input that floats is a boot pin, an enable, a reset or a serial input, and that check says what follows
    follows("IO-1", "BOOT-1", &["pin"], &[]),
    follows("IO-1", "IO-12", &["pin"], &[]),
    follows("IO-1", "CLK-5", &["pin"], &[]),
    follows("IO-1", "SER-5", &["pin"], &[]),
    // The open pin is the missing line of an interface
    follows("WIRE-8", "SER-5", &["pin"], &[]),
    // A rail without a source
    follows("DEC-10", "RAIL-5", &["net"], &[]),
    // One missing pull-up on an open-drain line
    follows("LOGIC-7", "IO-15", &["net", "pin"], &[]),
    follows("IO-8", "LOGIC-7", &["net", "pin"], &[]),
    // A pull-up against a pull-down is a divider that draws current
    follows("LEAK-1", "IO-16", &["part"], &[]),
    // One name without the mark of an active-low signal
    follows("NAME-10", "LOGIC-8", &["net", "pin"], &[]),
    // One open connector shell
    follows("CONN-16", "USB-4", &["pin"], &[]),
    // A bus without test points
    follows("TEST-5", "DBG-18", &["net"], &[]),
];

impl Consequence {
    /// Whether finding `f` of [`Consequence::check`] follows from finding `cause` of [`Consequence::cause`]
    fn holds(&self, f: &Finding, cause: &Finding) -> bool {
        f.board == cause.board
            && f.variant == cause.variant
            && f.state == cause.state
            && self.every.iter().all(|kind| {
                let of = names(f, kind);
                !of.is_empty() && of.is_subset(&names(cause, kind))
            })
            && self.some.iter().all(|kind| {
                let of = names(cause, kind);
                let mut all = f.subjects.iter().chain(&f.related);
                all.any(|s| s.kind == *kind && of.contains(s.name.as_str()))
            })
    }
}

/// The names of a finding's subjects of one kind, else of its related ones
fn names<'f>(f: &'f Finding, kind: &str) -> BTreeSet<&'f str> {
    [&f.subjects, &f.related]
        .into_iter()
        .map(|refs| {
            let of_kind = refs.iter().filter(|s| s.kind == kind);
            of_kind.map(|s| s.name.as_str()).collect::<BTreeSet<_>>()
        })
        .find(|names| !names.is_empty())
        .unwrap_or_default()
}

/// Folds the findings of a run by [`CONSEQUENCES`], from scratch: whatever an earlier fold did is undone first, so it
/// can run again when waivers changed what is a cause
pub(crate) fn fold(findings: &mut [Finding]) {
    fold_by(CONSEQUENCES, findings);
}

fn fold_by(pairs: &[Consequence], findings: &mut [Finding]) {
    for f in findings.iter_mut() {
        f.unfold();
    }
    let mut by_check: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, f) in findings.iter().enumerate() {
        by_check.entry(&f.check).or_default().push(i);
    }
    let cause = |f: &Finding| {
        pairs.iter().filter(|c| c.check == f.check).find_map(|c| {
            let of = by_check.get(c.cause)?;
            of.iter()
                .copied()
                .find(|j| !findings[*j].waived() && c.holds(f, &findings[*j]))
        })
    };
    let causes: Vec<Option<usize>> = findings.iter().map(cause).collect();
    for (i, first) in causes.iter().enumerate() {
        let Some(mut root) = *first else { continue };
        while let Some(next) = causes[root] {
            root = next;
        }
        let own = findings[i].severity();
        let raises = !findings[i].waived() && own < findings[root].severity;
        findings[i].folded_into = Some(FindingRef::to(&findings[root]));
        if raises {
            let shown = &mut findings[root];
            shown.own_severity.get_or_insert(shown.severity);
            shown.severity = own;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_file::waiver::{FindingWaiver, WaiverStatus};
    use crate::{Confidence, Severity, SubjectRef};
    use erc_model::{BoardId, Subject, Time};

    fn finding(check: &str, severity: Severity, subjects: &[&str], related: &[&str]) -> Finding {
        let refs = |names: &[&str]| -> Vec<SubjectRef> {
            let split = names.iter().map(|n| n.split_once(' ').expect("kind name"));
            split
                .map(|(kind, name)| SubjectRef {
                    subject: Subject::Board(BoardId(0)),
                    kind: kind.to_owned(),
                    name: name.to_owned(),
                })
                .collect()
        };
        Finding {
            check: check.to_owned(),
            severity,
            confidence: Confidence::Certain,
            board: "main".to_owned(),
            subjects: refs(subjects),
            related: refs(related),
            variant: None,
            state: None,
            message: String::new(),
            facts: Vec::new(),
            fingerprint: format!("{check}:{}", subjects.join("|")),
            explain: String::new(),
            fix: None,
            locations: Vec::new(),
            also: Vec::new(),
            covers: Vec::new(),
            baseline: None,
            input_hash: None,
            waiver: None,
            short_id: String::new(),
            own_severity: None,
            folded_into: None,
        }
    }

    fn waive(f: &mut Finding) {
        f.waiver = Some(FindingWaiver {
            status: WaiverStatus::Applied,
            who: "someone".to_owned(),
            date: Time(0),
            reason: "judged".to_owned(),
            expires: None,
        });
    }

    /// Check, shown severity and the check of the finding each belongs to
    fn folded(findings: &[Finding]) -> Vec<(&str, Severity, Option<&str>)> {
        findings
            .iter()
            .map(|f| {
                let into = f.folded_into.as_ref().map(|r| r.check.as_str());
                (f.check.as_str(), f.severity, into)
            })
            .collect()
    }

    use Severity::{Error, Suggestion, Warning};

    /// A wrong regulator, and an unrelated one that has no headroom either
    fn regulators() -> Vec<Finding> {
        vec![
            finding("RAIL-3", Warning, &["net +2V5", "part U1"], &[]),
            finding("RAIL-9", Error, &["net +3V5", "net +2V5", "part U1"], &[]),
            finding("RAIL-9", Error, &["net +2V5", "net +1V8", "part U2"], &[]),
        ]
    }

    #[test]
    fn the_cause_is_shown_at_the_severity_of_its_consequence() {
        let mut f = regulators();
        fold(&mut f);
        assert_eq!(
            folded(&f),
            [
                ("RAIL-3", Error, None),
                ("RAIL-9", Error, Some("RAIL-3")),
                ("RAIL-9", Error, None)
            ]
        );
        assert_eq!(f[0].own_severity, Some(Warning));
        let once = f.clone();
        fold(&mut f);
        assert_eq!(f, once, "folding again changes nothing");
    }

    #[test]
    fn a_waived_cause_brings_its_consequence_back() {
        let mut f = regulators();
        fold(&mut f);
        waive(&mut f[0]);
        fold(&mut f);
        assert_eq!(folded(&f)[0], ("RAIL-3", Warning, None));
        assert_eq!(folded(&f)[1], ("RAIL-9", Error, None));
    }

    #[test]
    fn a_waived_consequence_stays_folded_and_raises_nothing() {
        let mut f = regulators();
        waive(&mut f[1]);
        fold(&mut f);
        assert_eq!(folded(&f)[0], ("RAIL-3", Warning, None));
        assert_eq!(folded(&f)[1], ("RAIL-9", Error, Some("RAIL-3")));
    }

    /// A line held in reset by a boot pin used as a GPIO, so no host reaches the bootloader
    #[test]
    fn a_chain_folds_into_its_root() {
        let mut f = vec![
            finding("BOOT-6", Error, &["part U1"], &["pin U1.1", "pin U6.26"]),
            finding("IO-13", Warning, &["net /RST", "pin U6.26"], &["pin U1.1"]),
            finding("MUX-4", Suggestion, &["net /RST", "pin U1.1"], &[]),
        ];
        fold(&mut f);
        assert_eq!(
            folded(&f),
            [
                ("BOOT-6", Error, Some("MUX-4")),
                ("IO-13", Warning, Some("MUX-4")),
                ("MUX-4", Error, None)
            ]
        );
        assert_eq!(f[2].own_severity, Some(Suggestion));
        waive(&mut f[2]);
        fold(&mut f);
        assert_eq!(
            folded(&f),
            [
                ("BOOT-6", Error, Some("IO-13")),
                ("IO-13", Error, None),
                ("MUX-4", Suggestion, None)
            ]
        );
    }

    #[test]
    fn every_pin_of_the_consequence_is_the_causes() {
        let mut f = vec![
            finding("SER-5", Error, &["pin U5.6"], &["part U5"]),
            finding("WIRE-8", Warning, &["part U5", "pin U5.6", "pin U5.9"], &[]),
        ];
        fold(&mut f);
        assert_eq!(
            folded(&f)[1],
            ("WIRE-8", Warning, None),
            "U5.9 is another pin left open"
        );
    }

    #[test]
    fn another_board_is_another_cause() {
        let mut f = regulators();
        f[1].board = "other".to_owned();
        fold(&mut f);
        assert!(f.iter().all(|f| f.folded_into.is_none()));
    }

    #[test]
    fn the_pairs_name_registered_checks_and_form_no_cycle() {
        for c in CONSEQUENCES {
            for id in [c.check, c.cause] {
                assert!(crate::check(id).is_some(), "{id} is no registered check");
            }
            assert!(
                !c.every.is_empty() || !c.some.is_empty(),
                "{} follows from {} on nothing in common",
                c.check,
                c.cause
            );
            let mut reached = BTreeSet::from([c.cause]);
            loop {
                let next = CONSEQUENCES.iter().filter(|n| reached.contains(n.check));
                let more: Vec<_> = next.map(|n| n.cause).collect();
                let before = reached.len();
                reached.extend(more);
                if reached.len() == before {
                    break;
                }
            }
            assert!(!reached.contains(c.check), "{} causes itself", c.check);
        }
    }
}

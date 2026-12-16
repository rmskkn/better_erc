//! The note under a text report read by a program (an agent, a CI log), so that every finding gets fixed

use std::io::IsTerminal;

const GUIDANCE: &str = "
Every finding is work to do, whatever its severity: warnings and suggestions too,
and the drawing ones (DRAW, WIRE, NAME) as much as the electrical ones.
Fix its cause in the design (`berc explain ID` says how; `berc place-fields` moves crowded fields).
Waive only what is right as it is, and say in the waiver why it is right.
Do not add a baseline, raise a threshold or turn a check off only to pass.
";

/// Prints the guidance when the report has open findings and stdout is not a terminal
pub(crate) fn print(open_findings: bool) {
    if open_findings && !std::io::stdout().is_terminal() {
        print!("{GUIDANCE}");
    }
}

//! `LAY-24` Fab notes without stackup, impedance targets or IPC-356 netlist

use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::text::{and_list, first_of};
use crate::{Ctx, Finding};
use erc_model::layout::Layout;
use erc_model::system::primary_name;
use erc_model::{NetId, Provenance};
use std::collections::BTreeMap;

pub struct Lay24;

static META: CheckMeta = CheckMeta {
    id: "LAY-24",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Layout, Need::Project("nets.impedance")],
    overlaps: &[],
    params: &[],
};

/// The most net names a message lists for one impedance
const NETS_SHOWN: usize = 4;

/// Whether a text on the board states an impedance of `ohms`: the number, followed by Ω, `ohm` or `R`, or in a text
/// that speaks of impedances
fn states(text: &str, ohms: f64) -> bool {
    let text = text.to_lowercase();
    let about_impedance = text.contains("impedance") || text.contains("ohm");
    let number = |c: char| c.is_ascii_digit() || c == '.';
    let mut rest = text.as_str();
    while let Some(start) = rest.find(|c: char| c.is_ascii_digit()) {
        let found = &rest[start..];
        let end = found.find(|c| !number(c)).unwrap_or(found.len());
        let after = found[end..].trim_start();
        let unit = ["ω", "ohm", "\u{2126}"]
            .iter()
            .any(|u| after.starts_with(u))
            || (after.starts_with('r') && !after[1..].starts_with(char::is_alphanumeric));
        let value = found[..end].trim_end_matches('.').parse::<f64>();
        if value.is_ok_and(|v| (v - ohms).abs() < 0.05) && (unit || about_impedance) {
            return true;
        }
        rest = &found[end..];
    }
    false
}

/// The nets of the board with a stated impedance, by its value in tenths of an ohm
fn targets(cx: &Ctx) -> BTreeMap<u64, Vec<NetId>> {
    let mut out: BTreeMap<u64, Vec<NetId>> = BTreeMap::new();
    for net in (0..cx.board().nets.len()).map(NetId::from_index) {
        if let Some(ohms) = cx.project_net(net).and_then(|facts| facts.impedance) {
            out.entry((ohms * 10.0).round() as u64)
                .or_default()
                .push(net);
        }
    }
    out
}

/// Whether the board file has a stackup with a thickness for each dielectric
fn has_stackup(layout: &Layout) -> bool {
    let mut dielectrics = layout
        .stackup
        .iter()
        .filter(|l| matches!(l.kind.as_str(), "core" | "prepreg"))
        .peekable();
    dielectrics.peek().is_some() && dielectrics.all(|l| l.thickness.is_some())
}

impl Check for Lay24 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A board with nets of a stated impedance: its board file without a stackup, or without a text that states the
    /// impedance
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let Some(layout) = b.layout.as_ref() else {
            return Vec::new();
        };
        let targets = targets(cx);
        if targets.is_empty() {
            return Vec::new();
        }
        let unstated: Vec<(f64, &Vec<NetId>)> = targets
            .iter()
            .map(|(tenths, nets)| (*tenths as f64 / 10.0, nets))
            .filter(|(ohms, _)| {
                !layout
                    .texts
                    .iter()
                    .any(|t| !t.hidden && states(&t.text, *ohms))
            })
            .collect();
        let mut missing: Vec<String> = Vec::new();
        if !has_stackup(layout) {
            missing.push("a stackup with the thickness of each dielectric".to_owned());
        }
        for (ohms, nets) in &unstated {
            let names: Vec<&str> = nets.iter().map(|n| b.net(*n).name.as_str()).collect();
            missing.push(format!(
                "a text with the {ohms} Ω of {}",
                first_of(&names, NETS_SHOWN)
            ));
        }
        if missing.is_empty() {
            return Vec::new();
        }
        let mut f = cx
            .finding(&META)
            .subject(erc_model::Subject::Board(cx.board_id))
            .related_nets(targets.values().flatten().copied())
            .message(format!(
                "the board has lines of a stated impedance, and its board file lacks {}: the manufacturer builds its own stack and does not tune the widths",
                and_list(&missing)
            ))
            .fact(
                "board file",
                "stackup and texts",
                Provenance::Board {
                    file: layout.file.clone(),
                },
            );
        for (tenths, nets) in &targets {
            let Some(first) = nets.first() else {
                continue;
            };
            let name = &b.net(*first).name;
            f = f.fact(
                format!("impedance of {name}"),
                format!("{} Ω", *tenths as f64 / 10.0),
                Provenance::ProjectFile {
                    file: cx.config().file.clone().unwrap_or_default(),
                    key: format!("nets.{}.impedance", toml_key(primary_name(name))),
                },
            );
        }
        vec![
            f.fix("fill in the stackup under Board Setup, place it and an impedance table on the board, and send an IPC-D-356 netlist with the Gerbers")
                .candidate()
                .build(),
        ]
    }
}

inventory::submit!(Registered(&Lay24));

#[cfg(test)]
mod tests {
    use super::{Lay24, states};
    use crate::testing::fingerprints;

    #[test]
    fn boards_that_do_not_say_their_impedance() {
        let bare = fingerprints(&Lay24, "lay-24_no_stackup");
        assert_eq!(bare, ["LAY-24:board lay-24_no_stackup"], "{bare:?}");
        let stated = fingerprints(&Lay24, "lay-24_stackup_stated");
        assert!(stated.is_empty(), "{stated:?}");
    }

    #[test]
    fn texts_that_state_an_impedance() {
        for text in [
            "USB: 90 Ω differential",
            "90R diff",
            "Impedance: L1 0.2 mm, 90 ±10 %",
            "90 Ohm, L1",
        ] {
            assert!(states(text, 90.0), "{text}");
        }
        for text in ["Rev 90", "190 Ω", "90.5 Ω", "90 rpm", "100 Ω pair"] {
            assert!(!states(text, 90.0), "{text}");
        }
    }
}

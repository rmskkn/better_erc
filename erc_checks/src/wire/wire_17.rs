//! `WIRE-17` ERC or DRC rules silenced in the project file

use crate::meta::*;
use crate::{Ctx, Finding, Location};
use erc_model::{Param as Setting, Provenance, Subject};
use std::collections::BTreeMap;

pub struct Wire17;

static META: CheckMeta = CheckMeta {
    id: "WIRE-17",
    category: "WIRE",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::EcadProject],
    overlaps: &[],
    params: &[],
};

/// The ERC rules KiCad 8 to 10 report by default, by their key in the project file. A rule that one of these versions
/// ignores by default is left out, and so are the rules KiCad's better_erc integration turns off because a check
/// here covers them: undriven power pins (RAIL-5), similar names (WIRE-2), ground pins (WIRE-14), annotation
/// (NAME-12) and one-pin labels (WIRE-1). Sources: `eeschema/erc/erc_settings.cpp` and `erc_item.cpp`.
const ERC_RULES: &[&str] = &[
    "bus_definition_conflict",
    "bus_entry_needed",
    "bus_label_syntax",
    "bus_to_bus_conflict",
    "bus_to_net_conflict",
    "conflicting_netclasses",
    "different_unit_footprint",
    "different_unit_net",
    "duplicate_pins",
    "duplicate_sheet_names",
    "endpoint_off_grid",
    "extra_units",
    "field_name_whitespace",
    "footprint_link_issues",
    "global_label_dangling",
    "hier_label_mismatch",
    "label_dangling",
    "label_multiple_wires",
    "lib_symbol_issues",
    "lib_symbol_mismatch",
    "missing_bidi_pin",
    "missing_input_pin",
    "missing_power_pin",
    "missing_unit",
    "multiple_net_names",
    "net_not_bus_member",
    "no_connect_connected",
    "no_connect_dangling",
    "pin_not_connected",
    "pin_not_driven",
    "pin_to_pin",
    "same_local_global_label",
    "same_local_global_power",
    "stacked_pin_name",
    "unconnected_wire_endpoint",
    "undefined_netclass",
    "unit_value_mismatch",
    "unresolved_variable",
    "wire_dangling",
];

/// The DRC rules KiCad 8 to 10 report by default, as [`ERC_RULES`]. Sources: `pcbnew/board_design_settings.cpp` and
/// `pcbnew/drc/drc_item.cpp`.
const DRC_RULES: &[&str] = &[
    "annular_width",
    "assertion_failure",
    "clearance",
    "connection_width",
    "copper_edge_clearance",
    "copper_sliver",
    "courtyards_overlap",
    "creepage",
    "diff_pair_gap_out_of_range",
    "diff_pair_uncoupled_length_too_long",
    "drill_out_of_range",
    "duplicate_footprints",
    "extra_footprint",
    "footprint",
    "footprint_symbol_field_mismatch",
    "footprint_symbol_mismatch",
    "hole_clearance",
    "hole_near_hole",
    "hole_to_hole",
    "holes_co_located",
    "invalid_outline",
    "isolated_copper",
    "item_on_disabled_layer",
    "items_not_allowed",
    "length_out_of_range",
    "lib_footprint_issues",
    "lib_footprint_mismatch",
    "malformed_courtyard",
    "microvia_drill_out_of_range",
    "mirrored_text_on_front_layer",
    "missing_footprint",
    "missing_tuning_profile",
    "net_conflict",
    "nonmirrored_text_on_back_layer",
    "padstack",
    "padstack_invalid",
    "shorting_items",
    "silk_edge_clearance",
    "silk_over_copper",
    "silk_overlap",
    "skew_out_of_range",
    "solder_mask_bridge",
    "starved_thermal",
    "text_height",
    "text_on_edge_cuts",
    "text_thickness",
    "through_hole_pad_without_hole",
    "too_many_vias",
    "track_angle",
    "track_dangling",
    "track_on_post_machined_layer",
    "track_segment_length",
    "track_width",
    "tracks_crossing",
    "unconnected_items",
    "unresolved_variable",
    "via_dangling",
    "via_diameter",
    "zones_intersect",
];

/// One of KiCad's two rule checkers with what the project file says about it
struct Checker<'a> {
    name: &'static str,
    rules: &'static [&'static str],
    severities: &'a [Setting],
    exclusions: &'a [Setting],
}

/// Where a setting stands: the project file it was read from
fn location(source: &Provenance, what: &str) -> Option<Location> {
    let Provenance::KicadProject { file } = source else {
        return None;
    };
    Some(Location {
        file: file.clone(),
        what: what.to_owned(),
        line: None,
        at: None,
        related: None,
    })
}

/// The rules of a checker set to `ignore`, in one finding that names them
fn silenced(cx: &Ctx, checker: &Checker) -> Option<Finding> {
    let board = Subject::Board(cx.board_id);
    let item = format!("{} severities", checker.name);
    let mut f = cx.finding(&META).subject(board).item(board, item.clone());
    let mut rules = Vec::new();
    for setting in checker.severities {
        let rule = setting.key.as_str();
        let Some(severity) = setting.value.resolve() else {
            continue;
        };
        if severity.value != "ignore" || !checker.rules.contains(&rule) {
            continue;
        }
        if rules.is_empty()
            && let Some(l) = location(&severity.source, &item)
        {
            f = f.location(l);
        }
        // A waiver of the list goes stale when a rule joins or leaves it
        f = f
            .fact(
                format!("{} rule {rule}", checker.name),
                &severity.value,
                severity.source.clone(),
            )
            .input(format!("{} rule", checker.name), rule);
        rules.push(format!("`{rule}`"));
    }
    if rules.is_empty() {
        return None;
    }
    Some(
        f.message(format!(
            "{} rules set to ignore for the whole project: {}. KiCad reports none of their violations, now or after \
             a later edit",
            checker.name,
            crate::text::and_list(&rules)
        ))
        .fix("restore the severity, and exclude the cases that are right as they are, each with a comment")
        .build(),
    )
}

/// The exclusions of a checker that carry no comment, in one finding that counts them by rule
fn unexplained(cx: &Ctx, checker: &Checker) -> Option<Finding> {
    let bare: Vec<&Setting> = checker
        .exclusions
        .iter()
        .filter(|e| {
            e.value
                .get()
                .is_none_or(|comment| comment.trim().is_empty())
        })
        .collect();
    let first = bare.first()?;
    // KiCad writes an exclusion as the rule, the position and the two items, separated by bars
    let mut by_rule: BTreeMap<&str, usize> = BTreeMap::new();
    for e in &bare {
        let rule = e.key.split('|').next().unwrap_or(&e.key);
        *by_rule.entry(rule).or_default() += 1;
    }
    let counts: Vec<String> = by_rule
        .iter()
        .map(|(rule, n)| format!("{n} of `{rule}`"))
        .collect();
    let board = Subject::Board(cx.board_id);
    let item = format!("{} exclusions", checker.name);
    let mut f = cx.finding(&META).subject(board).item(board, item.clone());
    if let Some(l) = first
        .value
        .resolve()
        .and_then(|v| location(&v.source, &item))
    {
        f = f.location(l);
    }
    // A waiver of the list goes stale when an exclusion joins or leaves it
    for e in &bare {
        f = f.input(format!("{} exclusion", checker.name), &e.key);
    }
    Some(
        f.message(format!(
            "{} violations excluded without a comment that says why: {}",
            checker.name,
            crate::text::and_list(&counts)
        ))
        .fix(
            "give each exclusion a comment in KiCad, or fix the violation and remove the exclusion",
        )
        .build(),
    )
}

impl Check for Wire17 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The project file's rule severities and exclusions. A rule lowered to a warning is still reported and stays
    /// quiet, and so does a rule this check does not know.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let s = &cx.board().settings;
        let checkers = [
            Checker {
                name: "ERC",
                rules: ERC_RULES,
                severities: &s.erc_severities,
                exclusions: &s.erc_exclusions,
            },
            Checker {
                name: "DRC",
                rules: DRC_RULES,
                severities: &s.drc_severities,
                exclusions: &s.drc_exclusions,
            },
        ];
        checkers
            .iter()
            .flat_map(|c| silenced(cx, c).into_iter().chain(unexplained(cx, c)))
            .collect()
    }
}

inventory::submit!(Registered(&Wire17));

#[cfg(test)]
mod tests {
    #[test]
    fn silenced_rules() {
        // Quiet: a rule KiCad ignores by default (`four_way_junction`), one lowered to a warning
        // (`courtyards_overlap`), one a check here covers (`similar_labels`) and an exclusion with its reason
        assert_eq!(
            crate::testing::fingerprints(&super::Wire17, "wire-17_silenced_rules"),
            [
                "WIRE-17:board wire-17_silenced_rules|item DRC exclusions",
                "WIRE-17:board wire-17_silenced_rules|item DRC severities",
                "WIRE-17:board wire-17_silenced_rules|item ERC severities",
            ]
        );
    }
}

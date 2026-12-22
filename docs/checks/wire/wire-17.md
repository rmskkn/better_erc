# `WIRE-17` ERC or DRC rules silenced in the project file

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3 |

**Data it needs:** KiCad project.

<!-- berc:facts-end -->

**Looks at.** The KiCad project file (`.kicad_pro`): the severities of the ERC and DRC rules, and the exclusions.

**What it catches.** ERC and DRC rules set to "ignore" that KiCad reports by default, one finding per checker that names them, and ERC and DRC exclusions that carry no comment, counted by rule.

**Why it matters.** Silencing a rule is sometimes right (a library that has no power-flag habit), but it applies to the whole project and to every later edit: a rule ignored once for one false positive hides every true positive after it. A review should know which nets were never checked.

**Example.** `pin_not_connected` set to ignore in `.kicad_pro` to quiet a connector with many unused pins: the next revision adds an MCU whose VDDA is left open, and KiCad says nothing.

**How to check.** Read the rule severities and exclusions from the project file (`berc textconv` already prints them per section) and report the rules set to "ignore" that KiCad 8, 9 and 10 all report by default. A rule lowered to a warning is still in KiCad's report and is not listed. Neither are the rules that KiCad's better_erc integration turns off because checks here cover them: undriven power pins ([`RAIL-5`](../rail/rail-5.md)), similar names ([`WIRE-2`](wire-2.md)), ground pins ([`WIRE-14`](wire-14.md)), annotation ([`NAME-12`](../name/name-12.md)) and labels on one pin ([`WIRE-1`](wire-1.md)).

**Fix.** Restore the default severity and waive the individual case with an exclusion that names the item, with a comment that says why ("Exclude with comment" in KiCad).

**References.** KiCad section "ERC violation severity and pin conflicts map"; KiCad source `eeschema/erc/erc_settings.cpp` (the `erc` object of `.kicad_pro`: `rule_severities`, `erc_exclusions`, `pin_map`); Altium ERC "Suppressing ERC Violations".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only WIRE-17` reports on it.

### `wire-17_silenced_rules`

<div class="berc-sheet" markdown>
![The test schematic wire-17_silenced_rules](../../assets/schematics/wire-17_silenced_rules.svg#only-light){ width="143" }
![The test schematic wire-17_silenced_rules](../../assets/schematics/wire-17_silenced_rules-dark.svg#only-dark){ width="143" }
</div>

```text
  suggestion WIRE-17 #bvw   DRC violations excluded without a comment that says why: 2 of `silk_overlap`
                            board wire-17_silenced_rules, item DRC exclusions
                            fix: give each exclusion a comment in KiCad, or fix the violation and remove the exclusion
                            input in1:32a7f2399b81dd1c
  suggestion WIRE-17 #z9e   DRC rules set to ignore for the whole project: `solder_mask_bridge`. KiCad reports none of their violations, now or after a later edit
                            board wire-17_silenced_rules, item DRC severities
                            DRC rule solder_mask_bridge = ignore (pro wire-17_silenced_rules.kicad_pro)
                            fix: restore the severity, and exclude the cases that are right as they are, each with a comment
                            input in1:ca69f946a317878c
  suggestion WIRE-17 #rkt   ERC rules set to ignore for the whole project: `pin_not_connected`. KiCad reports none of their violations, now or after a later edit
                            board wire-17_silenced_rules, item ERC severities
                            ERC rule pin_not_connected = ignore (pro wire-17_silenced_rules.kicad_pro)
                            fix: restore the severity, and exclude the cases that are right as they are, each with a comment
                            input in1:68ff174b0e30316b
```

<!-- berc:generated-end -->

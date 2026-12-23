# `HS-4` Differential pair asymmetry

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, part classes, values, rails.

<!-- berc:facts-end -->

**Looks at.** Pair membership (net or pin names), parts on each line.

**What it catches.** A differential pair whose two lines do not carry the same parts: a TVS, test point, stub, pull resistor or filter cap on one line only, series parts of different value or package, or two different ESD parts on P and N.

**Why it matters.** A differential receiver only rejects what both lines see alike. A part on one line converts part of the differential signal into common mode and back: the eye closes, the pair radiates (EMI fails) and picks up noise it would otherwise reject. Even matched parts are chosen in pairs for this reason: ESD arrays specify the capacitance difference between channels (0.03 pF typical for the TPD2E2U06).

**Example.** A USB 2.0 pair with a single-line TPD1E10B06 (12 pF) on D+ only, because the symbol for D- was forgotten: D+ is slowed and loaded, D- is not, and the high-speed eye fails while full speed still works.

**How to check.** Pair the nets by name (`_P`/`_N`, `+`/`-`, `DP`/`DM`) or by pin role, then compare the multiset of parts (class, value, footprint) attached to each line. A series chain of two-pin parts that starts on one line and ends on the other (a solder jumper and a 120 Ω termination) sits across the pair and counts on neither line. Whitelist the deliberate asymmetries: the D+ pull-up of a full-speed USB device (`HS-6`), the DP AUX pull-up and pull-down pair (`HS-14`), RS-485 fail-safe bias.

**Fix.** Mirror the part on the other line, or use a two-channel part (array, dual resistor) that treats both lines alike; keep test points as a pair or off the pair entirely.

**References.** SPRAAR7 §3.3 (symmetry in the differential pairs); SLLA414 §4.3; Bogatin, chapter "Differential Pairs and Differential Impedance"; TI *TPD2E2U06 datasheet*, SLLSEG9C, electrical characteristics (ΔCIO-TO-GND), [ti.com/lit/ds/symlink/tpd2e2u06](https://www.ti.com/lit/ds/symlink/tpd2e2u06.pdf).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only HS-4` reports on it.

### `hs-4_pair_asymmetry`

<div class="berc-sheet" markdown>
![The test schematic hs-4_pair_asymmetry](../../assets/schematics/hs-4_pair_asymmetry.svg#only-light){ width="2887" }
![The test schematic hs-4_pair_asymmetry](../../assets/schematics/hs-4_pair_asymmetry-dark.svg#only-dark){ width="2887" }
</div>

```text
  warning    HS-4 #qz8      differential pair /CAN3_H / /CAN3_L is not symmetric: R6 only on /CAN3_H: part of the differential signal turns into common mode
                            net /CAN3_H, net /CAN3_L, part R6
                            fix: mirror the part on the other line, or a two-channel part (array, dual resistor) that treats both lines alike; test points as a pair or off the pair
  warning    HS-4 #c60      differential pair /LVDS_P / /LVDS_N is not symmetric: TP1 only on /LVDS_P: part of the differential signal turns into common mode
                            net /LVDS_N, net /LVDS_P, part TP1
                            fix: mirror the part on the other line, or a two-channel part (array, dual resistor) that treats both lines alike; test points as a pair or off the pair
  warning    HS-4 #5wf      differential pair /USB_DP / /USB_DM is not symmetric: D1 only on /USB_DP: part of the differential signal turns into common mode
                            net /USB_DM, net /USB_DP, part D1
                            fix: mirror the part on the other line, or a two-channel part (array, dual resistor) that treats both lines alike; test points as a pair or off the pair
```

HS-4 also fires on the test schematics of other checks: `conn-9_two_way_on_logic`, `hs-15_mipi_lane_parts`, `hs-6_usb_pull_up`, `io-8_fet_switched_pull`, `lvl-3_dead_weight_translators`, `name-1_inverted_signal_styles`, `pas-15_capacitors_that_reverse`, `rf-3_dc_blocks`, `ser-25_termination_without_power`, `ser-3_can_termination_switch`, `short-12_pair_halves_tied`, `test-3_harness_pins`.

<!-- berc:generated-end -->

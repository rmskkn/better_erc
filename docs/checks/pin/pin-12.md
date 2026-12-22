# `PIN-12` Two power sources on one net without ORing

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** Batteries, barrel jacks, terminal blocks and USB ports that bring power in, and the fuses, ferrites, inductors, resistors up to 100 Ω and diodes that join them.

**What it catches.** A net fed from two sources (a battery and an adapter, a barrel jack and a terminal block) that are joined directly, without ORing diodes, an ideal-diode controller, a power multiplexer or a switch; and a battery that another source charges through a plain diode.

**Why it matters.** Two sources tied together are never at exactly the same voltage: the higher one drives current into the lower. USB VBUS pushed into a battery charges it with no control; one supply pushed into another's output drives it backwards; a host's VBUS pushed into a second host's port is a USB compliance failure and can damage either.

**Example.** B153A runs from either of two VBUS (receptacle and plug) and does it right: `+VIN_SUM` is `+V1` through D801 or `+V2` through D802, both 1N5819W Schottkys, so neither port ever feeds the other. Drop the diodes and the computer's VBUS is wired straight to the device under test's VBUS.

**How to check.** A power input is a battery, a barrel jack or a USB port (a Type-A receptacle left out) that no supply on the board feeds, or any other connector whose rail leads to a converter and that nothing on the board feeds. A rail that another board regulates, a second connector further along the same input, and the AC inputs of a diode bridge do not count. Follow from each source to the others. A diode passes one way only; a transistor, switch or jumper on the way counts as the control that is needed. Two sources that reach each other are a finding. So is a battery that another source reaches through a diode, as nothing limits its charge. Left out: two batteries (cells in parallel), two terminal blocks (one passes the supply on), and headers, which may be outputs. A USB port joined directly to another supply is `BKF-11`'s, and two regulator outputs are `RAIL-18`'s.

**Fix.** Schottky diodes for small currents (as on B153A), an ideal-diode controller (LM74700-Q1, LM5050) or a power-mux IC where the drop matters, a charger with power path for battery plus external supply (`BAT-3`).

**References.** SLVAE57 §3 (ORing power supplies), §8 (ORing with ideal-diode controllers); LM74700-Q1 §10.2 (OR-ing application configuration); `RAIL-18` for two regulator outputs.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-12` reports on it.

### `pin-12_joined_sources`

<div class="berc-sheet" markdown>
![The test schematic pin-12_joined_sources](../../assets/schematics/pin-12_joined_sources.svg#only-light){ width="2203" }
![The test schematic pin-12_joined_sources](../../assets/schematics/pin-12_joined_sources-dark.svg#only-dark){ width="2203" }
</div>

```text
  error      PIN-12 #ntn    J1 (+12V_A) and J2 (+12V_A) are joined with no diode or switch between them: with both connected, the higher one drives current into the lower
                            net +12V_A, part J1, part J2
                            fix: a Schottky diode in series with each source, an ideal-diode controller or a power multiplexer; a charger with a power path for a battery beside an external supply
  error      PIN-12 #fh9    J4 (+5V_USB) drives current into battery BT2 (+VBAT_C) through D1: nothing controls the charge
                            net +5V_USB, net +VBAT_C, part BT2, part J4
                            related: part D1
                            fix: a Schottky diode in series with each source, an ideal-diode controller or a power multiplexer; a charger with a power path for a battery beside an external supply
  error      PIN-12 #pa9    BT1 (+VBAT_B) and J3 (+9V_B) are joined with no diode or switch between them: with both connected, the higher one drives current into the lower
                            net +9V_B, net +VBAT_B, part BT1, part J3
                            related: part F1
                            fix: a Schottky diode in series with each source, an ideal-diode controller or a power multiplexer; a charger with a power path for a battery beside an external supply
```

<!-- berc:generated-end -->

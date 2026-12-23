# `DBG-9` Suggest DNM 0R bypasses on power switches

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on `NET-5` |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** Load switches and MOSFETs between two rails (`NET-5`), the ICs that take their supply from the switched rail, everything that drives the enable or gate, and the footprints across the switch, fitted or not.

**What it catches.** A switch with no footprint across it, where ICs on the board have no other supply and only firmware turns the switch on. A switch is not reported when a pull holds it on from power-up, when a test point, button, jumper or connector on the enable turns it on by hand, when the switched rail has a second source or a connector, or when it only feeds something outside the board.

**Why it matters.** Power switches are where bring-up gets stuck: the control signal comes from firmware that does not run yet, the part trips on inrush, or its current limit is set wrong (`RAIL-6`). A bypass footprint lets the downstream circuit be brought up while the switch is debugged, and keeps a board usable when the switch was the mistake.

**Example.** A radio runs from a 3.3 V rail behind a load switch, and a GPIO of the MCU drives the enable, with a pull-down. Until the firmware sets that GPIO, the radio has no supply and its rail cannot be tested. An unfitted 0 Ω resistor from the 3.3 V rail to the switched one gives it power with a soldering iron.

**How to check.** Follow the enable or gate back through resistors, driver transistors and buffers. If it ends at GPIOs of a controller or an I/O expander alone, look for a resistor, jumper, fuse or header that connects the same two rails, unfitted ones included.

**Fix.** A DNM 0 Ω (sized for the current, 0805 or larger) or a solder jumper across the switch. A test point on the enable line also lets the rail be turned on by hand, but does not help when the switch itself is at fault.

**References.** The switch's datasheet (current limit and turn-on slew).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-9` reports on it.

### `dbg-9_switch_bypass`

<div class="berc-sheet" markdown>
![The test schematic dbg-9_switch_bypass](../../assets/schematics/dbg-9_switch_bypass.svg#only-light){ width="2666" }
![The test schematic dbg-9_switch_bypass](../../assets/schematics/dbg-9_switch_bypass-dark.svg#only-dark){ width="2666" }
</div>

```text
  suggestion DBG-9 #2xk     U4 on +5V_SENS has no supply until the firmware behind U1.4 (PA1) turns Q1 on, and no footprint bypasses Q1
                            part Q1
                            related: net +5V, net +5V_SENS, part U4, pin U1.4
                            fix: an unfitted 0 Ω resistor sized for the current, or a solder jumper, from +5V to +5V_SENS; a test point on the enable helps too
  suggestion DBG-9 #xps     U15 on /VDD_EXP has no supply until the firmware behind U13.5 (P0) turns U14 on, and no footprint bypasses U14
                            part U14
                            related: net +3V3, net /VDD_EXP, part U15, pin U13.5
                            fix: an unfitted 0 Ω resistor sized for the current, or a solder jumper, from +3V3 to /VDD_EXP; a test point on the enable helps too
  suggestion DBG-9 #8w1     U3 on +3V3_RF has no supply until the firmware behind U1.3 (PA0) turns U2 on, and no footprint bypasses U2
                            part U2
                            related: net +3V3, net +3V3_RF, part U3, pin U1.3
                            fix: an unfitted 0 Ω resistor sized for the current, or a solder jumper, from +3V3 to +3V3_RF; a test point on the enable helps too
```

DBG-9 also fires on the test schematics of other checks: `dbg-20_stuck_bus`, `drv-13_switched_ground`, `lvl-13_output_enables`, `rate-5_mosfet_heat`, `seq-9_switched_supplies`.

<!-- berc:generated-end -->

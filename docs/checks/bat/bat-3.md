# `BAT-3` Charger without power path while the system load sits on the battery

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** Battery chargers without a system output, and the regulators, MCUs and FPGAs that take their supply from the net the charger charges.

**What it catches.** A linear or switching charger without power path whose battery pin also feeds the system load directly, so charge current and load current share the same pin.

**What it leaves out.** A charger with a system pin (`SYS`, `PMID`) or with an output beside its battery pin (`OUT` and `BAT`). A load behind a transistor, a switch, a diode or a load switch, which may be off while the charger works. A regulator whose enable something other than the battery holds. A fuel gauge, a divider and a connector are no loads. The load current is not compared with the termination current.

**Why it matters.** The charger ends the charge when its current falls below the termination threshold. With the load on the battery it measures charge plus load current, which never falls that low: the cell is held at 4.2 V indefinitely (shorter life), or the charger terminates, the load pulls the cell down, and it starts again in a loop. The safety timer may also expire on a cell that was never full.

**Example.** An MCP73831 with the MCU's LDO on its VBAT pin, the MCU drawing 30 mA while the charger's termination is set at a few tens of milliamperes: the charge never terminates. Microchip's AN1149 recommends a PMOS and diode that move the load to the input while it is present; a BQ24075 with power path does it internally.

**How to check.** Take the net on the charger's battery pin, with the nets that fuses, ferrites and resistors up to 100 Ω join to it. Flag the charger when a regulator that is always on takes its power there (no enable, or an enable that the battery itself pulls up), or when an MCU or FPGA does.

**Fix.** A charger with power path (BQ2407x class), a load-sharing PMOS and Schottky (AN1149), or a charger without automatic termination for designs that accept the trade-off.

**References.** AN1149 "Connecting the system load to the battery" (the charge may never end); SLUA376 §3 (design considerations of a load on the battery); BQ2407x §9.3.4 (dynamic power path management).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BAT-3` reports on it.

### `bat-3_load_on_battery`

<div class="berc-sheet" markdown>
![The test schematic bat-3_load_on_battery](../../assets/schematics/bat-3_load_on_battery.svg#only-light){ width="2718" }
![The test schematic bat-3_load_on_battery](../../assets/schematics/bat-3_load_on_battery-dark.svg#only-dark){ width="2718" }
</div>

```text
  warning    BAT-3 #xbs     U2 runs from /BAT_A, which U1 charges without a power path: U1 measures the load with the charge current and may never end the charge
                            net /BAT_A, part U1
                            related: part U2
                            fix: a charger with a power path, or a PMOS and a Schottky diode that move the load to the input supply while it is present
                            input in1:826e69740e6b884b
  warning    BAT-3 #51w     U4 and U5 run from /BAT_B, which U3 charges without a power path: U3 measures the load with the charge current and may never end the charge
                            net /BAT_B, part U3
                            related: part U4, part U5
                            fix: a charger with a power path, or a PMOS and a Schottky diode that move the load to the input supply while it is present
                            input in1:b895f58c28b6de78
```

BAT-3 also fires on the test schematics of other checks: `bat-6_low_lockout`.

<!-- berc:generated-end -->

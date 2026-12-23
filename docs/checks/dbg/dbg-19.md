# `DBG-19` Debug header VTref not wired straight to the target rail; a header VCC pin that back-powers the board

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on `NET-5`, `NET-7` |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** Each connector that carries both debug lines (SWDIO and SWCLK, or TMS and TCK) of an MCU, SoC or FPGA, directly or behind one series part; its other pins; the supply pins of that part and the voltages of the rails. USB connectors with debug lines on spare contacts are left out.

**What it catches.** Two faults on the header's supply pins: VTref connected through a series resistor above 100 Ω, or not at all, or to another rail than the debugged part's IO rail; and a header supply pin that the probe can drive into the board's rail.

**Why it matters.** The probe uses VTref to see whether the target has power and to set its own output level and input thresholds. SEGGER says it must not have a series resistor. The input draws little current, so a small one shifts the level by little and is accepted; with a large one the probe sees a sagging or wrong level. Unconnected, many probes refuse to connect or drive at their default level. A probe with a supply output (J-Link pin 19 gives 5 V, up to 300 mA) or a header pin wired to the board's main rail can power the board from the probe: half of it comes up, parts on other rails are back-powered through their IOs (`BKF-2`), and the bug hunt starts on a board in a state it never sees in use.

**Example.** A board with a 1.8 V MCU and VTref on the 3.3 V rail: the probe drives 3.3 V into 1.8 V pins. Another with VTref through 1 kΩ "for protection": the probe reads a voltage that sags under its own sense current.

**How to check.** A header pin must be on a net of the target's supply pins, or joined to one by a ferrite, an inductor, a fuse, a jumper or a resistor of up to 100 Ω (`series_resistor_min`). Reported: a pin that a larger resistor, up to 4.7 kΩ (`series_resistor_max`), alone feeds from a rail; a header whose only rails differ from every supply of the target, all voltages known; and no supply pin at all. The last two are reported only on a header that carries nothing but the debug port, reset, boot, trace, console and power, since a net the analysis cannot place may be a supply. With VTref in order, a pin of such a header straight on another rail is reported when a converter on the board makes that rail or another connector brings it in: a rail that only the header feeds is a supply from the probe by design. Which of several supplies the debug pins use is not checked. The three limits are chosen values: 100 Ω is a common protection resistor, 4.7 kΩ is the usual pull-up, and 5 % is the usual tolerance of a supply.

**Fix.** VTref straight to the target's IO rail, or through 100 Ω at most; leave the probe's supply pin unconnected unless the board is meant to be powered from the probe, and then feed it in through a diode or switch.

**References.** [SEGGER J-Link interface description](https://www.segger.com/products/debug-probes/j-link/technology/interface-description/) (VTref: "must not have a series resistor"); [SEGGER 20-pin connector](https://kb.segger.com/20-pin_J-Link_Connector) (pin 19 5V-Target supply, 300 mA); catalogue `BKF-2`, `CONN-15`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DBG-19"]`, or for one run with `--set DBG-19.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DBG-19.series_resistor_min` | 100 Ω | a resistor in series with VTref up to this value is accepted: the probe's sense current drops next to nothing over it |
| `DBG-19.series_resistor_max` | 4700 Ω | the largest resistor from a rail to a header pin that counts as in series with VTref; a larger one is a pull-up |
| `DBG-19.voltage_tolerance` | 0.05 | how far the rail on VTref may be from the target's supply, as a fraction of the supply |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-19` reports on it.

### `dbg-19_target_voltage`

<div class="berc-sheet" markdown>
![The test schematic dbg-19_target_voltage](../../assets/schematics/dbg-19_target_voltage.svg#only-light){ width="2641" }
![The test schematic dbg-19_target_voltage](../../assets/schematics/dbg-19_target_voltage-dark.svg#only-dark){ width="2641" }
</div>

```text
  warning    DBG-19 #g5c    debug header J1 has VTref (J1.1) on /+3V3 through R1 (1 kΩ): the probe's sense current shifts the level it reads
                            part J1, part U1, pin J1.1
                            related: net /+3V3, part R1
                            fix: VTref straight on the target's supply, or through 100 Ω at most
  warning    DBG-19 #kh9    debug header J2 has VTref (J2.1) on /+3V3, which is no supply of U2: the probe drives its lines at that level
                            part J2, part U2, pin J2.1
                            related: net /+1V8, net /+3V3
                            /+1V8 voltage = 1.8 V (derived voltage from the net name)
                            /+3V3 voltage = 3.3 V (derived voltage from the net name)
                            fix: VTref on the supply of the target's debug pins
                            input in1:68db595bed2be683
  warning    DBG-19 #t3z    debug header J3 has no pin on a supply of U3: the probe gets no VTref to see the target's power and level
                            part J3, part U3
                            fix: VTref (pin 1 of the ARM connectors) straight on the target's supply
  warning    DBG-19 #fk6    debug header J4 has J4.6 on /+5V: a probe that gives power there feeds /+5V against the board's own source
                            part J4, pin J4.6
                            related: net /+5V
                            fix: leave the probe's supply pin open; a board powered from the probe takes it through a diode or a load switch
```

DBG-19 also fires on the test schematics of other checks: `bkf-9_driven_while_off`, `conn-18_supply_next_to_ground`, `i2c-7_segments`.

<!-- berc:generated-end -->

# `DEC-13` Datasheet-specified bias or set resistors missing, off value, or too loose

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data. **Folds in:** [`DEC-5`](dec-5.md).

<!-- berc:facts-end -->

**Looks at.** The resistors the part data requires at pins such as RBIAS, ILIM and RREF, with their value and tolerance, and the resistors on the board from the pin to ground or the pin the entry names, also several in parallel or in series. A part without an entry in the part data is not checked.

**Split.** Five checks read the parts a datasheet requires at a pin, and each requirement belongs to one of them: bootstrap capacitors to `RAIL-10`; capacitors and resistors at soft-start, compensation and timing pins to `RAIL-16`; VCAP capacitors of an MCU to `DEC-3`; other capacitors to `DEC-5`; other resistors to `DEC-13`.

**What it catches.** A pin that must carry a set resistor with no resistor, a value outside the datasheet's range (or more than `value_deviation_max`, 1 %, from its typical value where it gives no range), or a looser tolerance than the datasheet asks. Nothing is reported when a connector or an active part on the net may set the pin.

**Why it matters.** These resistors set internal currents: a USB PHY's transceiver bias, an Ethernet PHY's output amplitude, a DDR ZQ calibration (240 Ω 1 %), a charger's current. Off value means out-of-spec eye diagrams, wrong termination after calibration, or the wrong charge current, and the board works on the bench and fails compliance. A 5 % jellybean of the right value passes a value check and still misses the spec.

**Example.** The DP83848 asks for 4.87 kΩ 1 % from RBIAS to ground. A 4.87 kΩ 5 % resistor has the right value and is flagged for its tolerance; 10 kΩ there is flagged for its value.

**How to check.** The required value from the part data against the resistor at the pin. The tolerance asked is the spread of the entry's limits around its typical value; the fitted one comes from the parts snapshot, else the `Tolerance` field, else the value text. An unknown tolerance is not reported. Without a range in the datasheet, `value_deviation_max` (1 %) applies: a chosen value, the tolerance of a common precision resistor.

**Fix.** The exact value and tolerance (1 % or better), placed next to the pin with nothing else on the net.

**References.** DP83848-EP SLLSEC6E pin description (RBIAS, 4.87 kΩ 1 %); DS00001692C Table 3-2 (RBIAS 12.0 kΩ ±1 %).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DEC-13"]`, or for one run with `--set DEC-13.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DEC-13.value_deviation_max` | 0.01 | how far the resistor may be from the datasheet's typical value where the datasheet gives no range, as a fraction |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DEC-13` reports on it.

### `dec-13_set_resistors`

<div class="berc-sheet" markdown>
![The test schematic dec-13_set_resistors](../../assets/schematics/dec-13_set_resistors.svg#only-light){ width="3703" }
![The test schematic dec-13_set_resistors](../../assets/schematics/dec-13_set_resistors-dark.svg#only-dark){ width="3703" }
</div>

```text
  warning    DEC-13 #zh7    R2 at U2.24 (RBIAS): 10 kΩ; the datasheet asks for a resistor of 8.06 kΩ to ground
                            part R2, pin U2.24
                            required at RBIAS = a resistor of 8.06 kΩ to ground (USB3315-2.1 table 2.1 p. 11, 1 %) (partdb builtin:microchip/usb3315.toml USB3315)
                            R2 = 10 kΩ (sch dec-13_set_resistors.kicad_sch)
                            fix: the resistor the datasheet gives for this pin, next to it
                            input in1:465d49883c7803e6
  warning    DEC-13 #8gz    R4 at U4.24 (RBIAS) is ±5 %; the datasheet asks for ±1 %
                            part R4, pin U4.24
                            required at RBIAS = a resistor of 4.87 kΩ to ground (SLLSEC6E p. 11, 1 %) (partdb builtin:ti/dp83848-ep.toml DP83848-EP)
                            R4 = 4.87 kΩ (sch dec-13_set_resistors.kicad_sch)
                            R4 tolerance = ±5 % (sch dec-13_set_resistors.kicad_sch)
                            fix: a resistor of the same value with the datasheet's tolerance or a tighter one
                            input in1:91c05943177edac8
  warning    DEC-13 #ysh    R7 at U8.5 (ILIM): 1 MΩ; the datasheet asks for a resistor of 10 kΩ to 210 kΩ to ground
                            part R7, pin U8.5
                            required at ILIM = a resistor of 10 kΩ to 210 kΩ to ground (DS41186 p. 4) (partdb builtin:diodes/ap22652.toml AP22652/AP22653)
                            R7 = 1 MΩ (sch dec-13_set_resistors.kicad_sch)
                            fix: the resistor the datasheet gives for this pin, next to it
                            input in1:66994949a94cc2e1
  warning    DEC-13 #sa5    U5.24 (RBIAS) is connected to nothing; the datasheet asks for a resistor of 4.87 kΩ to ground
                            pin U5.24
                            required at RBIAS = a resistor of 4.87 kΩ to ground (SLLSEC6E p. 11, 1 %) (partdb builtin:ti/dp83848-ep.toml DP83848-EP)
                            fix: the resistor the datasheet gives for this pin, next to it
                            input in1:56aa9da8d5ac1d45
  warning    DEC-13 #x62    U7.8 (ILIM) is connected to nothing; the datasheet asks for a resistor to ground
                            pin U7.8
                            required at ILIM = a resistor to ground (AOZ1375DI p. 2) (partdb builtin:aos/aoz1375di.toml AOZ1375DI)
                            fix: the resistor the datasheet gives for this pin, next to it
                            input in1:d81c2ec554f1d73d
```

DEC-13 also fires on the test schematics of other checks: `rail-6_current_limit`.

<!-- berc:generated-end -->

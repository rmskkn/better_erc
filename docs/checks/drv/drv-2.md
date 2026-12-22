# `DRV-2` High-side MOSFETs driven incorrectly

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The channel type of each MOSFET, the rail it switches and the gate voltages its circuit gives it. The gate voltage comes from the logic pins, transistors and buttons that drive the gate and from its pull resistors and dividers.

**What it catches.** A FET between a rail and a load (high side) whose gate drive cannot switch it: an N-channel FET with its gate driven from logic at or below the rail voltage, or a P-channel FET whose gate is driven by a logic pin whose high level is below its source (rail) voltage.

**Why it matters.** An N-channel high-side FET needs its gate a few volts *above* the rail to be fully on; driven from logic it becomes a source follower and the load sees the gate voltage minus VGS(th), with the FET burning the rest. A P-channel FET turns off only when its gate reaches the source voltage: a 3.3 V GPIO on the gate of a PMOS on 12 V leaves VGS at −8.7 V, on for good, and the 12 V flows into the GPIO through any gate-source resistor.

**Example.** A PMOS load switch on 12 V with its gate wired straight to a 3.3 V MCU pin: the load is always on, and the MCU pin clamps the gate through its protection diode. The working form is the one on B153A, where the MCU drives Q101 and Q101 pulls the gate of the VBUS switch Q102 down.

**How to check.** FETs whose source is on a rail and whose drain feeds a load; compare the gate net's levels with the source voltage per channel type. A P-channel FET is reported when no level brings VGS below the lowest VGS(th) of the part data; without that figure it is not judged. An N-channel FET between a rail and a load is reported when its gate never gets above the rail by VGS(th), or, without part data, never above the rail at all. A gate net with a level that is not known is not judged.

**Fix.** PMOS: a small NMOS or NPN as level shifter, with a gate-source pull-up. NMOS high side: a driver with a bootstrap or charge pump (`DRV-16`), or turn it into a low-side switch where the load allows (`DRV-13`).

**References.** SLUA618 §5.1 "High-Side Drivers for P-Channel Devices" (§5.1.1 direct drive, §5.1.2 level-shifted drive, Figure 20), §5.2 "High-Side Direct Drivers for N-Channel Devices"; SLVA716 §2-5 (PMOS discrete circuits); Toshiba gate drive §2.4 "High-side drive from a half or full bridge".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-2` reports on it.

### `drv-2_high_side_gates`

<div class="berc-sheet" markdown>
![The test schematic drv-2_high_side_gates](../../assets/schematics/drv-2_high_side_gates.svg#only-light){ width="2609" }
![The test schematic drv-2_high_side_gates](../../assets/schematics/drv-2_high_side_gates-dark.svg#only-dark){ width="2609" }
</div>

```text
  error      DRV-2 #ygz     Q1 never turns off: with its gate at its highest from U1.3 (PA0), 8.7 V remain between +12V and the gate, and it conducts from 500 mV
                            net /GATE1, part Q1
                            related: net +12V, net /LOAD1, pin U1.3
                            Q1 type = P-channel MOSFET (derived class from the library symbol)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            +12V voltage = 12 V (derived voltage from the net name)
                            Q1 VGS(th) min = 500 mV (AO3401A p. 2) (partdb builtin:aos/ao3401a.toml AO3401A)
                            fix: a small N-channel MOSFET or NPN transistor that pulls the gate down, and a pull-up from gate to source
                            input in1:3537e9dd08dbb091
  error      DRV-2 #zc9     Q4 switches +12V (12 V) on the high side, but U1.4 (PA1) drives its gate to 3.3 V at most: its source stays a threshold below the gate
                            net /GATE4, part Q4
                            related: net +12V, net /LOAD4, pin U1.4
                            Q4 type = N-channel MOSFET (derived class from the library symbol)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            Q4 VGS(th) max = 1.1 V (SSM3K16FV p. 2) (partdb builtin:toshiba/ssm3k16fv.toml SSM3K16FV)
                            fix: a P-channel MOSFET, or a gate driver with a bootstrap or charge pump
                            input in1:69dcff21c56d7c90
```

DRV-2 also fires on the test schematics of other checks: `io-11_gate_pulls`.

<!-- berc:generated-end -->

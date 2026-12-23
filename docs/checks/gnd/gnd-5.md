# `GND-5` Non-isolated part or structure spanning the barrier

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-5 |

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The side of the barrier each net is on, the two-ended parts and transistors with ends on both sides, connectors with the lines of an MCU, and mounting holes.

**What it catches.** A part that is not an isolator with pins on both sides of an isolation barrier: a pull-up, a resistor, a capacitor without a safety rating, a protection diode, a transistor driven from the other side, a debug header with the ground of the wrong side, a shield or mounting hole bonded to both grounds.

**Why it matters.** The barrier is only as good as its weakest link: a 10 kΩ pull-up from the isolated side to the logic rail leaks current, defeats the common-mode rejection and, at a few hundred volts, burns. A debug header with one ground pin that both sides use shorts the barrier as soon as a probe is plugged in, and the probe's ground connects the lab PC to the field side.

**Example.** The SDA pull-up of an isolated I2C segment goes to `+3V3` of the MCU instead of `+5V_ISO`; the bus works, and the barrier is a 4.7 kΩ resistor.

**How to check.** With each net's side from [GND-4](gnd-4.md), a part whose ends are on two sides and which is no isolator, isolated converter, optocoupler or transformer is a finding. So is a connector that carries a line of an MCU, SoC or FPGA on one side and has only the ground of the other, and a mounting hole with pads on both grounds. A chassis tied to one ground is on that side, so a second tie to the other ground is a finding.

Left out as deliberate:

- a resistor of at least `min_bleed_resistance` (1 MΩ), or one whose value does not read;
- a capacitor that a field calls a safety part (`Y1`, `X1Y2`, `Y rated`, `class Y`, `safety`);
- a capacitor between the two grounds, unless it states a voltage below `min_capacitor_voltage` (1 kV); [GND-6](gnd-6.md) and [PAS-21](../pas/pas-21.md) judge the rating;
- a capacitor or clamp to the chassis or earth.

A net that no IC and no barrier part places on a side is not judged: a relay contact on a connector, for example.

The defaults of `min_bleed_resistance` and `min_capacitor_voltage` are chosen values, not datasheet figures.

**Fix.** Keep each passive on one side; protection to the local ground of its side; separate debug grounds or an isolated debug probe; shields and mounting holes to one ground, decided (`GND-7`).

**References.** TI SLLA284G "Digital Isolator Design Guide", 4.3 "Creepage Distance" (pages 10 and 11); TI SLLA353A "Isolation Glossary" (creepage, isolation resistance RIO); Wikipedia, Galvanic isolation.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."GND-5"]`, or for one run with `--set GND-5.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `GND-5.min_bleed_resistance` | 1000000 ohm | a resistor across the barrier of at least this bleeds off static charge on purpose |
| `GND-5.min_capacitor_voltage` | 1000 V | a capacitor between the two grounds rated for at least this is there on purpose; GND-6 judges its rating |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only GND-5` reports on it.

### `gnd-5_parts_across_barrier`

<div class="berc-sheet" markdown>
![The test schematic gnd-5_parts_across_barrier](../../assets/schematics/gnd-5_parts_across_barrier.svg#only-light){ width="2132" }
![The test schematic gnd-5_parts_across_barrier](../../assets/schematics/gnd-5_parts_across_barrier-dark.svg#only-dark){ width="2132" }
</div>

```text
  error      GND-5 #jrs     resistor R1 is between +3V3 (on the side of GND) and /SDA_ISO (on the side of GND_ISO): it bypasses the isolation of U1
                            net +3V3, net /SDA_ISO, part R1
                            related: net GND, net GND_ISO, part U1
                            R1 class = resistor (derived class from the library symbol)
                            R1 value = 4.7 kΩ (sch gnd-5_parts_across_barrier.kicad_sch)
                            fix: keep the part on one side, on the ground and rail of that side; between the two grounds only a Y capacitor or a high-value bleed resistor
                            input in1:d61abb03e74a0d1c
  error      GND-5 #v9y     capacitor C1 is between +5V_ISO (on the side of GND_ISO) and GND: it bypasses the isolation of U1
                            net +5V_ISO, net GND, part C1
                            related: net GND_ISO, part U1
                            C1 class = capacitor (derived class from the library symbol)
                            C1 value = 100 nF (sch gnd-5_parts_across_barrier.kicad_sch)
                            fix: keep the part on one side, on the ground and rail of that side; between the two grounds only a Y capacitor or a high-value bleed resistor
                            input in1:120291719f353f84
  error      GND-5 #654     bidirectional TVS diode D1 is between /SCL_ISO (on the side of GND_ISO) and GND: it bypasses the isolation of U1
                            net /SCL_ISO, net GND, part D1
                            related: net GND_ISO, part U1
                            D1 class = bidirectional TVS diode (derived class from the library symbol)
                            fix: keep the part on one side, on the ground and rail of that side; between the two grounds only a Y capacitor or a high-value bleed resistor
  error      GND-5 #ndm     header connector J1 is between /SWDIO_ISO (on the side of GND_ISO) and GND: it bypasses the isolation of U1
                            net /SWDIO_ISO, net GND, part J1
                            related: net GND_ISO, part U1
                            J1 class = header connector (derived class from the library symbol)
                            fix: a debug header for each side with the ground of that side, or an isolated debug probe
  error      GND-5 #3s6     capacitor C4 is between GND and GND_ISO: it bypasses the isolation of U1
                            net GND, net GND_ISO, part C4
                            related: part U1
                            C4 class = capacitor (derived class from the library symbol)
                            C4 value = 100 nF (sch gnd-5_parts_across_barrier.kicad_sch)
                            fix: keep the part on one side, on the ground and rail of that side; between the two grounds only a Y capacitor or a high-value bleed resistor
                            input in1:e7d54691997e7d43
  error      GND-5 #5p7     mounting hole H1 is between GND and GND_ISO: it bypasses the isolation of U1
                            net GND, net GND_ISO, part H1
                            related: part U1
                            H1 class = mounting hole (derived class from the library symbol)
                            fix: bond the hole to one ground or the chassis, the one GND-7 asks for
  error      GND-5 #8y4     resistor R4 is between GND and GND_ISO: it bypasses the isolation of U1
                            net GND, net GND_ISO, part R4
                            related: part U1
                            R4 class = resistor (derived class from the library symbol)
                            R4 value = 0 Ω (sch gnd-5_parts_across_barrier.kicad_sch)
                            fix: keep the part on one side, on the ground and rail of that side; between the two grounds only a Y capacitor or a high-value bleed resistor
                            input in1:ebd446562f31c992
```

GND-5 also fires on the test schematics of other checks: `pas-21_unrated_safety_capacitors`.

<!-- berc:generated-end -->

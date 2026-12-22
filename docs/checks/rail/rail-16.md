# `RAIL-16` Soft-start, compensation or timing pins without the required parts

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The part data's required capacitors and resistors at soft-start, compensation and timing pins (SS, COMP, RT, CT), and what is on the nets of these pins, also behind a series resistor. A part without an entry in the part data is not checked.

**Split.** Five checks read the parts a datasheet requires at a pin, and each requirement belongs to one of them: bootstrap capacitors to `RAIL-10`; capacitors and resistors at soft-start, compensation and timing pins to `RAIL-16`; VCAP capacitors of an MCU to `DEC-3`; other capacitors to `DEC-5`; other resistors to `DEC-13`.

**What it catches.** An SS, COMP, RT or CT pin left open, wired to ground, or without the capacitor, RC network or resistor the datasheet requires, and a value outside the datasheet's limits. A typical value is a design choice at these pins and is not compared. Nothing is reported when a connector or an active part on the net may set the pin.

**Why it matters.** An external-compensation buck with COMP open has no loop compensation: it oscillates or latches off. RT open sets no frequency (some parts default, others do not start). SS open starts with no soft start, so the inrush trips the source's current limit (`SEQ-6`).

**Example.** An AOZ1375DI switches VBUS onto a USB plug, with 1 nF on its SS pin. Drawn from a template that left SS open, the switch would turn on hard into the plug's capacitance.

**How to check.** For each pin the part data requires a part at, the parts on its net that lead to ground (a capacitor, a resistor, an RC network); a single-pin net is the clearest miss.

**Fix.** Add the parts from the datasheet's typical application, with values from its design procedure.

**References.** AOZ1375DI pin description (SS) and Detailed Description; SLVA477 §1 (necessary parameters of the power stage).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-16` reports on it.

### `rail-16_soft_start_and_timing`

<div class="berc-sheet" markdown>
![The test schematic rail-16_soft_start_and_timing](../../assets/schematics/rail-16_soft_start_and_timing.svg#only-light){ width="3613" }
![The test schematic rail-16_soft_start_and_timing](../../assets/schematics/rail-16_soft_start_and_timing-dark.svg#only-dark){ width="3613" }
</div>

```text
  error      RAIL-16 #5f3   U3.7 (SS) is wired to GND; the datasheet asks for a capacitor of at most 1.5 nF to ground
                            net GND, pin U3.7
                            required at SS = a capacitor of at most 1.5 nF to ground (AOZ1375DI p. 13) (partdb builtin:aos/aoz1375di.toml AOZ1375DI)
                            fix: the part from the datasheet's typical application, with the value its design procedure gives
                            input in1:15e0ea3b79d06cc1
  error      RAIL-16 #qb8   R7 at U7.6 (RT): 100 kΩ; the datasheet asks for a resistor of 5.76 kΩ to 66.5 kΩ to ground
                            part R7, pin U7.6
                            required at RT = a resistor of 5.76 kΩ to 66.5 kΩ to ground (SNVSB70F p. 4) (partdb builtin:ti/lm61460-q1.toml LM61460-Q1)
                            R7 = 100 kΩ (sch rail-16_soft_start_and_timing.kicad_sch)
                            fix: the part from the datasheet's typical application, with the value its design procedure gives
                            input in1:78714b4548e5771a
  error      RAIL-16 #gb4   U2.7 (SS) is connected to nothing; the datasheet asks for a capacitor of at most 1.5 nF to ground
                            pin U2.7
                            required at SS = a capacitor of at most 1.5 nF to ground (AOZ1375DI p. 13) (partdb builtin:aos/aoz1375di.toml AOZ1375DI)
                            fix: the part from the datasheet's typical application, with the value its design procedure gives
                            input in1:15e0ea3b79d06cc1
  error      RAIL-16 #veq   U6.6 (RT) is connected to nothing; the datasheet asks for a resistor of 5.76 kΩ to 66.5 kΩ to ground
                            pin U6.6
                            required at RT = a resistor of 5.76 kΩ to 66.5 kΩ to ground (SNVSB70F p. 4) (partdb builtin:ti/lm61460-q1.toml LM61460-Q1)
                            fix: the part from the datasheet's typical application, with the value its design procedure gives
                            input in1:92de6dab4853e84e
```

### `rail-16_soft_start_maximum`

<div class="berc-sheet" markdown>
![The test schematic rail-16_soft_start_maximum](../../assets/schematics/rail-16_soft_start_maximum.svg#only-light){ width="2532" }
![The test schematic rail-16_soft_start_maximum](../../assets/schematics/rail-16_soft_start_maximum-dark.svg#only-dark){ width="2532" }
</div>

```text
  error      RAIL-16 #y2b   C2 at U2.7 (SS): 2.2 nF; the datasheet asks for a capacitor of at most 1.5 nF to ground
                            part C2, pin U2.7
                            required at SS = a capacitor of at most 1.5 nF to ground (AOZ1375DI p. 13) (partdb builtin:aos/aoz1375di.toml AOZ1375DI)
                            C2 = 2.2 nF (sch rail-16_soft_start_maximum.kicad_sch)
                            fix: the part from the datasheet's typical application, with the value its design procedure gives
                            input in1:1a1f1c533bbb34b1
  error      RAIL-16 #nc7   C3 and C4 at U3.7 (SS): 2 nF; the datasheet asks for a capacitor of at most 1.5 nF to ground
                            part C3, part C4, pin U3.7
                            required at SS = a capacitor of at most 1.5 nF to ground (AOZ1375DI p. 13) (partdb builtin:aos/aoz1375di.toml AOZ1375DI)
                            C3 and C4 = 2 nF (derived the parts at the pin taken together)
                            fix: the part from the datasheet's typical application, with the value its design procedure gives
                            input in1:5e729baea3e1d7f9
```

RAIL-16 also fires on the test schematics of other checks: `rail-17_open_mode_pins`.

<!-- berc:generated-end -->

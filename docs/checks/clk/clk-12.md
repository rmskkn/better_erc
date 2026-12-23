# `CLK-12` Active oscillator output into a crystal pin without bypass mode or attenuation

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, CFG-2 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** Oscillator parts and the clock outputs of other chips, the crystal input pins they drive, and what else is fitted on those pins' nets.

**What it catches.** A clock oscillator (or another chip's clock output) driving an MCU's crystal input while the crystal network is still there, the firmware does not select bypass mode, or the level is not what the input takes.

**Why it matters.** With an external clock the oscillator amplifier must be off: STM32 calls it HSE bypass (AN5096 §2.1, AN2867 §10), the RP2350 drives XIN directly with the oscillator disabled (RP2350 §8.2.1). Leaving the amplifier on, or leaving load capacitors on the line, distorts the clock; some inputs accept only a limited swing and need a divider or a capacitor.

**Example.** A 25 MHz oscillator into an STM32's OSC_IN with the old 18 pF load capacitors still fitted and the firmware configuring HSE as a crystal: the clock works at room temperature with a distorted edge and jitter.

**How to check.** better_erc (`erc_checks/src/clk/clk_12.rs`) follows each oscillator's output and each chip's clock output, directly or through up to three series parts, to the crystal input pins of other parts (`NET-7`). Such a pin is a finding if its net still has a fitted crystal, or fitted capacitors to ground that add up to `load_capacitance` or more. A capacitor at the oscillator's end of a series resistor is left out, and so are parts that are not fitted. Behind a series capacitor of up to ten times their value, the capacitors to ground are the divider that some inputs need, and are left out too.

The schematic does not show whether the firmware selects bypass mode, and the input's level is not compared: check both by hand.

The default of `load_capacitance` and the ten times are chosen values, not a datasheet's: 10 pF is more than the stray capacitance and the input together, and less than most load capacitors.

**Fix.** Bypass mode in firmware, remove the load capacitors, OSC_OUT free or used as allowed, level per the datasheet.

**References.** AN5096 §2.1; AN2867 §10; RP2350 §8.2.1.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."CLK-12"]`, or for one run with `--set CLK-12.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `CLK-12.load_capacitance` | 0.00000000001 F | capacitance to ground at a driven crystal pin from which it counts as a crystal's load capacitor |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-12` reports on it.

### `clk-12_driven_crystal_pin`

<div class="berc-sheet" markdown>
![The test schematic clk-12_driven_crystal_pin](../../assets/schematics/clk-12_driven_crystal_pin.svg#only-light){ width="2663" }
![The test schematic clk-12_driven_crystal_pin](../../assets/schematics/clk-12_driven_crystal_pin-dark.svg#only-dark){ width="2663" }
</div>

```text
  warning    CLK-12 #7c1    oscillator X7 drives crystal pin U8.3 (XIN), but C11 still loads it with 18 pF: the clock edges are distorted
                            part C11, pin U8.3
                            related: part X7
                            C11 = 18p (sch clk-12_driven_crystal_pin.kicad_sch)
                            fix: the crystal and its load capacitors not fitted, and the crystal oscillator set to bypass in the firmware
                            input in1:e316e03f058dc779
  warning    CLK-12 #7t5    the clock output of U9 drives crystal pin U10.3 (XIN), but C12 still loads it with 18 pF: the clock edges are distorted
                            part C12, pin U10.3
                            related: part U9
                            C12 = 18p (sch clk-12_driven_crystal_pin.kicad_sch)
                            fix: the crystal and its load capacitors not fitted, and the crystal oscillator set to bypass in the firmware
                            input in1:e316e03f058dc779
  warning    CLK-12 #1vk    oscillator X1 drives crystal pin U1.3 (XIN), but C1 still loads it with 18 pF: the clock edges are distorted
                            part C1, pin U1.3
                            related: part X1
                            C1 = 18p (sch clk-12_driven_crystal_pin.kicad_sch)
                            fix: the crystal and its load capacitors not fitted, and the crystal oscillator set to bypass in the firmware
                            input in1:e316e03f058dc779
  warning    CLK-12 #zpt    oscillator X2 drives crystal pin U2.3 (XIN), but crystal Y1 is still fitted on the line, and C2 still loads it with 18 pF: the clock edges are distorted
                            part C2, part Y1, pin U2.3
                            related: part X2
                            C2 = 18p (sch clk-12_driven_crystal_pin.kicad_sch)
                            fix: the crystal and its load capacitors not fitted, and the crystal oscillator set to bypass in the firmware
                            input in1:e316e03f058dc779
```

<!-- berc:generated-end -->

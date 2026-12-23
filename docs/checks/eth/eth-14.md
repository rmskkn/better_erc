# `ETH-14` PHY multi-level strap divider computed wrongly

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, IMP-6 |

**Missing:** straps with LEDs; a resistor without a stated tolerance counts as exact.

**Data it needs:** graph, part classes, values, rails, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The strap pins of Ethernet PHYs that the part data gives voltage windows for, their pull-up and pull-down resistors with the tolerances, the pin's internal pull with its spread, and capacitors on the pin.

**What it catches.** A divider on a multi-level strap pin computed without the pin's internal pull, built with 5 % resistors, or with a capacitor straight on the strap.

**Why it matters.** Multi-level straps (DP83867: four levels per pin) read a voltage window, and the windows are narrow. The pin has an internal pull of its own (DP83867: 9 kΩ ±25 % to ground) in parallel with the external low-side resistor; a divider computed without it lands between two windows, and with ±25 % on the internal part the level moves across the boundary from board to board. A capacitor on the strap delays the voltage past the moment it is latched.

**Example.** DP83867 strap aimed at mode 3 (0.225-0.284 × VDDIO) with 10 kΩ / 3.3 kΩ, which alone gives 0.248. With the internal 9 kΩ in parallel the low side is 2.41 kΩ and the ratio 0.195: just above mode 2's 0.191 limit and below mode 3. With the internal pull at its −25 % end it reads mode 2, at +25 % it reads nothing defined. TI's table gives 5.76 kΩ / 2.49 kΩ for mode 3.

**How to check.** Compute the share of the supply at the pin with the internal pull and every resistor at the ends of their tolerance; the whole range must lie inside one window. The tolerance of a resistor comes from its `Tolerance` field, its value or the parts snapshot; a resistor that states none counts as exact. A pin with an LED, with a pull behind another part or with a pull to another rail than its supply is not judged. A capacitor above `max_capacitor`, 100 pF, from the pin to ground or a rail is a finding of its own. A pin may have fewer levels than the PHY: on the DP83867, RX_CTRL takes modes 3 and 4 only, CRS modes 1 and 2, LED_0 and GPIO_0 modes 1 and 3. A divider for a mode that the pin does not have is a finding too. The 100 pF of `max_capacitor` is a chosen value, not a figure of a standard.

**Fix.** Use the datasheet's recommended pairs with 1 % resistors, no capacitor on strap pins.

**References.** DP83867 §7.5.1, Table 7-5 (4-level strap ratios, 9 kΩ ±25 % internal pull-down, 1 % resistors), Table 7-6 (modes of each strap pin), §6.6-6.7 (strap latch-in timing).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ETH-14"]`, or for one run with `--set ETH-14.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ETH-14.max_capacitor` | 0.0000000001 F | largest capacitor on a multi-level strap that is not reported: less only filters the line |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ETH-14` reports on it.

### `eth-14_strap_dividers`

<div class="berc-sheet" markdown>
![The test schematic eth-14_strap_dividers](../../assets/schematics/eth-14_strap_dividers.svg#only-light){ width="2548" }
![The test schematic eth-14_strap_dividers](../../assets/schematics/eth-14_strap_dividers-dark.svg#only-dark){ width="2548" }
</div>

```text
  warning    ETH-14 #maw    C1 on the multi-level strap U2.38 (RX_CTRL): the pin may still be charging when the PHY reads it at reset
                            part C1, pin U2.38
                            strap = read at reset (datasheet SNLS484J table 7-5 p. 42, table 7-6 p. 43 and note 1: modes 3 and 4 only)
                            largest capacitor = 100 pF (derived ETH-14 default)
                            C1 = 100n (sch eth-14_strap_dividers.kicad_sch)
                            fix: no capacitor on the strap pin
                            input in1:fa7ac7625e20798d
  warning    ETH-14 #h8c    strap U4.38 (RX_CTRL): R12 and R13 and the internal pull give 0.163 of +3V3, 0.154 to 0.169 over the tolerances, not inside one window of the strap
                            part R12, part R13, pin U4.38
                            related: net +3V3
                            strap windows = 0.225 to 0.284, 0.694 to 0.888 (datasheet SNLS484J table 7-5 p. 42, table 7-6 p. 43 and note 1: modes 3 and 4 only)
                            internal pull = 6.75 kΩ to 11.25 kΩ (datasheet SNLS484J section 7.5.1 p. 42)
                            R12 = 10k (sch eth-14_strap_dividers.kicad_sch)
                            R13 = 2.49k (sch eth-14_strap_dividers.kicad_sch)
                            fix: the resistor pair that the datasheet's strap table gives for the mode wanted, with 1 % tolerance
                            input in1:602983e606eb95e3
  warning    ETH-14 #v2a    strap U2.35 (RX_D2): R6 and R7 and the internal pull give 0.194 of +3V3, 0.179 to 0.206 over the tolerances, not inside one window of the strap; the resistors alone would give 0.248, inside a window
                            part R6, part R7, pin U2.35
                            related: net +3V3
                            strap windows = 0 to 0.098, 0.14 to 0.191, 0.225 to 0.284, 0.694 to 0.888 (datasheet SNLS484J table 7-5 p. 42, table 7-6 p. 43)
                            internal pull = 6.75 kΩ to 11.25 kΩ (datasheet SNLS484J section 7.5.1 p. 42)
                            R6 = 10k (sch eth-14_strap_dividers.kicad_sch)
                            R6 tolerance = 1 % (sch eth-14_strap_dividers.kicad_sch)
                            R7 = 3.3k (sch eth-14_strap_dividers.kicad_sch)
                            R7 tolerance = 1 % (sch eth-14_strap_dividers.kicad_sch)
                            fix: the resistor pair that the datasheet's strap table gives for the mode wanted, with 1 % tolerance
                            input in1:c14ff1b5c0a8f12a
  warning    ETH-14 #n6p    strap U3.35 (RX_D2): R8 and R9 and the internal pull give 0.253 of +3V3, 0.225 to 0.279 over the tolerances, not inside one window of the strap
                            part R8, part R9, pin U3.35
                            related: net +3V3
                            strap windows = 0 to 0.098, 0.14 to 0.191, 0.225 to 0.284, 0.694 to 0.888 (datasheet SNLS484J table 7-5 p. 42, table 7-6 p. 43)
                            internal pull = 6.75 kΩ to 11.25 kΩ (datasheet SNLS484J section 7.5.1 p. 42)
                            R8 = 5.76k 5% (sch eth-14_strap_dividers.kicad_sch)
                            R8 tolerance = 5 % (sch eth-14_strap_dividers.kicad_sch)
                            R9 = 2.49k 5% (sch eth-14_strap_dividers.kicad_sch)
                            R9 tolerance = 5 % (sch eth-14_strap_dividers.kicad_sch)
                            fix: the resistor pair that the datasheet's strap table gives for the mode wanted, with 1 % tolerance
                            input in1:fa469ac3c3eccd08
```

<!-- berc:generated-end -->

# `LVL-12` Level shifter direction pin (DIR) floating, or fixed against the signal's direction

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-12 |

**Data it needs:** graph, part classes, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** Every pin of a level translator that sets the direction (`DIR`, `1DIR`, `DIR2`), what is on its net and behind up to two resistors, ferrites or net ties, and, when its level is fixed, the pins on the nets of the channels it governs.

**What it catches.** A direction pin that nothing drives or pulls is an error. One that only controller pins drive, without a pull, floats until firmware sets it: a warning. Both are left out when the part data says that the pin may stay open or is pulled inside the part; without part data the finding is an estimate. A direction pin at a fixed level is an error when it turns a channel's output against another driver, or leaves a controller's input facing an input of the translator with no driver on the net.

**Why it matters.** A floating DIR is a floating CMOS input: random direction, possibly oscillating, and two outputs fighting on the side that should have been an input. A DIR tied the wrong way turns the translator's output against the real driver: both drive the line, one of them at the wrong voltage.

**Example.** A board's IO channels use one SN74LVC1T45 each with DIR pulled down by 10 kΩ, so every channel starts as an input (the safe state). On four channels DIR comes from a 595 chain instead, whose outputs are undefined while its `~OE` floats low at power-up (`IO-12`): until the firmware loads the chain, those four channels may drive the user's connector.

**How to check.** A direction pin needs a pull or a driver that is defined at reset. For a fixed one, the check takes high as A to B, as usual on these parts, and says so in the finding. A pin counts as a driver only when that is certain: a push-pull output of a part that is always enabled, or a controller's pin whose net name says `TX`, `RX`, `MOSI` or `MISO` and whose alternate functions in the vendor's pin data include that one and not the opposite. Signals are followed through series resistors up to `series_max`. Where both ends could be either, and on a translator that is not enabled all the time, nothing is reported. A part with fewer direction pins than channels and no bank digit in their names, such as the SN74AXC8T245 with `DIR1` and `DIR2`, is only checked for open direction pins.

**Fix.** A pull on DIR to the "input" direction (B → A towards the controller), driven by a pin that is valid at reset; tie DIR only when the direction never changes.

**References.** SN74LVC2T45 (DIR referenced to VCCA, §8.1 "no floating I/Os when changing direction"); SCEA035A §2.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LVL-12"]`, or for one run with `--set LVL-12.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LVL-12.series_max` | 1000 ohm | the largest series resistor a signal is followed through to the pin that drives it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LVL-12` reports on it.

### `lvl-12_direction_pins`

<div class="berc-sheet" markdown>
![The test schematic lvl-12_direction_pins](../../assets/schematics/lvl-12_direction_pins.svg#only-light){ width="2158" }
![The test schematic lvl-12_direction_pins](../../assets/schematics/lvl-12_direction_pins-dark.svg#only-dark){ width="2158" }
</div>

```text
  error      LVL-12 #tc5    direction pin U5.5 (DIR) is held at +3V3 through R1, which drives A to B against the signal: output U5.4 (B) meets the driver U10.3 (TXD); input U5.3 (A) has no driver, only the input U1.4 (PA10) (RX by its net's name) (estimate)
                            net /GNSS_TXD, net /USART1_RX, pin U5.5
                            related: net +3V3, part R1, pin U1.4, pin U5.3, pin U5.4, pin U10.3
                            direction = A to B (assumed a high direction pin drives A to B, as usual on translators)
                            U10.3 (TXD) = drives (sch lvl-12_direction_pins.kicad_sch)
                            U1.4 (PA10) = listens (derived the function in the net's name, one the vendor's pin data gives the pin)
                            fix: the direction pin at the other level, or the two sides swapped
  error      LVL-12 #8yy    direction pin U4.5 (DIR) is tied to GND, which drives B to A against the signal: output U4.3 (A) meets the driver U1.3 (PA9) (TX by its net's name) (estimate)
                            net /USART1_TX, pin U4.5
                            related: net GND, pin U1.3, pin U4.3
                            direction = B to A (assumed a high direction pin drives A to B, as usual on translators)
                            U1.3 (PA9) = drives (derived the function in the net's name, one the vendor's pin data gives the pin)
                            fix: the direction pin at the other level, or the two sides swapped
  error      LVL-12 #2gs    direction pin U14.2 (1DIR) floats: nothing drives or pulls it (estimate)
                            pin U14.2
                            open direction pin = not allowed (assumed no pull inside the part is known)
                            fix: a pull to the level at which the translator drives no other output, or a tie where the direction never changes
  error      LVL-12 #rtw    direction pin U2.5 (DIR) floats: nothing drives or pulls it
                            pin U2.5
                            open direction pin = not allowed (partdb builtin:ti/sn74lvc1t45.toml SN74LVC1T45)
                            fix: a pull to the level at which the translator drives no other output, or a tie where the direction never changes
  warning    LVL-12 #b6k    direction pin U3.5 (DIR) floats until firmware sets U1.8 (PB0): it has no pull
                            pin U3.5
                            related: pin U1.8
                            open direction pin = not allowed (partdb builtin:ti/sn74lvc1t45.toml SN74LVC1T45)
                            fix: a pull to the level at which the translator drives no other output, or a tie where the direction never changes
```

LVL-12 also fires on the test schematics of other checks: `io-14_floating_straps`.

<!-- berc:generated-end -->

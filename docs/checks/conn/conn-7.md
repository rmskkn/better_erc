# `CONN-7` Reverse or flipped insertion: a pinout without power shorts

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on VIEW-11, CFG-2 |

**Missing:** other connectors that mate both ways, cables turned over, plugs shifted by one pin.

**Data it needs:** graph, part classes, rails, rail voltages.

<!-- berc:facts-end -->

**Looks at.** Pin headers and sockets by their footprint, with a pinout of the designer's own, the net on each pin, and the voltages of the supplies.

**What it catches.** A header without a shroud where a plug turned round puts a supply onto ground, onto a supply of another voltage, or, above `logic_max`, onto a signal.

**Why it matters.** Unkeyed 2.54 mm headers, jumper wires and home-made cables get plugged in reversed sooner or later. With a symmetric pinout the reversed plug is harmless; with a supply at one end and a logic pin at the other the first wrong insertion drives the supply into the logic pin's protection, or shorts it to ground.

**Example.** An unkeyed 1×12 header has VBUS (5 V, up to 20 V after PD) on pin 10 and +3V3 on pin 5. Reversed, pin n lands on pin 13 − n: VBUS reaches a GPIO line on pin 3 and 3.3 V reaches the USB D+ of pin 8. If the GPIO line is protected by 255 Ω and a 5V6 Zener, the resistor then dissipates about 0.8 W at 20 V ((20 − 5.6)² / 255) and the Zener about 0.3 W, more than a small chip resistor survives. Two grounds on pins 6 and 7 map onto each other, which is the right idea for the rest of the pinout too.

**How to check.** On a header of one or two rows with N pins, a plug turned round puts pin n on pin N + 1 - n. better_erc compares the nets of each such pair. It leaves out headers with fewer than `pins_min` pins, with supplies and grounds alone, or with a pin left out, which may be a key. A supply without a known voltage is only compared with ground. Not covered: a plug shifted by one pin or tilted (`CONN-18`), other connectors that a plug fits both ways, and a flat cable turned over. The three settings are chosen values.

**Fix.** A keyed connector or a shrouded header; otherwise a pinout that is symmetric under reversal (ground in the middle or at both ends, supply mirrored onto supply or onto a pin that tolerates it).

**References.** Ott §2.16 (ribbon cable pinouts with grounds); catalogue `CONN-18`, `CONN-17`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."CONN-7"]`, or for one run with `--set CONN-7.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `CONN-7.pins_min` | 4 | the fewest pins of a header whose order is worth a change |
| `CONN-7.logic_max` | 3.6 V | the highest supply that a signal pin is taken to survive |
| `CONN-7.rails_apart_min` | 0.5 V | the difference between two supplies from which joining them is a fault |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CONN-7` reports on it.

### `conn-7_turned_plugs`

<div class="berc-sheet" markdown>
![The test schematic conn-7_turned_plugs](../../assets/schematics/conn-7_turned_plugs.svg#only-light){ width="2940" }
![The test schematic conn-7_turned_plugs](../../assets/schematics/conn-7_turned_plugs-dark.svg#only-dark){ width="2940" }
</div>

```text
  suggestion CONN-7 #6x9    header J1 fits a plug turned round, which puts +5V of pin 2 onto the signal /IO_C of pin 5
                            part J1
                            related: net +5V, net /IO_C, pin J1.2, pin J1.5
                            +5V = 5 V (derived voltage from the net name)
                            fix: a shrouded, keyed connector, or an order that a turn does not change: pin n meets pin 7 - n, so give those two places the same supply, both ground, or leave the one opposite a supply open
  suggestion CONN-7 #v69    header J2 fits a plug turned round, which puts +3V3 of pin 1 onto the ground GND of pin 4
                            part J2
                            related: net +3V3, net GND, pin J2.1, pin J2.4
                            fix: a shrouded, keyed connector, or an order that a turn does not change: pin n meets pin 5 - n, so give those two places the same supply, both ground, or leave the one opposite a supply open
  suggestion CONN-7 #6jr    header J3 fits a plug turned round, which puts +5V of pin 1 onto the supply +3V3 of pin 6
                            part J3
                            related: net +3V3, net +5V, pin J3.1, pin J3.6
                            +3V3 = 3.3 V (derived voltage from the net name)
                            +5V = 5 V (derived voltage from the net name)
                            fix: a shrouded, keyed connector, or an order that a turn does not change: pin n meets pin 7 - n, so give those two places the same supply, both ground, or leave the one opposite a supply open
```

CONN-7 also fires on the test schematics of other checks: `conn-18_supply_next_to_ground`.

<!-- berc:generated-end -->

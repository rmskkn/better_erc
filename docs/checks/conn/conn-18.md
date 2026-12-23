# `CONN-18` Power and ground on adjacent pins

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on VIEW-11, NET-5 |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** The rails and grounds on the pins of pin headers and sockets (by the footprint name), with the pin positions from the rows and columns in that name.

**What it catches.** A supply pin directly next to a ground pin, where a plug inserted at an angle or shifted by one pin, a probe that slips, or a solder bridge shorts the supply.

**Why it matters.** A tilted insertion into an unshrouded header, or a jumper wire one pin off, shorts the two nearest pins. Supply next to ground makes that short a dead short of the supply; a signal or a spare pin between them turns it into a recoverable fault.

**Example.** A 1×12 header has +3V3 on pin 5 right next to GND on pin 6. A jumper wire one pin off, or a probe slipping while measuring 3.3 V, shorts the board's only logic rail. On a 2×15 header, a 5 V output on pin 29 faces GND on pin 30; a polyfuse limits the short, but only after the rail has dipped.

**How to check.** From the rows and columns, take the neighbours of each supply pin in its row and straight across the rows; report a ground among them. The check is quiet where no other order is possible or chosen: a header that carries only supply and ground, a connector whose kind or named symbol pins fix the pinout (USB, HDMI, SD, card edges), one whose `Internals` say what it mates with, and a standard debug header (`CONN-15`). Shrouded and keyed connectors are not reported, nor are two different rails next to each other.

**Fix.** A signal or a spare pin between supply and ground, or a shrouded or keyed connector. A fuse or a current limit on the supply keeps the damage small, but the rail still dips; waive the finding where that is enough.

**References.** Catalogue `CONN-7`; Ott §2.16 (pin assignment in ribbon cables).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CONN-18` reports on it.

### `conn-18_supply_next_to_ground`

<div class="berc-sheet" markdown>
![The test schematic conn-18_supply_next_to_ground](../../assets/schematics/conn-18_supply_next_to_ground.svg#only-light){ width="2221" }
![The test schematic conn-18_supply_next_to_ground](../../assets/schematics/conn-18_supply_next_to_ground-dark.svg#only-dark){ width="2221" }
</div>

```text
  suggestion CONN-18 #tfj   header J1 has +3V3 on pin 1 next to GND on pin 2: a plug tilted or one pin off, or a probe that slips, shorts the supply
                            part J1
                            related: net +3V3, net GND, pin J1.1, pin J1.2
                            fix: a signal or a spare pin between supply and ground, or a shrouded, keyed connector
  suggestion CONN-18 #xk4   header J12 has +3V3 on pin 1 next to GND on pin 3, +5V on pin 7 next to GND on pin 5, +5V on pin 7 next to GND on pin 9: a plug tilted or one pin off, or a probe that slips, shorts the supply
                            part J12
                            related: net +3V3, net +5V, net GND, pin J12.1, pin J12.3, pin J12.5, pin J12.7, pin J12.9
                            fix: a signal or a spare pin between supply and ground, or a shrouded, keyed connector
  suggestion CONN-18 #fem   header J4 has +3V3 on pin 3 next to GND on pin 4: a plug tilted or one pin off, or a probe that slips, shorts the supply
                            part J4
                            related: net +3V3, net GND, pin J4.3, pin J4.4
                            fix: a signal or a spare pin between supply and ground, or a shrouded, keyed connector
```

CONN-18 also fires on the test schematics of other checks: `bom-4_resistor_arrays`, `conn-15_debug_pinouts`, `conn-19_high_voltage_next_to_logic`, `conn-7_turned_plugs`, `i2c-6_coarse_connectors`.

<!-- berc:generated-end -->

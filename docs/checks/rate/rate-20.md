# `RATE-20` Bus termination resistors not rated for a bus fault

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-2, CFG-5 |

**Missing:** a supply in the cable but not on the bus connector.

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Each termination of a CAN or RS-485 bus (one or more resistors that add up to between `min_termination` and `max_termination` from line to line) whose connector also carries a supply of known voltage. It includes a termination that a relay, a switch or a jumper connects. The fault is a short from one bus line to that supply. The current is the supply voltage over the termination, but no more than the transceiver's `bus_short_current` in the [part database](../../part-database.md). For CAN, the power is multiplied by `can_dominant_share`, because current flows only while the transceiver holds the bus dominant. Each resistor's I²R is compared with its rated power, from the parts snapshot or the `Power` field, with no margin. The check is quiet when the voltage, the transceiver's limit or the rating is not known.

**What it catches.** RS-485 or CAN termination resistors (120 Ω, or 2 × 60 Ω split) sized for normal operation only, which a bus line shorted to the supply would overload.

**Why it matters.** In normal operation a termination resistor sees a few volts and a few tens of milliwatts, so 0402 or 0603 parts look fine. Field buses run next to 12 V or 24 V supply wires; a miswire or a crushed cable shorts a bus line to the supply, and the resistor then carries the transceiver's short-circuit current with the supply voltage across it, watts for as long as the fault lasts. The transceiver may be rated to survive that; the resistor burns, the node stays off the bus or the board chars.

**Example.** A 120 Ω, 1/4 W termination resistor on a CAN bus whose cable also carries 24 V. TI's CAN guide puts it plainly: a bus-line short to a 24 V supply drives the transceiver's short-circuit current through the termination, and a 1/4 W resistor "would blow up in this circumstance".

**How to check.** Find the highest supply in the same cable and the short-circuit current in the transceiver's datasheet. A supply that comes in through the connector often has no known voltage: state it in the project file. If the supply runs in the cable but not through this connector, compare by hand.

A termination counts from `min_termination` (100 Ω) to `max_termination` (130 Ω), which takes in 120 Ω and two 60 Ω resistors with their tolerances. These limits, `max_series` (47 Ω) and `can_dominant_share` (0.5) are chosen values.

**Fix.** A termination in a package rated for the fault (often a 2010 or 2512 part), split termination with two larger resistors, or a bus-fault-protected transceiver with a fused termination or one behind a mechanical switch.

**References.** TI SLLA270, *Controller Area Network Physical Layer Requirements*, §4.5 "Line Terminations" ([ti.com/lit/an/slla270](https://www.ti.com/lit/an/slla270/slla270.pdf)); TI SLLA272, *The RS-485 Design Guide*, Rev. D, §6 "Bus Termination and Stub Length" ([ti.com/lit/an/slla272](https://www.ti.com/lit/an/slla272/slla272.pdf)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RATE-20"]`, or for one run with `--set RATE-20.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RATE-20.min_termination` | 100 ohm | the least resistance between the lines of a bus that counts as a termination |
| `RATE-20.max_termination` | 130 ohm | the largest resistance between the lines of a bus that counts as a termination |
| `RATE-20.max_series` | 47 ohm | the largest resistor in series with a line that the line is followed through |
| `RATE-20.can_dominant_share` | 0.5 | the share of the time a CAN transceiver holds the bus dominant, when a fault current flows through the termination |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-20` reports on it.

### `rate-20_termination_fault`

<div class="berc-sheet" markdown>
![The test schematic rate-20_termination_fault](../../assets/schematics/rate-20_termination_fault.svg#only-light){ width="2804" }
![The test schematic rate-20_termination_fault](../../assets/schematics/rate-20_termination_fault-dark.svg#only-dark){ width="2804" }
</div>

```text
  warning    RATE-20 #9ds   RS-485 termination R1 on J1: a bus line shorted to +24V on the same connector puts 200 mA through it, and R1 takes 4.8 W where it is rated for 250 mW
                            part R1
                            related: net +24V, part J1, part U1
                            +24V voltage = 24 V (derived voltage from the net name)
                            SN65HVD3082EDR short-circuit current = 250 mA (SLLS562O section 6.6 p. 8, -7 V to 12 V) (partdb builtin:ti/sn65hvd308xe.toml SN65HVD308xE)
                            R1 rated power (Power) = 250 mW (sch rate-20_termination_fault.kicad_sch)
                            fix: resistors in a larger package or two sharing the power, or a supply in another cable
                            input in1:6dfe203b2558d4a8
  warning    RATE-20 #gas   CAN termination R2 and R3 on J2: a bus line shorted to +24V on the same connector puts 200 mA through it, and R2 takes 1.2 W where it is rated for 125 mW (estimate)
                            part R2, part R3
                            related: net +24V, part J2, part U2
                            +24V voltage = 24 V (derived voltage from the net name)
                            TCAN332DR short-circuit current = 200 mA (SLLSEQ7F section 5.5 p. 7, dominant, -12 V to 12 V) (partdb builtin:ti/tcan33x.toml TCAN33x)
                            R2 rated power (Power) = 125 mW (sch rate-20_termination_fault.kicad_sch)
                            R3 rated power (Power) = 125 mW (sch rate-20_termination_fault.kicad_sch)
                            RATE-20.can_dominant_share = 0.5 (assumed RATE-20.can_dominant_share)
                            fix: resistors in a larger package or two sharing the power, or a supply in another cable
                            input in1:0171a965c4e326fb
```

<!-- berc:generated-end -->

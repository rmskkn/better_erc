# `RAIL-6` Current-limit resistor vs the limit the design states

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-7, CFG-2 |

**Missing:** limits stated only in sheet notes; switched limit resistors.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Parts whose entry in the part data gives the formula of a current limit, the resistor on their limit pin and the sense resistor, the current that the project states for the output net, and the contact current it states for connectors behind the switch.

**What it catches.** An ILIM, ISET or RLIM resistor outside the range that the datasheet allows, one whose limit is below the current that the design needs, and one whose limit is above what the contacts of the connector behind the switch carry.

**Why it matters.** The limit is what protects the cable, the connector and the far board; a factor of two off means either nuisance trips at normal load or no protection at all. Formulas are per part and often hold only for a stated sense resistor or direction.

**Example.** An AOZ1375DI has a 14.5 kΩ limit resistor and a 5 mΩ shunt, and a note on the sheet promises a limit of 5.5 A. The datasheet formula is 160 / RLIM for a 10 mΩ RSENSE: 160 / 14.5 = 11 A, already outside the 1-6 A range the datasheet guarantees, before the 5 mΩ shunt is taken into account. It also limits one direction only: "no current limiting function when configured as sink".

**How to check.** Find the resistance from the limit pin to ground and evaluate the part's formula. Compare the resistor, and the limit it sets with the sense resistor of the formula, with the datasheet's range. Scale the limit to the sense resistor on the board. Compare the lowest limit with `current` of the output net in `berc.toml`, and the highest one with `contact_current` of a connector times its contacts on the rail. A resistor that a transistor switches is not judged, and a limit stated only in a note on the sheet is not read. The limit of 1 Ω for a sense resistor (`max_shunt`) is a chosen value.

**Fix.** Recompute R from the formula for the actual shunt; when the part's range does not reach the wanted limit, change the shunt or the part.

**References.** AOZ1375DI Detailed Description, "Programmable Over-Current Protection (OCP)" and Figure 20.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-6"]`, or for one run with `--set RAIL-6.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-6.max_shunt` | 1 ohm | a resistor below this between the two sense inputs is the sense resistor |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-6` reports on it.

### `rail-6_current_limit`

<div class="berc-sheet" markdown>
![The test schematic rail-6_current_limit](../../assets/schematics/rail-6_current_limit.svg#only-light){ width="2769" }
![The test schematic rail-6_current_limit](../../assets/schematics/rail-6_current_limit-dark.svg#only-dark){ width="2769" }
</div>

```text
  warning    RAIL-6 #z81    R2 at ILIM of U2 limits the current to as little as 433 mA, less than the 600 mA of /VOUT_2: the switch limits or turns off under its normal load
                            part R2, part U2
                            related: net /VOUT_2, pin U2.5
                            U2 current limit = 490 mA typical with 49.9 kΩ (datasheet DS41186 p. 10, best-fit current-limit threshold equations)
                            /VOUT_2 current = 600 mA (project rail-6_current_limit.berc.toml nets."/VOUT_2".current)
                            fix: a smaller resistor on the limit pin, by the formula of the datasheet
                            input in1:68637179fcc71672
  warning    RAIL-6 #snr    R3 at ILIM of U3 is 8.2 kΩ: the datasheet allows a resistor from 10 kΩ to 210 kΩ
                            part R3, part U3
                            related: net /VOUT_3, pin U3.5
                            U3 current limit = 3.29 A typical with 8.2 kΩ (datasheet DS41186 p. 10, best-fit current-limit threshold equations)
                            U3 allowed range = from 10 kΩ to 210 kΩ (datasheet DS41186 p. 10, recommended)
                            fix: a resistor within the range; for a limit outside it, another sense resistor or another part
                            input in1:6407e99606a52304
  warning    RAIL-6 #s82    R4 at ILIM of U4 limits the current to up to 1.9 A, and the one contact of J4 on this supply is rated for 1 A: an overload that the switch allows overheats them
                            part R4, part U4
                            related: net /VOUT_4, part J4, pin U4.5
                            U4 current limit = 1.74 A typical with 15 kΩ (datasheet DS41186 p. 10, best-fit current-limit threshold equations)
                            J4 contact rating = 1 A (project rail-6_current_limit.berc.toml connectors.J4.contact_current)
                            fix: a larger resistor on the limit pin, by the formula of the datasheet, or more contacts for the supply
                            input in1:d97ee0db6f387642
  warning    RAIL-6 #em1    R6 at ILIM of U6 sets 11 A with a sense resistor of 10 mΩ: the datasheet allows a limit from 1 A to 6 A
                            part R6, part U6
                            related: net /VOUT_6, part R16, pin U6.8
                            U6 current limit = 11 A typical with 14.5 kΩ (datasheet AOZ1375DI p. 12, for a sense resistor of 10 mΩ)
                            U6 sense resistor = 10 mΩ (derived the resistor between the two sense inputs)
                            U6 allowed range = from 1 A to 6 A (datasheet AOZ1375DI p. 12)
                            fix: a resistor within the range; for a limit outside it, another sense resistor or another part
                            input in1:fd1051330c99109e
```

<!-- berc:generated-end -->

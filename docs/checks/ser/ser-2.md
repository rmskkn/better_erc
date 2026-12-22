# `SER-2` SPI CS line grounded

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The chip-select pins of SPI slaves, whether they are on ground or have only a resistor to ground, and the slaves' clock pins.

**What it catches.** An SPI slave whose chip select is tied to ground, directly or by a resistor, because it is the only device on the bus.

**Why it matters.** Many SPI slaves use the CS edge, not just its level: the falling edge resets the command state machine and the rising edge commits a write or starts a conversion. A serial flash takes a new command only after CS goes from high to low; ADCs start or end conversions on CS; a shift-register-style DAC latches on the rising edge. With CS grounded one bit slip (a glitch on SCK at power-up) misaligns every following command and nothing resynchronises it.

**Example.** A W25Q128JV boot flash with `/CS` strapped to GND to "save a pin": the datasheet asks for a high-to-low transition of `/CS` after power-up before any instruction is accepted, and for `/CS` to track VCC during power-up and power-down. The part never answers the first Read JEDEC ID.

**How to check.** Take each SPI slave whose clock reaches another part. Its active-low chip select is reported when it is on a ground net, or when a resistor to ground is all there is on its net: no other chip, connector or test point, and no resistor to a rail. A pull-down on a CS that a GPIO drives is not reported. Neither is a part used on an I2C bus, nor a select that is an address pin too (`CS/ADDR`). The finding is an error on a memory and a warning on other slaves, since some converters and sensors run with CS tied low. No part data states which do, so every finding is an estimate.

**Fix.** Drive CS from a GPIO (or the peripheral's NSS), with a pull-up (`SER-19`). If the slave's datasheet allows CS tied low, waive the finding for that part.

**References.** W25Q128JV §4.1 (Chip Select), §6.5 (Write Protection); Wikipedia, Serial Peripheral Interface "No slave select".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-2` reports on it.

### `ser-2_chip_select_grounded`

<div class="berc-sheet" markdown>
![The test schematic ser-2_chip_select_grounded](../../assets/schematics/ser-2_chip_select_grounded.svg#only-light){ width="2581" }
![The test schematic ser-2_chip_select_grounded](../../assets/schematics/ser-2_chip_select_grounded-dark.svg#only-dark){ width="2581" }
</div>

```text
  error      SER-2 #249     U2.1 (~{CS}) is tied to ground: the slave is always selected, so no edge starts a command or ends one, and a glitch on the clock shifts all that follow (estimate)
                            pin U2.1
                            U2.1 (~{CS}) = needs its edges (assumed an SPI slave frames its commands by the edges of its chip select)
                            fix: drive the chip select from a GPIO, with a pull-up; if the datasheet allows it tied low, waive this
  warning    SER-2 #sqq     U3.1 (CS) has only R1 to ground: the slave is always selected, so no edge starts a command or ends one, and a glitch on the clock shifts all that follow (estimate)
                            pin U3.1
                            related: part R1
                            U3.1 (CS) = needs its edges (assumed an SPI slave frames its commands by the edges of its chip select)
                            fix: drive the chip select from a GPIO, with a pull-up; if the datasheet allows it tied low, waive this
```

SER-2 also fires on the test schematics of other checks: `lvl-15_mosfet_on_fast_lines`.

<!-- berc:generated-end -->

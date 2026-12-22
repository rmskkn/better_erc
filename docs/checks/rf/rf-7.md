# `RF-7` Module ANT pin wired to an external antenna while the onboard antenna is selected

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-5 |

**Missing:** modules that select the antenna by a resistor or pin; modules without `[part.radio]` data.

**Data it needs:** graph, part classes, values, rails, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The part data of radio modules (`radio.antenna` and `radio.ports`), and what the RF pins reach on the board.

**What it catches.** A radio module variant with an antenna or an antenna connector of its own whose RF pin is wired to an antenna or a coaxial connector on the base board.

**Why it matters.** Module families share one footprint across antenna variants, and purchasing swaps them. On the internal-antenna variant the RF signal usually is not on any pin, so the base board's u.FL connector and cable do nothing, and the PCB antenna radiates into whatever the board designer put around it, often a metal case chosen because an external antenna was planned. The opposite swap leaves the radio with no antenna at all (`RF-9`).

**Example.** u-blox NINA-W101 has no internal antenna and brings RF out on its ANT pin; NINA-W102 has a PIFA and its RF signal is not connected to any module pin. The two share a pin assignment. A board laid out for W101 with a u.FL to a panel antenna, built with W102 because it was in stock, has a dead connector and an internal antenna inside the metal enclosure u-blox warns against (it says to use W101 with an external antenna there). ESP32-S3-WROOM-1 (PCB antenna) vs -1U (connector on the module) is the same trap in another form.

**How to check.** Look up the module's part number in the part data: where its antenna is and which pins are the RF pins. If the antenna or its connector is on the module and an RF pin reaches an antenna or coaxial connector through fitted parts, report it. A module without this data is not judged. The opposite swap, a variant that needs an antenna and has none, is `RF-9`'s. A module that selects its antenna with a resistor or a pin is not covered.

**Fix.** Pin the MPN in the BOM to the variant the layout needs (no "or equivalent"), and mark the ANT pin no-connect on internal-antenna variants.

**References.** NINA-W10 DS §1.4.1-§1.4.3 (variants), §2.5 and §2.5.1 (antenna interface, metal enclosures), §3.2 (NINA-W101/W102 pin assignment); ESP32-S3-WROOM-1 DS §1 "Module Overview" (antenna options).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RF-7"]`, or for one run with `--set RF-7.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RF-7.series_max` | 100 ohm | the largest series resistor an RF signal is followed through |
| `RF-7.parts_max` | 8 parts | the most parts in series an RF signal is followed through |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RF-7` reports on it.

### `rf-7_module_antenna`

<div class="berc-sheet" markdown>
![The test schematic rf-7_module_antenna](../../assets/schematics/rf-7_module_antenna.svg#only-light){ width="2571" }
![The test schematic rf-7_module_antenna](../../assets/schematics/rf-7_module_antenna-dark.svg#only-dark){ width="2571" }
</div>

```text
  error      RF-7 #tbd      U5.4 (RF_OUT) goes to AE2, but U5 is STM32WB5MMG, which has an antenna on the module: the RF pin is not for an external antenna
                            part AE2, pin U5.4
                            related: part U5
                            antenna = on the module (DS13252 section 3.4 p. 5, section 6.1 p. 10) (partdb builtin:st/stm32wb5mmg.toml STM32WB5MMG)
                            fix: the variant of the module with an RF pin, or no external antenna and the RF pin wired as the datasheet says
                            input in1:40d8fe0909976662
  error      RF-7 #ck9      U1.3 (ANT) goes to J2, but U1 is NINA-W102, which has an antenna on the module: the RF pin is not for an external antenna
                            part J2, pin U1.3
                            related: part U1
                            antenna = on the module (UBX-17065507 section 1.4.2 p. 7, table of pins p. 18) (partdb builtin:u-blox/nina-w10.toml NINA-W102)
                            fix: the variant of the module with an RF pin, or no external antenna and the RF pin wired as the datasheet says
                            input in1:40d8fe0909976662
```

<!-- berc:generated-end -->

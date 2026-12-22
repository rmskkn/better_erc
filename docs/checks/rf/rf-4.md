# `RF-4` Suggest an inline RF test connector

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7 |

**Missing:** paths through filters and baluns.

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The path from each antenna back to the radios that feed it, through matching networks and RF switches, and the connectors and test points on it.

**What it catches.** An antenna fed by a transmitting radio, with no coaxial switch connector, other connector or test point anywhere on the path.

**Why it matters.** Output power, frequency error, harmonics and sensitivity are measured over a cable, both at bring-up and in a certification lab. Without a test port the only access is a cable soldered onto the matching network, which changes what is measured. A switch connector disconnects the antenna while the probe is in, and passes the signal on otherwise.

**Example.** An ESP32-C3 board with a PCB antenna. Espressif asks for the load capacitors of the 40 MHz crystal to be tuned until the frequency offset, read on a spectrum analyzer, is within ±10 ppm. With a switch connector between the matching network and the antenna that takes one probe. Without it, every board measured needs rework.

**How to check.** From each antenna follow the signal through capacitors, inductors and resistors up to `series_max`, and through RF switches and amplifiers to their other ports. If a radio that transmits is reached, there must be a connector or a test point on one of the nets passed.

- The footprint of a connector that is not fitted counts, also behind a two-pin part that is not fitted.
- A connector at another port of an RF switch on the path counts.
- Not reported: a receiver, such as a GNSS module, and a module that radiates by itself.
- A path that ends at a coaxial connector has no antenna on the board and needs nothing.
- A path through a filter or a balun is not followed.

**Fix.** A switch connector in series between the radio's matching network and the antenna's, on the 50 Ω section. On a small board, the footprint of a coaxial connector behind a 0 Ω resistor that is fitted for the measurement instead of the one towards the antenna.

**References.** ESP32-C3 hardware design guidelines v1.8, crystal section p. 11 (frequency offset read with a spectrum analyzer) and RF tuning p. 12 to 14 (network analyzer at the matching circuit); Murata, [RF / Microwave Coaxial Connectors with Switch](https://www.murata.com/en-global/products/connector/switchconnector) (product overview).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RF-4"]`, or for one run with `--set RF-4.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RF-4.series_max` | 100 ohm | the largest series resistor an RF signal is followed through |
| `RF-4.parts_max` | 8 parts | the most parts in series an RF signal is followed through |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RF-4` reports on it.

### `rf-4_test_access`

<div class="berc-sheet" markdown>
![The test schematic rf-4_test_access](../../assets/schematics/rf-4_test_access.svg#only-light){ width="4410" }
![The test schematic rf-4_test_access](../../assets/schematics/rf-4_test_access-dark.svg#only-dark){ width="4410" }
</div>

```text
  suggestion RF-4 #adb      the RF path from U1.3 (ANT) to AE1 has no test connector: output power, frequency error and sensitivity cannot be measured over a cable
                            part AE1
                            related: pin U1.3
                            RF source = U1.3 (ANT) (derived RF pin of a radio by the part data or the pin's name)
                            fix: a coaxial switch connector in series between the radio's matching network and the antenna's, or the footprint of a coaxial connector on the path
  suggestion RF-4 #rbc      the RF path from U2.3 (ANT) to AE2 has no test connector: output power, frequency error and sensitivity cannot be measured over a cable
                            part AE2
                            related: pin U2.3
                            RF source = U2.3 (ANT) (derived RF pin of a radio by the part data or the pin's name)
                            fix: a coaxial switch connector in series between the radio's matching network and the antenna's, or the footprint of a coaxial connector on the path
```

RF-4 also fires on the test schematics of other checks: `rf-1_tuning_network`, `rf-2_pi_network`, `rf-3_dc_blocks`, `rf-7_module_antenna`, `rf-8_dc_feeds`, `rf-9_open_ports`.

<!-- berc:generated-end -->

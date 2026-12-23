# `CONN-5` High speed on a connector: a ground for each pair

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-2, VIEW-10 |

**Missing:** connectors whose numbering is not in the names; other pairs without a stated speed.

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** The contacts of connectors with a pinout of the board's own (generic symbols: headers, wire-to-board connectors, FPCs), the rows and columns in the footprint or symbol name, the names of nets and IC pins, and `speed` under `[nets]` in the project file.

**What it catches.** A high-speed differential pair, or a fast single line, on a connector or ribbon cable with no ground on a contact beside it.

**Why it matters.** In a connector the return current of a signal flows on the nearest ground pin. With grounds far away, the loop is large: it has inductance (ringing, ground bounce for all signals sharing that ground), it couples into the neighbours (crosstalk scales with the shared loop area), and it radiates. Interleaving signals and grounds is the cheapest fix there is and only possible while the pinout is still open.

**Example.** A 2×15 IDC header puts a ground next to each of four IO lines in the ribbon (pins 3/4, 5/6, 7/8, 9/10), but SCK on pin 16 runs between TX (15) and MOSI (17) with grounds two conductors away on 14 and 18. At 20-30 MHz SPI over a 30 cm ribbon that is where crosstalk shows up first.

**How to check.** A pair needs a ground when the name of one of its nets, or of an IC's pin on it, says PCIe, USB 3, SATA, HDMI, DisplayPort, SGMII or MIPI. Any other pair or single net needs one when the project file states a `speed` of `min_speed` (20 MHz, a chosen value) or more for it.

A ground is beside a line when it is on the next contact along the row, straight across the rows, or next in number, which is the next conductor of a ribbon cable. For a pair one ground beside either line is enough. All pairs and lines without one on a connector are one finding.

Not judged: connectors whose pins a standard fixes, connectors whose numbering the names do not give (more than two rows, two-row families without a numbering in the symbol name), and pairs of other kinds without a stated speed, USB 2.0 and Ethernet among them.

**Fix.** Signal-ground-signal or pair-ground-pair pinouts (G-S-S-G for differential); for ribbon cables every other conductor ground for fast lines; a connector made for the data rate when the pin count runs out.

**References.** Johnson & Graham §9.1 (mutual inductance and crosstalk in connectors), §9.8 (differential signalling through a connector), chapter 10 (§10.2 ribbon cable crosstalk); Ott §2.16 (ribbon cables).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."CONN-5"]`, or for one run with `--set CONN-5.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `CONN-5.min_speed` | 20000000 Hz | a net whose stated speed is at least this needs a ground beside it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CONN-5` reports on it.

### `conn-5_ground_per_pair`

<div class="berc-sheet" markdown>
![The test schematic conn-5_ground_per_pair](../../assets/schematics/conn-5_ground_per_pair.svg#only-light){ width="2637" }
![The test schematic conn-5_ground_per_pair](../../assets/schematics/conn-5_ground_per_pair-dark.svg#only-dark){ width="2637" }
</div>

```text
  warning    CONN-5 #49a    connector J1 has no ground beside /DSI_D1_P on pin 5 and /DSI_D1_N on pin 6: the return current takes a wide loop, which couples into the neighbours and radiates
                            net /DSI_D1_N, net /DSI_D1_P, part J1
                            related: pin J1.5, pin J1.6
                            fix: ground, pair, ground, pair, ground; for a single fast line a ground on the next contact
  warning    CONN-5 #jkp    connector J3 has no ground beside /SCK on pin 2: the return current takes a wide loop, which couples into the neighbours and radiates
                            net /SCK, part J3
                            related: pin J3.2
                            /SCK speed = 40 MHz (project conn-5_ground_per_pair.berc.toml nets."/SCK".speed)
                            fix: ground, pair, ground, pair, ground; for a single fast line a ground on the next contact
```

CONN-5 also fires on the test schematics of other checks: `hs-15_mipi_lane_parts`, `hs-9_choke_on_lanes`.

<!-- berc:generated-end -->

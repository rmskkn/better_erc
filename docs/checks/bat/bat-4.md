# `BAT-4` Primary cell with a path that can charge it

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-10, CFG-2 |

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** Batteries whose value, part number or description names a primary type (`CR2032`, `LR44`, alkaline), and the paths from regulators, chargers, power outputs and connectors into their positive terminal.

**What it catches.** A primary (non-rechargeable) cell, a lithium coin cell or alkaline cells, connected so that current can flow into it: wired straight to a rail it shares with another supply, diode-ORed with only the rail's diode, or on a charger.

**Why it matters.** Primary cells are not built to take charge current. A lithium coin cell may take on the order of a microampere of reverse current; more generates gas inside the cell, which can then leak, swell or burst. The fault only shows after weeks of operation, in the field.

**Example.** An RTC backup with a CR2032 whose positive terminal joins `+3V3` through one diode on the 3.3 V side only: whenever the board is on, 3.3 V drives current into the 3.0 V cell. Energizer's CR2032 sheet allows 1 µA of reverse charge; Maxell's warnings ask for a diode against charging plus a protective resistor that limits the current if the diode fails. An MCU backup pin with its own internal power switch (STM32 VBAT) is a different case: there the part does the switching.

**How to check.** Find the primary cells; follow every DC path backwards from the positive terminal, through resistors, ferrites, fuses and diodes in their forward direction. The check reports the nearest supply on such a path. A diode that blocks current into the cell ends the path, and so do a switch, a transistor's channel and an IC pin (an MCU's `VBAT` input).

**Not reported.** A cell or holder of no stated type, or one that names a rechargeable type (`LIR2032`, `ML1220`, Li-Ion); a path whose resistors keep the current below `reverse_current`; a converter that only the cell itself feeds; a connector on the cell's net without a diode between, since it may hand the cell's voltage out.

**Fix.** A low-leakage diode (silicon or low-reverse-current Schottky) in series with the cell plus a protective resistor, or a part with a dedicated backup input; never a charger on a primary cell.

**References.** CR2032 datasheet (Max Rev Charge 1 µA); Maxell CR warnings ("Never charge", diodes and protective resistor in memory and RTC backup); Wikipedia, Button cell.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BAT-4"]`, or for one run with `--set BAT-4.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BAT-4.reverse_current` | 0.000001 A | the charge current a primary cell may see, from the supply's voltage over the resistors on the way |
| `BAT-4.max_chain` | 6 | the most parts in series followed from a cell to a supply |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BAT-4` reports on it.

### `bat-4_primary_cells`

<div class="berc-sheet" markdown>
![The test schematic bat-4_primary_cells](../../assets/schematics/bat-4_primary_cells.svg#only-light){ width="2256" }
![The test schematic bat-4_primary_cells](../../assets/schematics/bat-4_primary_cells-dark.svg#only-dark){ width="2256" }
</div>

```text
  error      BAT-4 #f17     BT2 (CR2032) is a primary cell and is on +3V0 together with U2: nothing blocks a charge current into it
                            net +3V0, part BT2
                            related: part U2
                            BT2 type = CR2032 (sch bat-4_primary_cells.kicad_sch)
                            +3V0 voltage = 3 V (derived voltage from the net name)
                            fix: a low-leakage diode in series with the cell, its anode to the cell, and a resistor that limits the current if the diode fails
                            input in1:bb1d1a4481d422a9
  error      BAT-4 #4as     BT1 (CR2032) is a primary cell and takes current from +3V3 (U1) through D1: nothing blocks a charge current into it
                            net /VB1, part BT1
                            related: net +3V3, part D1, part U1
                            BT1 type = CR2032 (sch bat-4_primary_cells.kicad_sch)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            fix: a low-leakage diode in series with the cell, its anode to the cell, and a resistor that limits the current if the diode fails
                            input in1:bb1d1a4481d422a9
  error      BAT-4 #yxg     BT6 (CR2032) is a primary cell and takes current from +3V3 (U1) through D6 and R2: nothing blocks a charge current into it
                            net /VB6, part BT6
                            related: net +3V3, part D6, part R2, part U1
                            BT6 type = CR2032 (sch bat-4_primary_cells.kicad_sch)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            fix: a low-leakage diode in series with the cell, its anode to the cell, and a resistor that limits the current if the diode fails
                            input in1:bb1d1a4481d422a9
  error      BAT-4 #xqx     BT9 (CR2032) is a primary cell and takes current from +3V3 (U1) through D7: nothing blocks a charge current into it
                            net /VB9, part BT9
                            related: net +3V3, part D7, part U1
                            BT9 type = CR2032 (sch bat-4_primary_cells.kicad_sch)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            fix: a low-leakage diode in series with the cell, its anode to the cell, and a resistor that limits the current if the diode fails
                            input in1:bb1d1a4481d422a9
```

<!-- berc:generated-end -->

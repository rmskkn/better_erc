# `RATE-8` Temperature ranges that make no sense

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-5, CFG-2 |

**Missing:** parts rated by junction temperature.

**Data it needs:** graph, part classes, project file: intent.ambient.

<!-- berc:facts-end -->

**Looks at.** The ambient range the project states, the operating range of each part from the part database, and the dielectric code of ceramic capacitors.

**What it catches.** Parts on one board whose temperature ranges do not fit together or do not fit the product's range: some parts chosen for −55 to 125 °C while the ICs stop at 85 °C (paying for a range the board cannot use), or the reverse, a few commercial-range parts (0 to 70 °C, Y5V capacitors) on a board meant for −40 °C.

**Why it matters.** The board's range is the narrowest part's range. A single 0-70 °C part on an industrial board makes the whole product commercial; a Y5V capacitor rated −30 to +85 °C loses most of its capacitance at the ends of that range. The other direction costs money and hides the real limit: when most parts are rated to 125 °C, nobody notices the one 85 °C IC.

**Example.** An outdoor sensor specified for −40 °C with a Y5V (−30/+85 °C) bulk capacitor on the regulator's output: at −40 °C the capacitor is outside its rating and its capacitance has collapsed, and the regulator oscillates in winter. Or X7R capacitors (−55/+125 °C) everywhere, next to an MCU and a PHY rated −40 to 85 °C: the board is an 85 °C board, the X7R choice only buys bias and ageing margin.

**How to check.** State the product's range as `ambient` under `[intent]`; without it the check does not run. Each part whose ambient range in the part database does not cover it is reported, with one finding per part number. A class 2 or 3 ceramic capacitor counts with the range in its dielectric code (X5R −55 to 85 °C, Y5V −30 to 85 °C), with one finding per code.

The range is that of the air around the part, so self-heating needs a margin of its own. The check says nothing about a part whose datasheet rates only the junction temperature, about parts without a range in the part database, or about parts specified far wider than the rest.

**Fix.** Parts rated for the product's range; X7R or better for class 2 ceramics on industrial boards; state the product range in the project so the check has a target.

**References.** Wikipedia, Ceramic capacitor "Class 2 ceramic capacitors" (X7R −55/+125 °C, X5R −55/+85 °C, Y5V −30/+85 °C with +22/−82 % change); SPRA953 §6 (industrial and commercial temperature ranges).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-8` reports on it.

### `rate-8_temperature_ranges`

<div class="berc-sheet" markdown>
![The test schematic rate-8_temperature_ranges](../../assets/schematics/rate-8_temperature_ranges.svg#only-light){ width="2695" }
![The test schematic rate-8_temperature_ranges](../../assets/schematics/rate-8_temperature_ranges-dark.svg#only-dark){ width="2695" }
</div>

```text
  warning    RATE-8 #rzv    C1 and C2 (X5R) are specified for -55 °C to 85 °C, and the board has to work at -40 °C to 95 °C
                            part C1, part C2
                            X5R temperature range = -55 °C to 85 °C (sch rate-8_temperature_ranges.kicad_sch)
                            ambient = -40 °C to 95 °C (project rate-8_temperature_ranges.berc.toml intent.ambient)
                            fix: a part of a grade that covers the product's range, for a capacitor X7R or better
                            input in1:66b679f274eb8d19
  warning    RATE-8 #nf1    C4 (Y5V) is specified for -30 °C to 85 °C, and the board has to work at -40 °C to 95 °C
                            part C4
                            Y5V temperature range = -30 °C to 85 °C (sch rate-8_temperature_ranges.kicad_sch)
                            ambient = -40 °C to 95 °C (project rate-8_temperature_ranges.berc.toml intent.ambient)
                            fix: a part of a grade that covers the product's range, for a capacitor X7R or better
                            input in1:749a45a934c4a3ea
  warning    RATE-8 #y6z    U1 (DP83848CVV/NOPB) is specified for 0 °C to 70 °C, and the board has to work at -40 °C to 95 °C
                            part U1
                            DP83848CVV/NOPB temperature range = 0 °C to 70 °C (datasheet SNLS266E table 3-1 p. 4)
                            ambient = -40 °C to 95 °C (project rate-8_temperature_ranges.berc.toml intent.ambient)
                            fix: a part of a grade that covers the product's range, for a capacitor X7R or better
                            input in1:a525b0f2808e2153
  warning    RATE-8 #yae    U3 (AP22652AW6-7) is specified for -40 °C to 85 °C, and the board has to work at -40 °C to 95 °C
                            part U3
                            AP22652AW6-7 temperature range = -40 °C to 85 °C (datasheet DS41186 p. 4)
                            ambient = -40 °C to 95 °C (project rate-8_temperature_ranges.berc.toml intent.ambient)
                            fix: a part of a grade that covers the product's range, for a capacitor X7R or better
                            input in1:e76e8b8ed82e6c2f
```

<!-- berc:generated-end -->

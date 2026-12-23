# `SER-4` LVDS without terminators

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, IMP-10 |

**Missing:** receivers without `lvds_input` data; FPGA and processor inputs with on-die termination; sub-LVDS and M-LVDS.

**Data it needs:** graph, part classes, values, rails, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The input pairs of LVDS receivers, as the [part database](../../part-database.md) describes them (`lvds_input`), followed through chokes, ties and series resistors up to 47 Ω; the resistors between the two lines; other receivers on the pair with a termination inside.

**What it catches.** An LVDS pair at a receiver whose datasheet asks for an external termination, with no resistor of about that value between the lines, or one that is not fitted.

**Why it matters.** An LVDS driver is a current source of about 3.5 mA; the termination resistor turns it into the ±350 mV the receiver sees. Without it the current has no defined return, the line voltage floats up to the driver's compliance limit and the far end reflects every edge. Some designs "work" at low rates from the receiver's input capacitance, then fail with temperature or a longer cable.

**Example.** An FPGA (Artix-7, HR bank) receiving an LVDS camera link: the designer assumed `DIFF_TERM` would be set in the constraints, the firmware team did not set it, and the board has no 100 Ω footprint to fall back on. TI's design note states it plainly: termination at the far end of the interconnect is mandatory.

**How to check.** Take each receiver input from the part data, with the resistance its datasheet asks for. Search the ways between the two lines for that resistance, 20 % either side. A receiver with a resistor inside ends the pair for all receivers on it, and a resistor behind a jumper or a switch counts. Nothing is reported for an input that is open or that no IC or connector drives, for a pair that enters by one connector and leaves by another, and for a part without data. FPGA and processor inputs are not judged: their on-die termination is set in the bitstream or in firmware. Resistors in parallel count together. The 20 % is a chosen value.

**Fix.** A 100 Ω resistor across the pair, as close to the receiver pins as possible (fly-by when the receiver is more than ~2 cm away), or the receiver's internal termination, documented on the sheet. Never at the driver.

**References.** SN65LVDS2 data sheet (SLLS373M) §9.2.1.2.7 (Termination Resistor); DS90LV012A data sheet (SNLS141E) §6.2.1 (Termination); SLLA014 "Termination" (mandatory, 100 Ω, Figure 4) and "Stubs" (fly-by, Figure 5); HSDD chapter 6; Wikipedia, LVDS.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SER-4"]`, or for one run with `--set SER-4.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SER-4.tolerance` | 0.2 | how far outside the datasheet's range a resistance still counts as a termination, as a fraction |
| `SER-4.max_series` | 47 ohm | the largest resistor in series with a line that the line is followed through |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-4` reports on it.

### `ser-4_lvds_termination`

<div class="berc-sheet" markdown>
![The test schematic ser-4_lvds_termination](../../assets/schematics/ser-4_lvds_termination.svg#only-light){ width="3869" }
![The test schematic ser-4_lvds_termination](../../assets/schematics/ser-4_lvds_termination-dark.svg#only-dark){ width="3869" }
</div>

```text
  error      SER-4 #d61     LVDS input U1.1 (B) and U1.2 (A): no termination joins the two lines; without it the driver's current makes no defined voltage at the receiver
                            pin U1.1, pin U1.2
                            related: net /LV1_N, net /LV1_P, part U1
                            resistor U1 needs = 90 Ω to 110 Ω (partdb builtin:ti/sn65lvds2.toml SN65LVDS2)
                            fix: 100 Ω between the two lines, at the receiver's pins; at the last receiver when several share the pair
  error      SER-4 #5bq     LVDS input U4.3 (IN+) and U4.4 (IN-): no termination joins the two lines; R4 between the lines is not fitted; without it the driver's current makes no defined voltage at the receiver
                            pin U4.3, pin U4.4
                            related: net /LV4_N, net /LV4_P, part R4, part U4
                            resistor U4 needs = 90 Ω to 130 Ω (partdb builtin:ti/ds90lv012a.toml DS90LV012A)
                            fix: 100 Ω between the two lines, at the receiver's pins; at the last receiver when several share the pair
  error      SER-4 #7pr     LVDS input U7.1 (B) and U7.2 (A): no termination joins the two lines; without it the driver's current makes no defined voltage at the receiver
                            pin U7.1, pin U7.2
                            related: net /LV7_N, net /LV7_P, part U7
                            resistor U7 needs = 90 Ω to 110 Ω (partdb builtin:ti/sn65lvds2.toml SN65LVDS2)
                            fix: 100 Ω between the two lines, at the receiver's pins; at the last receiver when several share the pair
```

<!-- berc:generated-end -->

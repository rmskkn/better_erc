# `CLK-19` Crystal tolerance vs the interface that uses it

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-12, CFG-2 |

**Missing:** limits of USB high speed and CAN FD, the project's temperature range.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The stated frequency error of crystals, resonators and oscillators, and what the parts they clock ask for.

**What it catches.** A crystal whose total error (tolerance at 25 °C + stability over temperature + aging) exceeds what the interface clocked from it allows.

**Why it matters.** USB high speed allows ±500 ppm and full speed ±0.25 % (USB 2.0 §7.1.11); Ethernet's PHY budget is ±50 ppm in practice (the LAN8720A asks for about ±45 ppm tolerance plus stability, Table 5-13, under IEEE 802.3's ±100 ppm); radios are tighter (Espressif wants the ESP32's 40 MHz within ±10 ppm, ESP32 checklist); CAN FD needs more precision as the data phase gets faster (ISO 11898-1). A crystal picked for "MHz and footprint" often has ±30 ppm tolerance plus ±50 ppm over temperature.

**Example.** A 25 MHz crystal with ±30 ppm tolerance and ±50 ppm stability on a LAN8720A: up to 80 ppm plus aging, outside the PHY's budget; links work with most switches and fail with some at temperature.

**How to check.** better_erc (`erc_checks/src/clk/clk_19.rs`) takes each crystal and oscillator above 1 MHz and the parts it clocks, directly or through series parts. The error is what the crystal states: fields such as `Tolerance`, `Stability` and `Ageing`, else its part data (`CFG-5`), else the ppm or percent figures in its value and description, where a first figure counts as tolerance and a second as stability. A crystal's figures are added up. Of an oscillator's figures only the largest counts, since they overlap.

The limit is the part's own, `clock_error_max` for the total or `clock_tolerance_max` for the error at 25 °C, from the part database. An MCU that uses USB or CAN (`NET-12`) is also held to `usb_tolerance` or `can_tolerance`. A crystal that states no error is not judged, and a figure it leaves out counts as zero, so a finding never rests on a guess.

One crystal gives one finding, for the tightest limit it misses. The clock of an Ethernet PHY is reported by `ETH-9`, that of a radio by `RF-6`. The limits for USB high speed and for CAN FD at high bit rates are not known to the check: set the two settings lower where they apply.

The default of `usb_tolerance` is the full-speed limit of USB 2.0. That of `can_tolerance`, 0.5 %, is a chosen value: what CAN tolerates follows from the bit rate and the bit timing.

**Fix.** A tighter crystal, or a TCXO for radios and wide temperature.

**References.** USB 2.0 §7.1.11; LAN8720A §5.6, Table 5-13; ESP32 checklist (Clock Source); ISO 11898-1, *Road vehicles — Controller area network (CAN) — Part 1: Data link layer and physical signalling* (by title).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."CLK-19"]`, or for one run with `--set CLK-19.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `CLK-19.usb_tolerance` | 0.0025 | largest clock error of an MCU that uses USB, as a fraction: full speed (USB 2.0 section 7.1.11) |
| `CLK-19.can_tolerance` | 0.005 | largest clock error of an MCU that uses CAN, as a fraction; CAN FD and high bit rates need less |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-19` reports on it.

### `clk-19_crystal_tolerance`

<div class="berc-sheet" markdown>
![The test schematic clk-19_crystal_tolerance](../../assets/schematics/clk-19_crystal_tolerance.svg#only-light){ width="2420" }
![The test schematic clk-19_crystal_tolerance](../../assets/schematics/clk-19_crystal_tolerance-dark.svg#only-dark){ width="2420" }
</div>

```text
  warning    CLK-19 #na5    crystal Y1 may be off by ±5000 ppm at 25 °C, but USB of U1 at U1.5 (PD0-OSC_IN) and U1.6 (PD1-OSC_OUT) allows ±2500 ppm in total
                            part U1, part Y1
                            related: pin U1.5, pin U1.6
                            clock error allowed by USB of U1 = ±2500 ppm (derived CLK-19 default)
                            Y1 error, at 25 °C = ±5000 ppm (sch clk-19_crystal_tolerance.kicad_sch)
                            fix: a quartz crystal or oscillator inside the limit in place of this one
                            input in1:5afc55cdb5a0cf53
  warning    CLK-19 #35g    crystal Y3 may be off by ±8000 ppm (±5000 ppm at 25 °C, ±3000 ppm over temperature), but CAN of U3 at U3.5 (PD0-OSC_IN) and U3.6 (PD1-OSC_OUT) allows ±5000 ppm in total
                            part U3, part Y3
                            related: pin U3.5, pin U3.6
                            clock error allowed by CAN of U3 = ±5000 ppm (derived CLK-19 default)
                            Y3 error, at 25 °C = ±5000 ppm (sch clk-19_crystal_tolerance.kicad_sch)
                            Y3 error, over temperature = ±3000 ppm (sch clk-19_crystal_tolerance.kicad_sch)
                            fix: a quartz crystal or oscillator inside the limit in place of this one
                            input in1:f51aa8c2126f5091
```

<!-- berc:generated-end -->

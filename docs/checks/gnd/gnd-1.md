# `GND-1` Split grounds without an isolated circuit

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The named ground nets, the parts that join them (net ties, 0 Ω, closed jumpers, ferrites, inductors, fuses, ICs with a ground pin on each), and the isolators, isolated transceivers and converters, optocouplers and transformers that keep grounds apart.

**What it catches.** More than one ground net (`GND`, `AGND`, `PGND`, `GND_ISO`) joined on the board, where no isolator, isolated converter, optocoupler or transformer separates them: grounds that are split in the schematic for no functional reason.

**Why it matters.** A split ground only makes sense across a real isolation barrier. Without one, the two grounds are joined somewhere anyway (a 0 Ω, a regulator's pins, the chassis), and every signal that crosses between them returns through that one joint instead of right under its trace. The loop that forms radiates, picks up noise, and gives ground offsets in analog measurements: the split makes things worse than one solid plane.

**Example.** An isolated CAN FD to USB adapter has a real barrier, an isolated DC/DC and an isolated transceiver between the USB and the CAN ground, and the check stays quiet. A sensor board with an `AGND` for its ADC front-end, joined to `GND` only by a 0 Ω at the regulator while the ADC's SPI lines run from the MCU across the split, is the case it reports.

**How to check.** Put the grounds that parts join into one domain. A domain with two or more named grounds is a finding, with the parts that join them. Not counted: a chassis or earth net, a ground with fewer than `min_parts` parts of its own (a sense line), and two grounds that an optocoupler, transformer or isolated gate driver may keep apart. Grounds that nothing joins are [GND-3](gnd-3.md)'s.

The local ground of a single regulator is not reported either: the ground of its signal pins (`AGND`, `SGND`), with only the parts of that regulator on it (feedback divider, soft start, compensation), joined to its power ground at one point. A second IC on that ground or a second joint makes it a split again. `GND-3` leaves the same ground alone.

The default of `min_parts` is a chosen value, not a datasheet figure.

**Fix.** One ground plane, partitioned by placement (analog parts over the analog area, digital over the digital area), and no trace of one area routed through the other; split only across real isolation.

**References.** H. W. Ott, *Electromagnetic Compatibility Engineering*, Wiley 2009: 17.1 "Split ground planes" (pages 660 to 662, the loop of a trace that crosses the split), 17.2 (page 663, one partitioned plane), 17.4 "When should split ground planes be used?" (pages 668 and 669). TI SLYT512 "Grounding in mixed-signal systems demystified, Part 2", pages 1 and 2: a single partitioned plane is preferable. Analog Devices MT-031 "Grounding Data Converters and Solving the Mystery of AGND and DGND" explains the names: AGND and DGND of a converter say which part of the chip the pin serves, not which plane it goes to. Its advice to begin with split planes is not followed here.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."GND-1"]`, or for one run with `--set GND-1.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `GND-1.min_parts` | 2 parts | fewest fitted parts on a ground, those that join it to another left out, to count it as a ground of its own and not a sense line |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only GND-1` reports on it.

### `gnd-1_regulator_grounds`

<div class="berc-sheet" markdown>
![The test schematic gnd-1_regulator_grounds](../../assets/schematics/gnd-1_regulator_grounds.svg#only-light){ width="2273" }
![The test schematic gnd-1_regulator_grounds](../../assets/schematics/gnd-1_regulator_grounds-dark.svg#only-dark){ width="2273" }
</div>

```text
  warning    GND-1 #309     AGND_2, AGND_3 and GND are split but not isolated from each other, joined by NT2, NT3, R13, U2 and U3: every signal between their sides returns through that joint instead of under its own trace
                            net AGND_2, net AGND_3, net GND
                            related: part NT2, part NT3, part R13, part U2, part U3
                            fix: one ground net and one plane, with the analog and the digital parts in areas of their own; split only across an isolation barrier (Ott, Electromagnetic Compatibility Engineering, 17.1 to 17.4, pages 660 to 669; TI SLYT512, pages 1 and 2)
```

### `gnd-1_split_grounds`

<div class="berc-sheet" markdown>
![The test schematic gnd-1_split_grounds](../../assets/schematics/gnd-1_split_grounds.svg#only-light){ width="2014" }
![The test schematic gnd-1_split_grounds](../../assets/schematics/gnd-1_split_grounds-dark.svg#only-dark){ width="2014" }
</div>

```text
  warning    GND-1 #mvn     AGND and GND are split but not isolated from each other, joined by NT1: every signal between their sides returns through that joint instead of under its own trace
                            net AGND, net GND
                            related: part NT1
                            fix: one ground net and one plane, with the analog and the digital parts in areas of their own; split only across an isolation barrier (Ott, Electromagnetic Compatibility Engineering, 17.1 to 17.4, pages 660 to 669; TI SLYT512, pages 1 and 2)
```

<!-- berc:generated-end -->

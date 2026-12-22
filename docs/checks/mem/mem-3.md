# `MEM-3` SD / eMMC CLK with a pull-up, or CD / WP switch pins without one

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | easy, depends on netlist, NET-5 |

**Missing:** MCU pins the project marks as pulled (`CFG-2`).

**Data it needs:** graph, part classes, values, rails.

<!-- berc:facts-end -->

**Looks at.** SD socket pins by function, resistors to rails.

**What it catches.** A pull-up on the SD or eMMC clock line, and the opposite mistake: card-detect (CD) or write-protect (WP) switch contacts of a socket with no pull-up (or pull-down) at all.

**Why it matters.** CLK is always driven push-pull by the host; a pull-up does nothing useful there but adds load and a stub on the fastest line of the bus, and it is the usual sign that a resistor array was copied over all six lines. CD and WP are bare mechanical switches to ground or the shell: without a pull the input floats whenever the switch is open, so the firmware sees cards appear and vanish, or reads a write-protected card as writable.

**Example.** Two 4 × 10 kΩ resistor arrays pull up every line of an SD socket, CLK included. Or the opposite: a Hirose DM3AT socket's detect switch, open with no card, has no pull and leaves the MCU input floating. The intended pattern is 33 Ω in series on CLK with no pull-up there, and 10 kΩ on DET.

**How to check.** A resistor from the CLK net to a rail (not counting a series resistor); a socket pin whose function is CD, DET or WP with no resistor to a rail and no MCU pin that the project marks as pulled.

**Fix.** Remove the CLK pull-up (keep a 22-33 Ω series resistor at the host if needed); 10-100 kΩ pulls on CD and WP to the logic rail, matching the switch's other side (to ground or to the shell, see `MEM-5`).

**References.** ESP-IDF SD pull-ups (pull-ups on CMD and DATA only); Wikipedia, SD card "Write-protect notch".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MEM-3` reports on it.

### `mem-3_clk_and_detect_pulls`

<div class="berc-sheet" markdown>
![The test schematic mem-3_clk_and_detect_pulls](../../assets/schematics/mem-3_clk_and_detect_pulls.svg#only-light){ width="2894" }
![The test schematic mem-3_clk_and_detect_pulls](../../assets/schematics/mem-3_clk_and_detect_pulls-dark.svg#only-dark){ width="2894" }
</div>

```text
  warning    MEM-3 #cjr     switch contact J1.9 (DET_B) (/SD1_DET) has no pull: the input floats whenever the switch is open
                            net /SD1_DET, part J1, pin J1.9
                            fix: 10-100 kΩ to the logic rail (or to ground), matching the switch's other side (MEM-5)
  warning    MEM-3 #prs     clock J1.5 (CLK) (/SD1_CK) has a pull-up, R6: CLK is driven push-pull, the pull-up only adds load and a stub on the fastest line
                            part J1, part R6, pin J1.5
                            related: net /SD1_CK
                            fix: remove the CLK pull-up; keep a 22-33 Ω series resistor at the host if needed
```

<!-- berc:generated-end -->

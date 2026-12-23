# `DBG-13` No early power-fail signal on a board that writes storage (SD, eMMC, flash)

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on `NET-5`, `NET-7` |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** SD card sockets and eMMC with a controller on their command line, the regulators that make the controller's supply (`NET-5`), and what reads any rail in front of them: GPIOs, comparators, dividers, supervisor and power-good outputs.

**What it catches.** A controller that writes an SD card or eMMC and runs from a regulator, with nothing that tells it the input of that regulator is failing. One finding for the board. A board with a battery on the supply is left out, since its rail falls slowly. A NOR flash is not looked at: the netlist does not say whether the firmware writes to it.

**Why it matters.** A write cut by power loss corrupts a file system or a flash page; an SD card's internal controller can lose more than the block being written. The MCU's own brown-out reset comes too late: it fires when the rail is already sagging. Watching the input, upstream of the regulator and its bulk capacitance, gives milliseconds of warning: enough to finish a block and stop.

**Example.** A data logger writes to a microSD card and runs from PoE or bus power. A voltage comparator on both inputs tells the firmware early that power is gone, so it can stop writing to the card.

**How to check.** From the regulator that makes the controller's supply, go to its input. Look for a divider or series resistor from that rail, or from another input of the board, to a GPIO, a comparator or a supervisor. A lone resistor to a net that a connector, a switch or another active part shares is the pull-up of a signal and does not count. A flag of a part on such a rail that reaches the controller counts too. The controller's internal detector on VDD (STM32 PVD) and the power-good output of its own regulator do not count: both see the rail after it has started to fall.

**Fix.** A comparator or supervisor on the input with its output on an interrupt pin, enough bulk capacitance behind the regulator to hold up the time a write needs, and a power-loss-tolerant file system in the firmware.

**References.** AN5096 §1.2.2 (PVD, an internal detector on VDD); littlefs, *DESIGN.md* (power-loss resilience) ([github.com/littlefs-project/littlefs/blob/master/DESIGN.md](https://github.com/littlefs-project/littlefs/blob/master/DESIGN.md)).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-13` reports on it.

### `dbg-13_card_without_warning`

<div class="berc-sheet" markdown>
![The test schematic dbg-13_card_without_warning](../../assets/schematics/dbg-13_card_without_warning.svg#only-light){ width="2559" }
![The test schematic dbg-13_card_without_warning](../../assets/schematics/dbg-13_card_without_warning-dark.svg#only-dark){ width="2559" }
</div>

```text
  suggestion DBG-13 #my5    U1 writes J2 and nothing tells it that +5V fails: a write under way is cut when its own supply drops
                            part J2
                            related: net +5V, part U1
                            fix: a divider from the input to a comparator or ADC pin of the controller, or a supervisor on the input with its output on an interrupt pin, and enough capacitance behind it to finish a block
```

DBG-13 also fires on the test schematics of other checks: `mem-12_card_power`, `seq-3_card_supply`.

<!-- berc:generated-end -->

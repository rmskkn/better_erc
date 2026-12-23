# `RAIL-14` PGOOD output without a pull-up, or pulled to a rail that is not up

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-8 |

**Missing:** rails that are down for other reasons when the output is read (NET-8).

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** Each open-drain power-good pin of a fitted part, the pins that read its line, the resistors and other parts that lead from the line to a rail, and what makes that rail.

**What it catches.** A power-good output that something reads and nothing pulls up. Also a power-good output that enables a converter and is pulled up only to a rail that needs this converter.

**Why it matters.** An open-drain PG without a pull-up is always low (or floating): a sequencer waiting on it never releases the next rail, an MCU reads "power bad" forever. Pulled to the rail it is meant to sequence, it can never go high.

**Example.** An RT5760's PG goes only to a test point: fine as long as nothing uses it. If the BOM also allows the RT5760C/D, those have no PG pin at all (pin 6 is NC). Using PG later means both a pull-up and pinning the BOM to the A/B variants.

**How to check.** Look for a resistor from each PG or PGOOD line to a rail. The check follows the line through resistors, diodes, transistors and switches. It reports a line without a way to a rail if a controller's port, a logic input, a transistor's gate or base, or an input that must not be left open according to the part database reads it. `max_feed` (100 Ω) is a chosen value.

If the line enables a converter, the check follows the pull-up's rail back to its source. It reports the line if every such rail depends on that converter.

An output that nothing reads is fine. The check is quiet if the line has a connector, a module or an input on it whose internal pull is not known, and if the part database or the part's internals state a pull-up. A pull-up that only firmware turns on is not visible in a schematic: waive the finding with that reason. A pull-up rail that is switched off at run time for another cause is not judged, because the check knows no power states.

**Fix.** A pull-up (10-100 kΩ) to a rail that is up before PG is needed, usually the input or an always-on rail.

**References.** RT5760 pin description (PG: open drain with external pull-up), Table 1 PG Pin Status, Ordering Information.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-14"]`, or for one run with `--set RAIL-14.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-14.max_feed` | 100 Ω | the largest series resistor that still feeds a rail (an RC filter, a shunt) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-14` reports on it.

### `rail-14_power_good_pull_ups`

<div class="berc-sheet" markdown>
![The test schematic rail-14_power_good_pull_ups](../../assets/schematics/rail-14_power_good_pull_ups.svg#only-light){ width="2772" }
![The test schematic rail-14_power_good_pull_ups](../../assets/schematics/rail-14_power_good_pull_ups-dark.svg#only-dark){ width="2772" }
</div>

```text
  warning    RAIL-14 #mmq   U1.6 (PG) on /PG1 is open-drain with no pull-up, and U11.3 (PA0) reads it: nothing on the board drives it high
                            net /PG1, pin U1.6
                            related: pin U11.3
                            U1.6 = open-drain (sch rail-14_power_good_pull_ups.kicad_sch)
                            fix: a pull-up (10 to 100 kΩ) to a rail that is up before the line is read
  warning    RAIL-14 #2ez   U2.6 (PG) on /PG2 enables U3 and is pulled up only to +1V8, which needs U3: the line never goes high and U3 never starts
                            net /PG2, pin U2.6, pin U3.5
                            related: net +1V8
                            U2.6 = open-drain (sch rail-14_power_good_pull_ups.kicad_sch)
                            fix: pull the line up to a rail that is up before U3, such as its input
  warning    RAIL-14 #rac   U4.6 (PG) on /PG4 is open-drain with no pull-up, and U5.5 (EN) reads it: nothing on the board drives it high
                            net /PG4, pin U4.6
                            related: pin U5.5
                            U4.6 = open-drain (sch rail-14_power_good_pull_ups.kicad_sch)
                            fix: a pull-up (10 to 100 kΩ) to a rail that is up before the line is read
```

<!-- berc:generated-end -->

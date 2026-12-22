# `BOM-19` Odd one out within a circuit block

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-23, NET-24, RPT-6 |

**Missing:** series and maker; blocks other than the same value and job, dividers and gain networks.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following. **Folds in:** [`BOM-3`](bom-3.md).

<!-- berc:facts-end -->

**Looks at.** Two kinds of blocks. First, resistors or capacitors of one value and one job on one sheet: from rails of the same voltage to ground, or between a rail or ground and the signals of one IC. They are compared by case size, mount type, dielectric (capacitors) and tolerance (resistors). Second, feedback, reference and ADC input dividers and gain networks: the tolerances of their resistors.

**What it catches.** The one part that differs from all of its siblings, when there are at least `siblings_min` (2) of them and they are all alike: a 0402 among 0603 capacitors, a through-hole part among SMD ones, one X5R among X7R capacitors, one 0.1 % pull-up among 1 % ones. In a divider or gain network, the one resistor whose tolerance is more than `tolerance_ratio_max` (3) times wider or tighter than that of the others. The finding says what the difference costs. Not reported: a resistor larger than its siblings, which is chosen for its power or voltage; capacitors on rails of different voltage, which have different jobs; and a tolerance too wide for its role, which is `BOM-16`.

**Why it matters.** Parts of one block are chosen together; a part that differs from its siblings usually was not chosen but kept: from an earlier revision, a copied reference design, a library default. `BOM-3` finds the board-wide assembly mixes; a mix inside one block is a different signal, as a 0201 among 0402s is unremarkable on a board that uses both, but odd in a regulator whose other passives are all 0603.

**Example.** A regulator block with four 10 µF X7R 0805 output capacitors and one 10 µF X5R 0603 of another series: either the X5R one loses most of its capacitance at the rail voltage, or the other four could have been smaller.

**How to check.** Go through each sheet by value: list the capacitors of one value on one rail voltage, and the pull-ups, pull-downs and series resistors of one value on one IC. Compare case size, mount type, dielectric and tolerance, and look at any single part that differs. Then compare the tolerances inside each divider and gain network. If `BOM-3` reports the same part as a board-wide minority, the two are one finding (`also BOM-3`).

**Fix.** Bring the odd part in line with its siblings, or write on the sheet why it differs.

**References.** Catalogue `BOM-3`, `PAS-40`, `PAS-41`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BOM-19"]`, or for one run with `--set BOM-19.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BOM-19.siblings_min` | 2 | the fewest other parts of the same value and job, all alike, that make a different one odd |
| `BOM-19.tolerance_ratio_max` | 3 | how many times wider than the tightest a tolerance in one divider or gain network may be |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOM-19` reports on it.

### `bom-19_odd_one_out`

<div class="berc-sheet" markdown>
![The test schematic bom-19_odd_one_out](../../assets/schematics/bom-19_odd_one_out.svg#only-light){ width="1507" }
![The test schematic bom-19_odd_one_out](../../assets/schematics/bom-19_odd_one_out-dark.svg#only-dark){ width="1507" }
</div>

```text
  suggestion BOM-19 #0ch    C13 is THT where C11 and C12 of the same value and job are SMD: an extra soldering step (also BOM-3)
                            part C13
                            related: part C11, part C12
                            fix: the same kind of part as its siblings, or a note on the sheet that says why it differs
                            input in1:e3c298f8b518258b
  suggestion BOM-19 #xy7    C4 is 0603 where C1, C2 and C3 of the same value and job are 0805: less capacitance is left under DC bias; X5R where C1, C2 and C3 of the same value and job are X7R: another change over temperature
                            part C4
                            related: part C1, part C2, part C3
                            fix: the same kind of part as its siblings, or a note on the sheet that says why it differs
                            input in1:d81c561fde455151
  suggestion BOM-19 #t5w    R11 is ±0.1 % where R9 and R10 of the same value and job are ±1 %: a tighter tolerance than the others need
                            part R11
                            related: part R9, part R10
                            fix: the same kind of part as its siblings, or a note on the sheet that says why it differs
                            input in1:58a69b8b7ebad78d
  suggestion BOM-19 #v8f    R13 is ±1 % where R12 in the ADC input divider of U1 is ±0.1 %: the widest tolerance sets the accuracy
                            part R13
                            related: part R12, part U1
                            fix: the same kind of part as its siblings, or a note on the sheet that says why it differs
                            input in1:104b0af2cc1342bd
  suggestion BOM-19 #spf    R4 is 0402 where R1, R2 and R3 of the same value and job are 0603: less power and voltage allowed
                            part R4
                            related: part R1, part R2, part R3
                            fix: the same kind of part as its siblings, or a note on the sheet that says why it differs
                            input in1:92fbee4e90400376
```

<!-- berc:generated-end -->

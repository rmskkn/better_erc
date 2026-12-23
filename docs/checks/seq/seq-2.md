# `SEQ-2` Feedback or bootstrap loops: EN from the device's own output

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-5 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The active-high enable of each linear regulator, buck converter, buck-boost converter and load switch, and everything that can raise it: rails behind resistors, diodes, transistors and switches, and the supplies of the pins that drive it. Reported when all of them are the device's own output or rails made from that output alone.

**What it catches.** A regulator or switch whose enable (or UVLO, or power-good-gated input) is derived from its own output, directly or through a divider, a transistor or another regulator that itself needs that output.

**What it leaves out.** A boost converter, whose inductor and diode bring the input voltage to its output before it starts; a charger, whose battery may hold the output; and a switching converter whose kind is not known. An output that another source also feeds (through a diode, a jumper, a transistor or a resistor up to `max_feed`), an enable that a connector reaches, and an enable with an internal pull-up can start and are not reported.

**Why it matters.** At power-on the output is 0 V, so EN is low, so the output stays at 0 V: the board never starts. Sometimes it does start, from leakage or noise, which makes it worse: a board that boots on the bench and not in the field.

**Example.** A 3.3 V buck converter whose EN comes from a 100k/100k divider on `+3V3`, meant as an undervoltage lockout: the divider sits on the converter's output net instead of its input net. The converter never switches on.

**How to check.** For each regulator (pin roles from the library, `NET-7`), follow the EN net back through resistors and two-pin parts to every net that can raise it; if each is the regulator's own output rail or a rail only that output feeds (`NET-5`), report it. `max_feed` (100 Ω) is a chosen value.

**Fix.** Take EN from the input side (a divider on Vin for a UVLO, or tie it to Vin if allowed, `RAIL-15`) or from an upstream PG.

**References.** SLVA470 §1.2 (EN), §2 (EN and PG chains).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SEQ-2"]`, or for one run with `--set SEQ-2.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SEQ-2.max_feed` | 100 Ω | the largest series resistor through which another rail still feeds the output |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SEQ-2` reports on it.

### `seq-2_enable_loops`

<div class="berc-sheet" markdown>
![The test schematic seq-2_enable_loops](../../assets/schematics/seq-2_enable_loops.svg#only-light){ width="2659" }
![The test schematic seq-2_enable_loops](../../assets/schematics/seq-2_enable_loops-dark.svg#only-dark){ width="2659" }
</div>

```text
  error      SEQ-2 #c6qc    U2.3 (EN) is raised only by +3V3_A, its own output: U2 never starts
                            net +3V3_A, part U2
                            related: pin U2.3
                            U2.3 = enable, on when high (derived pin name `EN` on a regulator)
                            fix: the enable from the input side: a tie or a divider from the input supply, or an upstream power-good
                            input in1:665f84322eb77e9d
  error      SEQ-2 #8we     U1.3 (EN) is raised only by +3V3 through R1 and R2, its own output: U1 never starts
                            net +3V3, part U1
                            related: part R1, part R2, pin U1.3
                            U1.3 = enable, on when high (derived pin name `EN` on a regulator)
                            fix: the enable from the input side: a tie or a divider from the input supply, or an upstream power-good
                            input in1:275af02f7e5e0c99
  error      SEQ-2 #13b     U3.3 (EN) is raised only by +1V8 through R3, which needs its own output +5V: U3 never starts
                            net +5V, part U3
                            related: net +1V8, part R3, pin U3.3
                            U3.3 = enable, on when high (derived pin name `EN` on a regulator)
                            fix: the enable from the input side: a tie or a divider from the input supply, or an upstream power-good
                            input in1:eb43288418df7331
```

SEQ-2 also fires on the test schematics of other checks: `logic-5_waiting_controllers`, `rail-14_power_good_pull_ups`.

<!-- berc:generated-end -->

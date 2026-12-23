# `BKF-3` Backfeed through a MOSFET body diode in a translator

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-8, NET-4, NET-10 |

**Missing:** integrated pass-gate translators.

**Data it needs:** graph, part classes, values, rail voltages, pin roles, power states, signal following.

<!-- berc:facts-end -->

**Looks at.** Which rails can be off while others are on, the MOSFETs between two signal lines with their body diodes, and what makes the lines on both sides high.

**What it catches.** A discrete pass-transistor translator (a BSS138 per line) whose body diode conducts from the powered side into the off side's rail through that side's pull-ups.

**Why it matters.** The BSS138 shifter isolates a powered-down *low* side well: gate at 0 V, FET off, body diode reverse-biased. It does not isolate a powered-down *high* side: the low side's pull-up drives the source high, the body diode (source to drain in an N-channel FET) conducts into the high-side bus, and the high-side pull-up carries that current into the dead rail.

**Example.** A 3.3 V MCU with a BSS138 shifter to a 5 V sensor bus whose `+5V_SENS` rail is switched off: SDA idles high on the 3.3 V side, so the 5 V bus and, through its 4.7 kΩ pull-ups, the sensor rail are lifted towards 3 V.

**How to check.** Take each MOSFET between two signal lines whose gate is on a rail, directly or through a resistor. The body diode of an N-channel transistor points from its source to its drain. A backfeed exists when an output or a pull-up to a rail that is on holds the source side high while the pull-up on the drain side goes to a rail that is off then. The current is the high level less 0.7 V over the resistance on both sides, reported above `off_current_max` (100 µA). The transistors between one pair of rails are one finding. An integrated pass-gate translator such as the PCA9306 is not judged.

**Fix.** Switch the pull-ups with the rail they belong to, use a translator with Ioff on both ports, or keep the high-side rail on whenever the low side is.

**References.** AN10441 §2.1 "Connecting devices with different logic levels" (the drain-substrate diode), §2.1.1 "Operation of the level shifter"; catalogue `I2C-18`, `I2C-19`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BKF-3"]`, or for one run with `--set BKF-3.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BKF-3.off_current_max` | 0.0001 A | the current a line may push into a rail that is off: the leakage that logic with Ioff is allowed |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BKF-3` reports on it.

### `bkf-3_translator_body_diodes`

<div class="berc-sheet" markdown>
![The test schematic bkf-3_translator_body_diodes](../../assets/schematics/bkf-3_translator_body_diodes.svg#only-light){ width="2659" }
![The test schematic bkf-3_translator_body_diodes](../../assets/schematics/bkf-3_translator_body_diodes-dark.svg#only-dark){ width="2659" }
</div>

```text
  error      BKF-3 #b2k     +3V3_A is off when U2.3 (PA0) switches off U3.3 (EN): the body diodes of the translator Q1 and Q2 then pass the high level of the +3V3 side on, and its pull-ups feed +3V3_A with up to 276.596 µA a line
                            net +3V3, net +3V3_A
                            related: net /H_1, net /H_2, net /L_1, net /L_2, part Q1, part Q2, part U2, part U3, pin U2.3, pin U3.3
                            +3V3_A off = U2.3 (PA0) switches off U3.3 (EN) (derived power state `+3V3_A off`)
                            +3V3 voltage = 3.3 V (sch bkf-3_translator_body_diodes.kicad_sch)
                            off_current_max = 100 µA (derived BKF-3 default)
                            fix: the high side's rail on whenever the low side is, or a translator with Ioff on both ports
                            input in1:588303abcf8d96b0
```

BKF-3 also fires on the test schematics of other checks: `lvl-15_mosfet_on_fast_lines`.

<!-- berc:generated-end -->

# `RAIL-21` Total output capacitance outside the stable range after DC-bias derating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, RPT-1 |

**Missing:** ceramics without a bias curve count only as an upper bound; the load current during start-up.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data, passive technology.

<!-- berc:facts-end -->

**Looks at.** The capacitors at each regulator's output, their DC-bias curves and the output voltage; the regulator's range of output capacitance, soft-start time and switch current limit.

**What it catches.** A regulator whose output capacitance, summed over the rail and derated for DC bias, falls outside the range the datasheet gives for stability, or is more than its soft start and current limit can charge.

**Why it matters.** Class II ceramics lose capacitance with applied voltage: a 10 µF 0603 X5R at 5 V is roughly 4 µF, a Y5V far less. The design "has 22 µF" on paper and is at the edge of stability in reality. At the other end, every downstream decoupling capacitor adds to the regulator's output: a rail with 500 µF on it may never finish soft start before the current limit or the hiccup timer kicks in.

**Example.** An LT3080 at 5 V with a 16 V 10 µF Y5V as its only output capacitor: 1-2 µF effective, below its 2.2 µF minimum. On the high side, a 1 A buck with 470 µF of downstream bulk and 1 ms soft start needs 1.55 A (470 µF × 3.3 V / 1 ms) on top of the load.

**How to check.** `RPT-1` (capacitance per net derated at working voltage, from MPN or case and rating), compared with the datasheet's minimum and maximum output capacitance; C · Vout / tSS against the current limit. `max_series` (10 Ω) is a chosen value.

better_erc (`erc_checks/src/rail/rail_21.rs`) adds up the capacitors from the output to ground, those behind a ferrite bead or a resistor up to 10 Ω (`max_series`) too, at the output's voltage. A ceramic capacitor loses what the curve of its order code says (`[part.bias]` in a [part file](../../part-database.md)); class 1 ceramics and other technologies keep their value. There are three findings:

- The capacitors keep less than the `output_cap_effective` minimum of the part data. A ceramic without a curve counts with its rated value, the most it can have. A linear regulator with too little rated capacitance is `RAIL-8`'s.
- They keep more than the maximum of `output_cap_effective`, or of `output_cap` where that is missing. Here a ceramic without a curve counts as nothing.
- A buck converter with a fixed `soft_start_time` needs more current to charge them in that time than its `switch_limit`, before any load.

A minimum that the datasheet states for the rated value (`output_cap`) already allows for the bias and is not compared.

**Fix.** Larger case or higher-rated capacitors, X7R over Y5V; a longer soft start or a load switch to separate the bulk from the regulator.

**References.** LT3080 "Stability and Output Capacitance" (Figure 2, Figure 3); SLVA477 §7 (output capacitor selection); AP64060 data sheet, DS44123, electrical characteristics (p. 5); TPS61023 data sheet, SLVSF14B, recommended operating conditions, effective output capacitance (p. 4).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-21"]`, or for one run with `--set RAIL-21.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-21.max_series` | 10 Ω | the largest resistor between the output and a capacitor that still belongs to the output |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-21` reports on it.

### `rail-21_derated_output_caps`

<div class="berc-sheet" markdown>
![The test schematic rail-21_derated_output_caps](../../assets/schematics/rail-21_derated_output_caps.svg#only-light){ width="2755" }
![The test schematic rail-21_derated_output_caps](../../assets/schematics/rail-21_derated_output_caps-dark.svg#only-dark){ width="2755" }
</div>

```text
  warning    RAIL-21 #vhy   U3 is stable with up to 40 µF at its output +1V8_C, and C31, C32 and C33 have at least 56.5 µF at 1.8 V
                            net +1V8_C, part U3
                            related: part C31, part C32, part C33
                            C31 capacitance under bias = 18.8 µF of 22 µF (23GBB06 DC bias characteristic p. 2, typical, read from the graph) (partdb builtin:taiyo-yuden/mk.toml LMK212BBJ226MG bias)
                            C32 capacitance under bias = 18.8 µF of 22 µF (23GBB06 DC bias characteristic p. 2, typical, read from the graph) (partdb builtin:taiyo-yuden/mk.toml LMK212BBJ226MG bias)
                            C33 capacitance under bias = 18.8 µF of 22 µF (23GBB06 DC bias characteristic p. 2, typical, read from the graph) (partdb builtin:taiyo-yuden/mk.toml LMK212BBJ226MG bias)
                            +1V8_C voltage = 1.8 V (derived voltage from the net name)
                            U3 highest output capacitance = 40 µF (datasheet SLVSEC6D section 7.3 p. 6)
                            fix: less capacitance at the output, or a load switch in front of the part of the rail that holds most of it
                            input in1:b47a7821e6a47bc5
  warning    RAIL-21 #eb4   U1 needs at least 4 µF at its output +5V_A to be stable, and C11 and C12 rated 4.4 µF together keep no more than 3.41 µF at 4.95 V
                            net +5V_A, part U1
                            related: part C11, part C12
                            C11 capacitance under bias = 1.7 µF of 2.2 µF (16R2A03 DC bias characteristic p. 2, typical, read from the graph) (partdb builtin:taiyo-yuden/mk.toml UMK212BB7225KG bias)
                            C12 capacitance under bias = 1.7 µF of 2.2 µF (16R2A03 DC bias characteristic p. 2, typical, read from the graph) (partdb builtin:taiyo-yuden/mk.toml UMK212BB7225KG bias)
                            +5V_A voltage = 4.95 V (derived the reference of U1 (partdb builtin:ti/tps61023.toml TPS61023) through its divider R11, R12)
                            U1 least effective output capacitance = 4 µF (datasheet SLVSF14B table 6.3 p. 4)
                            fix: more capacitors, or ones of a larger case or a higher voltage rating, which lose less with the bias
                            input in1:c29eb95863865662
  warning    RAIL-21 #6f0r  U5 raises +5V_E to 5 V in 1 ms: to charge C51 and C52 takes 2.4 A, more than the 1.3 A its switch gives, so it starts in current limit
                            net +5V_E, part U5
                            related: part C51, part C52
                            C51 capacitance under bias = 9.46 µF of 22 µF (23GBB06 DC bias characteristic p. 2, typical, read from the graph) (partdb builtin:taiyo-yuden/mk.toml LMK212BBJ226MG bias)
                            C52 capacitance under bias = 470 µF of 470 µF (derived its rated value: the bias takes nothing off this kind)
                            +5V_E voltage = 5 V (derived the reference of U5 (partdb builtin:diodes/ap64060.toml AP64060) through its divider R51, R52)
                            U5 soft-start time = 1 ms (datasheet DS44123 p. 5)
                            U5 switch current limit = 1.3 A (datasheet DS44123 p. 5)
                            fix: less capacitance at the output, a load switch in front of the part of the rail that holds most of it, or a converter whose soft-start time can be set
                            input in1:2fc8768bc432c250
```

<!-- berc:generated-end -->

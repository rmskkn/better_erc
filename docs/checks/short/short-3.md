# `SHORT-3` Non-DNM part shunting another mounted part

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist (DNP flags per variant |

**Data it needs:** graph, part classes, values, fitted parts.

<!-- berc:facts-end -->

**Looks at.** The netlist, fitted / not fitted per variant.

**What it catches.** Two mounted parts in parallel where one of them only makes sense when the other is not fitted: a 0 Ω link across a resistor, a jumper across a ferrite, two option resistors that select two sources and are both fitted.

**Why it matters.** Assembly options are drawn in parallel on purpose, with one of them DNP. When both are fitted, the option collapses: the 0 Ω shorts the filter resistor, or two selector resistors tie two rails or two signals together. It happens when variants are kept by hand and one BOM forgets the DNP.

**Example.** Two 0 Ω resistors bypass a TXS0102 level shifter as an assembly option and are DNP in every variant, but a BOM export that ignores variants lists them as fitted. Fitted, they short the shifter's A and B sides: a 1.8 V rail tied to 3.3 V MCU pins.

**How to check.** For parts whose terminal sets are on the same pair of nets, count the ones fitted in the current variant; a 0 Ω, jumper or switch parallel to another fitted part is a finding.

**Fix.** Mark the option DNP in every variant that does not use it, and generate BOMs from the variants, not from the base flags.

**References.** Catalogue `BOM-13` (variant BOMs from the base DNP flags).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SHORT-3` reports on it.

### `short-3_fitted_options`

<div class="berc-sheet" markdown>
![The test schematic short-3_fitted_options](../../assets/schematics/short-3_fitted_options.svg#only-light){ width="2729" }
![The test schematic short-3_fitted_options](../../assets/schematics/short-3_fitted_options-dark.svg#only-dark){ width="2729" }
</div>

```text
  error      SHORT-3 #ya6   R5 and R6 are both fitted and join +3V3 and +5V through /SEL
                            net +3V3, net +5V, net /SEL, part R5, part R6
                            fix: fit one of the two selector options per variant, mark the other DNP
  error      SHORT-3 #10f   R2 (0 Ω) is fitted across R1, which it shorts out (/FILT_IN to /FILT_OUT)
                            net /FILT_IN, net /FILT_OUT, part R1, part R2
                            fix: mark the option DNP in every variant that does not use it, and make BOMs from the variants
```

SHORT-3 also fires on the test schematics of other checks: `boot-11_late_straps`, `clk-6_reset_buttons`, `draw-56_whole_part`, `gnd-1_regulator_grounds`, `gnd-1_split_grounds`, `gnd-3_split_ground_joints`, `gnd-5_parts_across_barrier`, `io-18_button_debounce`, `io-7_button_pulls`, `lay-10_large_pad_paste`, `mux-4_reset_pin_as_gpio`, `rate-29_zero_ohm_current`, `short-4_low_resistance`.

<!-- berc:generated-end -->

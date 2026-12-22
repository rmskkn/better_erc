# `RAIL-17` Regulator configuration pins floating where the datasheet says tie them

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The configuration pins of regulators and load switches (MODE, SYNC, FREQ, RT, VSEL and similar) with nothing on their net that sets a level: no rail, ground, resistor, driving pin or connector. Reported where the part data says that the pin must not be left open.

**What it catches.** A MODE, SYNC, FREQ, FPWM or VSEL pin on a single-pin net when the datasheet says to tie it high or low (or allows floating only for some options).

**What it leaves out.** A part without data, a pin whose data does not say what an open pin does, and a pin with an internal pull. An open enable is `RAIL-24`'s.

**Why it matters.** A floating CMOS configuration input picks a mode at random, per board and per temperature: one unit runs in PFM with its light-load ripple, the next in forced PWM; a VSEL picks the output voltage.

**Example.** A buck with a MODE pin (high = forced PWM, low = PFM) left open because an older sibling had an internal pull-down: on the part fitted, the pin drifts, the converter changes between PFM and PWM from board to board, and the light-load ripple on the ADC rail with it.

**How to check.** Nets of configuration pins (`NET-7` role) with nothing on them but capacitors, test points and other inputs, where the part data forbids an open pin and gives no internal pull.

**Fix.** Tie to the level the design wants, or through a 0 Ω option for both.

**References.** TPS62840 pin functions (MODE: "It must be terminated"); LM61460-Q1 pin functions (RT); RT5760 Ordering Information (the operating mode is fixed by the part option there, not a pin: one reason the same check must read the part data).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-17` reports on it.

### `rail-17_open_mode_pins`

<div class="berc-sheet" markdown>
![The test schematic rail-17_open_mode_pins](../../assets/schematics/rail-17_open_mode_pins.svg#only-light){ width="2645" }
![The test schematic rail-17_open_mode_pins](../../assets/schematics/rail-17_open_mode_pins-dark.svg#only-dark){ width="2645" }
</div>

```text
  error      RAIL-17 #h03   U1.6 (MODE) of TPS62840DLCR is open, and its datasheet requires a defined level or part on it
                            pin U1.6
                            open pin = not allowed (SLVSEC6D section 7.1 p. 6, section 7.5 p. 7, open pin p. 5) (partdb builtin:ti/tps62840.toml TPS62840)
                            fix: the level or the part the datasheet gives for the wanted setting
                            input in1:7801686c82f1cd0a
  error      RAIL-17 #1zw   U2.6 (RT) of LM61460AASQRJRRQ1 is open, and its datasheet requires a defined level or part on it
                            pin U2.6
                            open pin = not allowed (SNVSB70F table 8.1 p. 5, open pin p. 4) (partdb builtin:ti/lm61460-q1.toml LM61460-Q1)
                            fix: the level or the part the datasheet gives for the wanted setting
                            input in1:7801686c82f1cd0a
  error      RAIL-17 #xxn   U5.6 (MODE) of TPS62840DLCR is open, and its datasheet requires a defined level or part on it
                            pin U5.6
                            open pin = not allowed (SLVSEC6D section 7.1 p. 6, section 7.5 p. 7, open pin p. 5) (partdb builtin:ti/tps62840.toml TPS62840)
                            fix: the level or the part the datasheet gives for the wanted setting
                            input in1:7801686c82f1cd0a
```

RAIL-17 also fires on the test schematics of other checks: `rail-16_soft_start_and_timing`.

<!-- berc:generated-end -->

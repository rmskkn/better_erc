# `DEC-3` STM32 VCAP pins need 2.2 µF ceramic caps

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The VCAP pins (VCAP, VCAP1, VCAP2) for which the MCU's entry in the part data requires a capacitor, the capacitors to ground on each of their nets, and what else supplies the net. An MCU without an entry is not checked.

**Split.** Five checks read the parts a datasheet requires at a pin, and each requirement belongs to one of them: bootstrap capacitors to `RAIL-10`; capacitors and resistors at soft-start, compensation and timing pins to `RAIL-16`; VCAP capacitors of an MCU to `DEC-3`; other capacitors to `DEC-5`; other resistors to `DEC-13`.

**What it catches.** A VCAP net without a ceramic capacitor to ground, with less than `value_share_min` (0.8: the STM32H743 datasheet, for one, allows ±20 % on 2.2 µF) of the typical value, or wired to VDD, directly or through 0 Ω. Where another regulator or the MCU's own switching converter supplies the net, only the datasheet's minimum for that case applies.

**Why it matters.** VCAP is the output of the MCU's internal core regulator. The regulator is stable only with the specified low-ESR capacitor; without it the core supply oscillates or collapses, and the MCU does not start, resets at random or cannot be programmed. Treating VCAP as "another VDD" and putting 100 nF on it is the classic mistake.

**Example.** STM32F407 in LQFP100 with VCAP1 and VCAP2 each on 100 nF: the core regulator is unstable. AN4488 asks for 2 × 2.2 µF, ESR below 2 Ω (or one 4.7 µF below 1 Ω where only VCAP1 exists); with BYPASS_REG tied high the VCAP pins instead take the external core supply with 100 nF each.

**How to check.** Each net with a VCAP pin must carry the capacitance of the MCU's entry to ground. VCAP pins joined to one net are judged together. More capacitance than the typical value is not reported.

**Fix.** The datasheet value, X5R/X7R ceramic, next to the pin.

**References.** STM32H743 datasheet DS12110, table 15 (VCAP operating conditions); AN4488 §2.2 (VCAP with the regulator on), §9.3 (VCAPs in the troubleshooting list).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DEC-3"]`, or for one run with `--set DEC-3.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DEC-3.value_share_min` | 0.8 | the smallest capacitance accepted at a VCAP pin, as a share of the datasheet's typical value |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DEC-3` reports on it.

### `dec-3_stm32_vcap`

<div class="berc-sheet" markdown>
![The test schematic dec-3_stm32_vcap](../../assets/schematics/dec-3_stm32_vcap.svg#only-light){ width="3590" }
![The test schematic dec-3_stm32_vcap](../../assets/schematics/dec-3_stm32_vcap-dark.svg#only-dark){ width="3590" }
</div>

```text
  error      DEC-3 #c4f     U4.48 (VCAP) and U4.73 (VCAP) is wired to +3V3, the MCU's VDD: VCAP is the output of its core regulator
                            net +3V3, pin U4.48, pin U4.73
                            required at VCAP = a capacitor of 2.2 µF to ground (DS12110 table 114 p. 211, 100 nF where the regulator is bypassed) (partdb builtin:st/stm32h743.toml STM32H743)
                            fix: the datasheet's capacitor from each VCAP pin to ground, an X5R or X7R ceramic next to the pin
                            input in1:de24f09834199063
  error      DEC-3 #d6t     U8.48 (VCAP) and U8.73 (VCAP) is wired to +3V3, the MCU's VDD: VCAP is the output of its core regulator
                            net +3V3, pin U8.48, pin U8.73
                            required at VCAP = a capacitor of 2.2 µF to ground (DS12110 table 114 p. 211, 100 nF where the regulator is bypassed) (partdb builtin:st/stm32h743.toml STM32H743)
                            fix: the datasheet's capacitor from each VCAP pin to ground, an X5R or X7R ceramic next to the pin
                            input in1:de24f09834199063
  error      DEC-3 #svx     C4 at U2.73 (VCAP): 100 nF; the datasheet asks for a capacitor of 2.2 µF to ground
                            part C4, pin U2.73
                            required at VCAP = a capacitor of 2.2 µF to ground (DS12110 table 114 p. 211, 100 nF where the regulator is bypassed) (partdb builtin:st/stm32h743.toml STM32H743)
                            C4 = 100 nF (sch dec-3_stm32_vcap.kicad_sch)
                            fix: the datasheet's capacitor from each VCAP pin to ground, an X5R or X7R ceramic next to the pin
                            input in1:e9dcb62637d1289d
  error      DEC-3 #jff     C9 at U7.73 (VCAP_2): 100 nF; the datasheet asks for a capacitor of 2.2 µF to ground
                            part C9, pin U7.73
                            required at VCAP2 = a capacitor of 2.2 µF to ground (AN4488 section 2.2 p. 9, 100 nF where the regulator is bypassed p. 7) (partdb builtin:st/stm32f405-407.toml STM32F405, STM32F407)
                            C9 = 100 nF (sch dec-3_stm32_vcap.kicad_sch)
                            fix: the datasheet's capacitor from each VCAP pin to ground, an X5R or X7R ceramic next to the pin
                            input in1:e9dcb62637d1289d
  error      DEC-3 #rw2     U3.73 (VCAP) is connected to nothing; the datasheet asks for a capacitor of 2.2 µF to ground
                            pin U3.73
                            required at VCAP = a capacitor of 2.2 µF to ground (DS12110 table 114 p. 211, 100 nF where the regulator is bypassed) (partdb builtin:st/stm32h743.toml STM32H743)
                            fix: the datasheet's capacitor from each VCAP pin to ground, an X5R or X7R ceramic next to the pin
                            input in1:de24f09834199063
```

<!-- berc:generated-end -->

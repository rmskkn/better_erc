# `RATE-11` Supply pin voltage outside the part's range

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7, CFG-5 |

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, part data.

<!-- berc:facts-end -->

**Looks at.** The voltage of the rail at each supply pin, from the project file, the regulator that makes it or its name, and the part's operating range and absolute maximum from the part database. Regulators are left to `RATE-12`.

**What it catches.** A part whose supply pin sits on a rail outside its operating range (it may not work) or above its absolute maximum (it gets damaged): a 3.3 V rail into a 1.8 V-only part, a 5 V rail into a 3.6 V-maximum part.

**Why it matters.** It is one of the most basic errors, and still common, because the netlist does not carry voltages and the part's range lives in its datasheet. It hides in parts with many variants (the same flash in 1.8 V and 3.3 V versions), in nets whose names do not tell the truth, and in reused blocks moved to a board with different rails.

**Example.** B153A and B200A both have a "1V8" LDO that is a TLV70233, a fixed 3.3 V part: the `+1V8_LDO` net is really about 3.2 V. On B153A it is the low option of the voltage for the target's SBU lines, so a 1.8 V target would see 3.2 V. On B200A the flash is a 2.7-3.6 V part on 3.3 V, correct, but its BOM datasheet link points at the 1.8 V variant: a check reading that range would have flagged it, and a buyer following the link could order a part that 3.3 V would destroy.

**How to check.** The voltage is taken between the supply pin and the part's own ground, by the regulator's real output where that differs from the net's name. The limits are those of the pin where the part database states them, else those of the part's supply input. The severity depends on what is exceeded:

| Rail | Severity |
|---|---|
| Can go above the absolute maximum | error |
| Can go above the operating range only | warning |
| Nominal voltage below the operating range | error |
| Only the low end of its range below the operating range | warning |

A load switch counts as a part here, since it makes no voltage. A part without limits in the part database, without a ground pin or on a rail of unknown voltage is not judged.

**Fix.** The right part variant or the right rail; fix the regulator (TLV70218 for 1.8 V in the B153 and B200 rev B change lists).

**References.** B153A and B200A schematic review notes (TLV70233 on `+1V8_LDO`, flash datasheet link); B153 and B200 rev B change lists.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-11` reports on it.

### `rate-11_supply_range`

<div class="berc-sheet" markdown>
![The test schematic rate-11_supply_range](../../assets/schematics/rate-11_supply_range.svg#only-light){ width="2244" }
![The test schematic rate-11_supply_range](../../assets/schematics/rate-11_supply_range-dark.svg#only-dark){ width="2244" }
</div>

```text
  error      RATE-11 #jdf   U3 (BY25Q40BS) VCC gets as little as 1.8 V from +1V8, below its operating minimum of 2.7 V
                            net +1V8, part U3
                            +1V8 voltage = 1.8 V (derived voltage from the net name)
                            operating minimum = 2.7 V (BY25Q40BS section 8.2 p. 69) (partdb builtin:byte-semi/by25q40bs.toml BY25Q40BS)
                            fix: a part made for this rail, or the rail the part is made for; where the rail stays within the part's range, state its voltage under `[nets]` in the project file
                            input in1:b84f8f4dd4aa0911
  error      RATE-11 #jyq   U1 (BY25Q40BS) VCC gets up to 5 V from +5V, above its absolute maximum of 4 V
                            net +5V, part U1
                            +5V voltage = 5 V (derived voltage from the net name)
                            absolute maximum = 4 V (BY25Q40BS section 8.1 p. 69) (partdb builtin:byte-semi/by25q40bs.toml BY25Q40BS)
                            fix: a part made for this rail, or the rail the part is made for; where the rail stays within the part's range, state its voltage under `[nets]` in the project file
                            input in1:164a4b35f739eaa7
  warning    RATE-11 #pgk   U5 (SN74LVC1G17DBVR) VCC gets up to 6 V from +6V, above its operating maximum of 5.5 V
                            net +6V, part U5
                            +6V voltage = 6 V (derived voltage from the net name)
                            operating maximum = 5.5 V (SCES351Y table 5.3 p. 5) (partdb builtin:ti/sn74lvc1g17.toml SN74LVC1G17)
                            fix: a part made for this rail, or the rail the part is made for; where the rail stays within the part's range, state its voltage under `[nets]` in the project file
                            input in1:01c05464af619fae
  warning    RATE-11 #xej   U4 (BY25Q40BS) VCC gets as little as 2.4 V from +VBAT, below its operating minimum of 2.7 V
                            net +VBAT, part U4
                            +VBAT voltage = 2.4 V to 3.3 V (project rate-11_supply_range.berc.toml nets."+VBAT".voltage)
                            operating minimum = 2.7 V (BY25Q40BS section 8.2 p. 69) (partdb builtin:byte-semi/by25q40bs.toml BY25Q40BS)
                            fix: a part made for this rail, or the rail the part is made for; where the rail stays within the part's range, state its voltage under `[nets]` in the project file
                            input in1:210d41b62bae4d1c
```

RATE-11 also fires on the test schematics of other checks: `rail-15_enable_levels`, `rate-12_regulator_input`.

<!-- berc:generated-end -->

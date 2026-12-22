# `RATE-12` Regulator input above its maximum Vin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, CFG-2, CFG-5 |

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, part data.

<!-- berc:facts-end -->

**Looks at.** The highest voltage of each regulator's input rail, from the project file, the regulator that makes it or its name, and the regulator's maximum input voltage from the part database.

**What it catches.** A regulator whose input rail can exceed its maximum input voltage: an LDO rated for 6 V on a 12 V or 24 V rail, a buck rated for 17 V on a rail that can reach 20 V.

**Why it matters.** Regulators are fed from the board's highest rails, where the voltage is least controlled: a wall adapter, a battery charger, a USB-C VBUS after PD negotiation, an automotive supply with load dumps. Over the absolute maximum the regulator fails, usually short, and passes the input voltage to every part on its output.

**Example.** A TLV702 (absolute maximum 6 V on IN) fed from a USB-C VBUS: correct for a 5 V-only sink, destroyed the first time the port negotiates 9 V or more. On a board like B153, where VBUS can be 20 V, such an LDO must sit behind a regulator or a switch that limits its input.

**How to check.** Take the highest voltage of the input rail against the regulator's own ground pin: an inverting regulator, whose ground pin is on its negative output, sees the input plus the output voltage. Above the absolute maximum is an error, above the operating maximum a warning.

A name such as `VBUS` states 5 V. Where the port can negotiate more, state the range under `[nets]` in the project file. The low end of the range is `RAIL-25`, the supplies of all other parts are `RATE-11`. A regulator without limits in the part database is not judged.

**Fix.** A regulator rated for the full input range, a pre-regulator, or limiting what the port can negotiate.

**References.** TLV702 datasheet §6.1 "Absolute Maximum Ratings" (IN −0.3 to 6 V); Wikipedia, USB hardware "USB Power Delivery".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-12` reports on it.

### `rate-12_regulator_input`

<div class="berc-sheet" markdown>
![The test schematic rate-12_regulator_input](../../assets/schematics/rate-12_regulator_input.svg#only-light){ width="2244" }
![The test schematic rate-12_regulator_input](../../assets/schematics/rate-12_regulator_input-dark.svg#only-dark){ width="2244" }
</div>

```text
  error      RATE-12 #f3m   U1 (TLV70233DBVR) VIN gets up to 12 V from +12V, above its absolute maximum of 6 V
                            net +12V, part U1
                            +12V voltage = 12 V (derived voltage from the net name)
                            absolute maximum = 6 V (SLVSAG6D table 6.1 p. 4) (partdb builtin:ti/tlv702.toml TLV702)
                            fix: a regulator rated for the whole input range, or a regulator or switch in front that limits its input
                            input in1:df29650a25b9cd6d
  error      RATE-12 #724   U3 (TLV70233DBVR) VIN gets up to 20 V from VBUS, above its absolute maximum of 6 V
                            net VBUS, part U3
                            VBUS voltage = 5 V to 20 V (project rate-12_regulator_input.berc.toml nets.VBUS.voltage)
                            absolute maximum = 6 V (SLVSAG6D table 6.1 p. 4) (partdb builtin:ti/tlv702.toml TLV702)
                            fix: a regulator rated for the whole input range, or a regulator or switch in front that limits its input
                            input in1:22dcb73eda7f526c
  warning    RATE-12 #gx2   U4 (LV2862XLVDDCR) VIN gets up to 63 V from +48V against its ground on -15V, above its operating maximum of 60 V
                            net +48V, part U4
                            related: net -15V
                            +48V voltage = 48 V (derived voltage from the net name)
                            -15V voltage = -15 V (derived voltage from the net name)
                            operating maximum = 60 V (SNVSA49B table 6.3 p. 4) (partdb builtin:ti/lv2862.toml LV2862)
                            fix: a regulator rated for the whole input range, or a regulator or switch in front that limits its input
                            input in1:25d7a0c4778f32ad
```

RATE-12 also fires on the test schematics of other checks: `rate-11_supply_range`.

<!-- berc:generated-end -->

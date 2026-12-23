# `LEAK-1` Resistor divider straight on a power rail

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5, IMP-6 |

**Data it needs:** graph, part classes, values, rails, rail voltages.

<!-- berc:facts-end -->

**Looks at.** The power structure, resistor values.

**What it catches.** Two or more resistors in series from a rail to ground with nothing switching them: a voltage divider for a reference, a sense input or a feedback node that draws current in every power state.

**Why it matters.** A divider is a load. V / (R1 + R2) flows as long as the rail is up: 1.65 mA for 1 kΩ + 1 kΩ on 3.3 V, which is more than the whole sleep current of most MCUs. Low values are often chosen for a stiff reference without asking whether the load needs it. Regulator feedback dividers are excluded (they are part of the regulator and sized by its datasheet).

**Example.** An INA181's REF comes from a divider R1/R2, 1 kΩ / 1 kΩ off 3.3 V: 1.65 mA forever. On a bus-powered dongle that is harmless; on a battery board the same circuit would be the largest consumer in sleep. The REF input current of the INA181 decides how high the divider can go.

**How to check.** Chains of resistors from a rail to ground (`NET-5`, `NET-2`) with no switch in the chain; compute the current from the values (`IMP-6`) and report it, sorted, against a project budget.

**Fix.** Raise the values to what the load allows (with a capacitor at the tap if the load is dynamic), use a reference or buffer, or switch the divider (`LEAK-7`).

**References.** Wikipedia, Voltage divider; Microchip analog TB §5 (Figure 5-1 "Simple Voltage Divider Circuit", Figure 5-2 "Voltage Divider with On and Off").

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LEAK-1"]`, or for one run with `--set LEAK-1.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LEAK-1.max_current` | 0.0001 A | the current an always-on divider may draw from its rail (the project's budget) |
| `LEAK-1.max_chain` | 3 | the most resistors in series followed from a rail to a ground |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LEAK-1` reports on it.

### `leak-1_rail_dividers`

<div class="berc-sheet" markdown>
![The test schematic leak-1_rail_dividers](../../assets/schematics/leak-1_rail_dividers.svg#only-light){ width="2538" }
![The test schematic leak-1_rail_dividers](../../assets/schematics/leak-1_rail_dividers-dark.svg#only-dark){ width="2538" }
</div>

```text
  warning    LEAK-1 #dch    divider R1, R2 (2 kΩ) from +3V3 to GND draws 1.65 mA in every power state
                            net +3V3, part R1, part R2
                            related: net GND
                            divider resistance = 2 kΩ (derived the Value fields along the chain, in series)
                            max_current = 100 µA (derived LEAK-1 default)
                            rail voltage = 3.3 V (derived voltage from the net name)
                            fix: raise the values to what the load allows (a capacitor at the tap for a dynamic load), use a reference or buffer, or switch the divider (LEAK-7)
```

LEAK-1 also fires on the test schematics of other checks: `ana-10_opamp_feedback`, `ana-11_unused_channels`, `ana-13_adc_full_scale`, `ana-14_common_mode`, `ana-1_adc_source_resistance`, `ana-20_analog_input_rating`, `ana-2_clock_beside_analog`, `ana-5_reference_divider`, `ana-6_common_mode_range`, `ana-7_output_swing`, `ana-8_input_beyond_supply`, `bkf-12_pull_ups_to_switched_rail`, `bom-16_precision_tolerance`, `bom-19_odd_one_out`, `boot-3_wrong_boot_level`, `conn-13_mirrored_mezzanine`, `draw-11_vertical_label`, `draw-19_title_blocks`, `draw-20_mixed_revisions`, `draw-21_paper_sizes`, `draw-25_sheet_names`, `draw-34_label_side_gap`, `draw-54_scattered_parts`, `eth-14_strap_dividers`, `eth-2_rgmii_delay`, `io-16_adc_alternate`, `io-16_high_rail_divider`, `io-16_pull_up_and_down`, `io-16_sense_divider`, `io-16_thermistor_divider`, `lvl-1_foreign_pull_ups`, `mux-6_analog_on_digital_pin`, `mux-8_tolerant_pins`, `pas-22_resistor_drift`, `pas-28_ntc_self_heating`, `pas-40_mixed_grades`, `pas-6_timing_capacitors`, `pas-7_signal_capacitors`, `pin-17_reverse_switch_gates`, `rail-15_enable_levels`, `rate-22_zener_power`, `rate-31_series_capacitors`, `rate-4_mosfet_vds`, `ser-10_rs485_idle_bias`, `short-4_low_resistance`, `short-5_fixture_short`, `wire-11_unnamed_nets`, `wire-12_two_scopes`, `wire-18_two_names`, `wire-6_global_on_one_sheet`.

<!-- berc:generated-end -->

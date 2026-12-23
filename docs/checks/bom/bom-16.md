# `BOM-16` Tolerance missing or loose on a part in a precision role

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on `NET-7`, `RPT-6`, MPN decoding |

**Missing:** resistors on an op-amp's non-inverting side; current-limit shunts of regulators.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The resistors that set an accuracy: feedback dividers of regulators, dividers on reference pins, dividers on ADC inputs, shunts between the inputs of a current-sense amplifier or monitor, and the gain network of an op-amp whose output an ADC reads. For each, the tolerance: the `Tolerance` field (`1%`, or the letter of an order code: `B` 0.1 %, `D` 0.5 %, `F` 1 %, `J` 5 %, `K` 10 %), else the value (`10k 1%`), else the widest among its part numbers in the parts snapshot.

**What it catches.** Resistors in such a circuit that state no tolerance at all, and ones that are wider than `tolerance_max` (1 %). Missing tolerances are one finding per kind of circuit, wide ones one finding per kind and IC. Not judged: a part number whose tolerance the parts snapshot does not have, and a divider from the ADC's own supply, which tells board revisions apart and measures nothing.

**Why it matters.** The output of a regulator is its reference times the divider ratio: a ±1 % reference with two ±5 % resistors can be off by about ±10 % in the worst case. TI's SLVAFE6 shows the same arithmetic in the small: two 1 % resistors turn a ±1 % fixed-output converter into a ±1.3 % one. Without a tolerance in the BOM the buyer picks the cheapest.

**Example.** Analog inputs scale 0-5 V into a 3.3 V ADC with 13.7 kΩ / 26.7 kΩ dividers (×0.661): the tolerance of these resistors goes straight into the measurement error of every channel.

**How to check.** The limit of 1 % (`tolerance_max`) is a chosen value: no standard sets it, and a tight error budget needs less. Find dividers into regulator FB pins, reference pins and ADC inputs, shunts with their amplifiers, and gain networks in front of an ADC; read the tolerance from the field, the value or the part number; flag missing and loose ones. A divider on an MCU pin that has an ADC input, without the function chosen in the schematic, is taken as measured, and the finding is an estimate.

**Fix.** 1 % (or 0.1 % for measurement) in precision roles, stated in the value or MPN; compute the error budget per SNVA112A.

**References.** SNVA112A §3 (worst-case approach); SLVAFE6 §2 (two 1 % resistors: ±1 % to ±1.3 %).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BOM-16"]`, or for one run with `--set BOM-16.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BOM-16.tolerance_max` | 1 % | the widest tolerance of a resistor that sets an output voltage, a gain or a measurement |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOM-16` reports on it.

### `bom-16_precision_tolerance`

<div class="berc-sheet" markdown>
![The test schematic bom-16_precision_tolerance](../../assets/schematics/bom-16_precision_tolerance.svg#only-light){ width="2861" }
![The test schematic bom-16_precision_tolerance](../../assets/schematics/bom-16_precision_tolerance-dark.svg#only-dark){ width="2861" }
</div>

```text
  suggestion BOM-16 #xan    no tolerance is stated for R11 and R12 in the gain network of U2: not in the value, a Tolerance field or a part number
                            part R11, part R12
                            related: part U2
                            fix: state ±1 % or better in the value, the Tolerance field or the part number
                            input in1:4b70488abfd76a7a
  suggestion BOM-16 #8s6    no tolerance is stated for R13 and R14 in the feedback divider of U4: not in the value, a Tolerance field or a part number
                            part R13, part R14
                            related: part U4
                            fix: state ±1 % or better in the value, the Tolerance field or the part number
                            input in1:4b70488abfd76a7a
  suggestion BOM-16 #k8g    no tolerance is stated for R15 in the current shunt of U3: not in the value, a Tolerance field or a part number
                            part R15
                            related: part U3
                            fix: state ±1 % or better in the value, the Tolerance field or the part number
                            input in1:4b70488abfd76a7a
  suggestion BOM-16 #ggw    R17 (±5 %) in the feedback divider of U5: wider than ±1 %, which goes straight into its accuracy
                            part R17
                            related: part U5
                            R17 tolerance = ±5 % (sch bom-16_precision_tolerance.kicad_sch)
                            tolerance_max = 1 % (derived BOM-16 default)
                            fix: resistors of ±1 % or better
                            input in1:ad5c84d77961eb81
  suggestion BOM-16 #qtv    no tolerance is stated for R1 and R2 in the ADC input divider of U1: not in the value, a Tolerance field or a part number
                            part R1, part R2
                            related: part U1
                            fix: state ±1 % or better in the value, the Tolerance field or the part number
                            input in1:4b70488abfd76a7a
  suggestion BOM-16 #6hn    R5 (±5 %) in the ADC input divider of U1: wider than ±1 %, which goes straight into its accuracy
                            part R5
                            related: part U1
                            R5 tolerance = ±5 % (sch bom-16_precision_tolerance.kicad_sch)
                            tolerance_max = 1 % (derived BOM-16 default)
                            fix: resistors of ±1 % or better
                            input in1:9f2c183bb5f4f355
```

BOM-16 also fires on the test schematics of other checks: `ana-13_adc_full_scale`, `ana-14_common_mode`, `ana-15_shunt_range`, `ana-1_adc_source_resistance`, `ana-20_analog_input_rating`, `ana-23_kelvin_lines`, `ana-3_shunt_filters`, `ana-4_shunt_kelvin`, `ana-5_reference_divider`, `bat-6_low_lockout`, `bkf-11_vbus_on_rail`, `dbg-6_unmeasured_rails`, `dec-6_bulk_capacitance`, `draw-26_calculation_noted`, `draw-26_no_calculation`, `draw-40_carried_cluster`, `drv-7_filter_inductors`, `gnd-1_regulator_grounds`, `io-16_pull_up_and_down`, `leak-1_rail_dividers`, `mux-6_analog_on_digital_pin`, `mux-8_tolerant_pins`, `name-3_unnamed_voltage`, `name-8_moving_rails`, `pas-12_snubbers`, `pas-13_output_capacitors`, `pas-16_ceramic_bulk`, `pas-1_datasheet_kind`, `pas-30_ferrite_saturation`, `pas-31_core_loss`, `pas-34_beads_as_inductors`, `pas-35_undamped_beads`, `pas-38_dcr_sensing`, `pas-39_thermal_ageing`, `pas-3_soft_start_leakage`, `pas-40_mixed_grades`, `pas-5_megohm_dividers`, `pas-9_singing_capacitors`, `pin-13_series_diode`, `pin-14_ringing_inputs`, `pin-16_sagging_inputs`, `rail-11_feedback_sense_point`, `rail-12_on_time_and_duty`, `rail-12_usb_ports`, `rail-14_power_good_pull_ups`, `rail-20_reference_inputs`, `rail-21_derated_output_caps`, `rail-22_inductor_values`, `rail-23_sibling_voltages`, `rail-25_low_input`, `rail-25_usb_ports`, `rail-26_slow_rectifiers`, `rail-2_divider_output`, `rail-3_wrong_voltage_names`, `rail-7_feedback_dividers`, `rate-16_dc_bias`, `rate-25_ripple_current`, `rate-26_electrolytic_life`, `rate-27_resistor_pulses`, `rate-28_inductor_heating`, `rate-30_film_slew`, `seq-8_reset_by_rc`, `usb-12_battery_devices`, `wire-11_unnamed_nets`, `wire-14_ground_pin_not_ground`.

<!-- berc:generated-end -->

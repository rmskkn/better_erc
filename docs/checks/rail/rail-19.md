# `RAIL-19` Analog supply fed straight from the digital rail without a filter

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5 |

**Data it needs:** graph, part classes, values, rails.

<!-- berc:facts-end -->

**Looks at.** Analog supply pins (VDDA, AVDD, VREF+), the path to the rail.

**What it catches.** An analog supply pin connected to the digital rail with no ferrite, RC or separate regulator between them, only a 0 Ω or a direct connection.

**Why it matters.** The digital rail carries the switching noise of the MCU core, the buck ripple and the IO edges; the ADC, PLL or analog front end sees it as noise on its supply and, when the supply is the reference, as noise on every reading.

**Example.** An RP2350's `+3V3_VDDA` is the buck's `+3V3` through 0 Ω with 4.7 µF + 100 nF. The RP2350 ADC uses ADC_AVDD as its reference, so the buck's 2.2 MHz ripple goes into every conversion. The datasheet separates ADC_AVDD "to allow noise filtering"; its hardware guide uses an RC filter (33 Ω, 4.7 µF) for the even more sensitive VREG_AVDD.

**How to check.** Analog supply pins by name; walk back to the source rail; a path with only 0 Ω or nothing is the finding. The finding points at each analog supply pin it names, the rail and any 0 Ω part on the path, so an editor highlights the pins themselves.

**Fix.** A ferrite or a small RC (sized to the pin's current) with the decoupling on the pin side (`DEC-8`), or a separate LDO; keep a 0 Ω footprint for the option.

**References.** RP2350 datasheet §6.1.5, §12.4.3.7; Hardware design with RP2350 §2.1; AN2834 §4.2.1.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-19` reports on it.

### `rail-19_unfiltered_analog_supply`

<div class="berc-sheet" markdown>
![The test schematic rail-19_unfiltered_analog_supply](../../assets/schematics/rail-19_unfiltered_analog_supply.svg#only-light){ width="2546" }
![The test schematic rail-19_unfiltered_analog_supply](../../assets/schematics/rail-19_unfiltered_analog_supply-dark.svg#only-dark){ width="2546" }
</div>

```text
  suggestion RAIL-19 #et9   analog supply U2.2 (VDDA) on +3V3_VDDA shares +3V3 with the digital supply pins of U1, U2 and U4 through R1 only: no ferrite, RC or regulator filters it
                            net +3V3, net +3V3_VDDA, part R1, pin U2.2
                            related: part U1, part U2, part U4
                            fix: a ferrite or a small RC with the decoupling on the pin side, or a separate LDO; keep a 0 Ω footprint as the option
  suggestion RAIL-19 #0yn   analog supply U1.2 (VDDA) on +3V3 shares +3V3 with the digital supply pins of U1, U2 and U4 on the same net: no ferrite, RC or regulator filters it
                            net +3V3, pin U1.2
                            related: part U1, part U2, part U4
                            fix: a ferrite or a small RC with the decoupling on the pin side, or a separate LDO; keep a 0 Ω footprint as the option
```

RAIL-19 also fires on the test schematics of other checks: `ana-13_adc_full_scale`, `ana-15_shunt_range`, `ana-19_dac_load`, `ana-1_adc_source_resistance`, `ana-20_analog_input_rating`, `ana-2_clock_beside_analog`, `bom-16_precision_tolerance`, `bom-19_odd_one_out`, `dbg-6_unmeasured_rails`, `dec-13_set_resistors`, `dec-7_regulator_caps`, `eth-4_phy_address`, `gnd-3_split_ground_joints`, `hs-16_clock_outputs`, `i2c-10_non_equal_pull_ups`, `i2c-12_smbus_devices`, `i2c-1_no_pull_ups`, `i2c-1_pull_ups_on_linked_board`, `i2c-2_multiple_pull_ups`, `i2c-5_same_address_on_linked_board`, `i2c-7_segments`, `i2c-9_non_standard_pull_ups`, `lvl-7_several_rails`, `short-5_fixture_short`, `usb-13_vbus_sense`, `usb-1_no_rd`, `usb-2_side_contacts`.

<!-- berc:generated-end -->

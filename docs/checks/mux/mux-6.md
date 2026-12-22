# `MUX-6` Analog signal on a pin without that analog function

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-12 |

**Data it needs:** graph, part classes, values, rails, pin roles, pin functions, signal following.

<!-- berc:facts-end -->

**Looks at.** The vendor's pin functions of STM32 and RP2350 MCUs, and the nets that are analog for certain: amplifier outputs, thermistor dividers, dividers whose net is named as a measurement, and pins whose chosen alternate function is an ADC input.

**What it catches.** A net that carries an analog signal (an amplifier or current-sense output, a thermistor, a measured voltage) landing on a pin with no ADC, comparator or amplifier input.

**Why it matters.** Analog functions exist on a subset of pins only; on the RP2350 the ADC is on GPIO26-29 (QFN-60) or GPIO40-47 (QFN-80) and nowhere else (RP2350 §12.4). A divider on a digital-only pin reads 0 or 1.

**Example.** A battery divider routed to RP2350A GPIO22 because it was the nearest free pin: the firmware can only compare it against VIH.

**How to check.** better_erc (`erc_checks/src/mux/mux_6.rs`) looks at the MCU pins that have no analog input in the vendor's data (`NET-12`). Such a pin is a finding when its net is one of these:

- The output of an op-amp, a current-sense amplifier or a DAC (`NET-7`), directly or through one resistor. An op-amp must have feedback to its inverting input: without it, it is a comparator and its output is digital.
- A thermistor and a resistor, each to a rail or ground.
- A resistor divider whose net name ends in `ADC`, `AIN`, `MEAS`, `IMON` or `VMON`.
- A pin whose alternate function chosen in the schematic is an ADC input.

A divider with any other name is not judged: `VBUS_DET` may only ask whether the voltage is there. A net that another MCU pin measures, or that another output drives, is not judged either.

**Fix.** Move to an ADC-capable pin; check the channel is free and in the right ADC instance for simultaneous sampling.

**References.** RP2350 §12.4; STM32G0B1 Table 12 (ADC_INx per pin); AN4899 §5.2.2 (analog function limits the input voltage).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MUX-6` reports on it.

### `mux-6_analog_on_digital_pin`

<div class="berc-sheet" markdown>
![The test schematic mux-6_analog_on_digital_pin](../../assets/schematics/mux-6_analog_on_digital_pin.svg#only-light){ width="1971" }
![The test schematic mux-6_analog_on_digital_pin](../../assets/schematics/mux-6_analog_on_digital_pin-dark.svg#only-dark){ width="1971" }
</div>

```text
  error      MUX-6 #577     /BAT_ADC is the divider R5 and R6 of a measured voltage and goes to U2.34 GPIO22, which has no analog input
                            net /BAT_ADC, part U2
                            related: part R5, part R6, pin U2.34
                            /BAT_ADC signal = the divider R5 and R6 of a measured voltage (derived measurement word in the name of a divider's net)
                            U2.34 GPIO22 analog inputs = none (vendor MCU pin data)
                            fix: move the signal to a pin with an ADC or comparator input
  error      MUX-6 #mgq     /CURRENT is the analog output of U3.4 and goes to U1.30 PC6, which has no analog input
                            net /CURRENT, part U1
                            related: part U3, pin U1.30, pin U3.4
                            /CURRENT signal = the analog output of U3.4 (derived pin name `OUT` on a op-amp)
                            U1.30 PC6 analog inputs = none (vendor MCU pin data)
                            fix: move the signal to a pin with an ADC or comparator input
  error      MUX-6 #6dk     /LEVEL is set to ADC1_IN3 and goes to U1.1 PC13, which has no analog input
                            net /LEVEL, part U1
                            related: pin U1.1
                            /LEVEL signal = set to ADC1_IN3 (derived alternate function chosen in the schematic)
                            U1.1 PC13 analog inputs = none (vendor MCU pin data)
                            fix: move the signal to a pin with an ADC or comparator input
  error      MUX-6 #se4     /TEMP1 is the divider of thermistor TH1 and goes to U1.38 PD0, which has no analog input
                            net /TEMP1, part U1
                            related: part R3, part TH1, pin U1.38
                            /TEMP1 signal = the divider of thermistor TH1 (derived class from the symbol's description and keywords)
                            U1.38 PD0 analog inputs = none (vendor MCU pin data)
                            fix: move the signal to a pin with an ADC or comparator input
```

<!-- berc:generated-end -->

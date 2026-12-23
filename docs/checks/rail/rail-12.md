# `RAIL-12` Conversion ratio vs switching frequency

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, CFG-2 |

**Data it needs:** graph, part classes, values, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The input range, output voltage and switching frequency of each step-down converter, and the minimum on-time and highest duty cycle in the [part data](../../part-database.md). The frequency is the part's own, or follows from the resistor at its timing pin. The input range comes from the project file, the regulator in front or the name of the net. A VBUS net without a voltage counts as `usb_c_vbus_min` at its lowest when only Type-C connectors feed it, and as `usb_vbus_min` otherwise.

**What it catches.** A buck converter whose on-time, D / fSW with D = Vout / Vin, is below the part's minimum at the highest input. Also one whose lowest input, times the highest duty cycle, is less than its output.

**What it leaves out.** A converter without these limits in its part data, one that reaches 100 % duty cycle at the low end as long as its input stays above the output, and inputs whose voltage is not known. The voltage drops of the switch and the inductor are not taken off, so a converter close to its highest duty cycle may still fall short.

**Why it matters.** Below the minimum on-time the converter cannot make the pulse it needs: it skips pulses, the ripple grows and the frequency drops into audible or EMI-sensitive bands. Above the maximum duty cycle it falls out of regulation.

**Example.** An AP64060 runs at 2 MHz with a 60 ns minimum on-time; 3.3 V out needs D = 0.165 at 20 V (82 ns, fine) but only 41 ns at 40 V: above about 27 V input the part cannot hold its frequency. A board whose input stops at 20 V (USB PD) is safe; one with an input up to the part's 40 V maximum is not. A 24 V to 1 V buck at 2 MHz needs 21 ns, below almost every part.

**How to check.** Compute the on-time at the highest input and the duty cycle at the lowest input, and compare them with the minimum on-time and the maximum duty cycle in the datasheet. State the input range in the project file with `[nets."NAME"] voltage`. A USB Type-C port supplies at least 4.75 V at its connector (`usb_c_vbus_min`). A port with an older connector may be low-power or on a bus-powered hub, which supply down to 4.40 V (`usb_vbus_min`). A USB connector of unknown kind counts as an older one, and so does a VBUS net on which no connector is found. The cable takes up to 125 mV more, which is not taken off.

**Fix.** A lower-frequency sibling (AP64062, 1.2 MHz), two stages, or a part with a smaller minimum on-time; on the low end a part with 100 % duty cycle (the RT5760 has it).

**References.** SLVA477 §2 (Equation 1, duty cycle); AP64060 Electrical Characteristics (tON_MIN, fSW); RT5760 "Maximum Duty Cycle Operation"; Wikipedia, Buck converter; USB 2.0 §7.2.2 (voltage drop budget), table 7-7 (VBUS of a high-power and of a low-power port); USB Power Delivery R3.2 V1.1, table 7.25 (vSafe5V, 4.75 to 5.5 V).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-12"]`, or for one run with `--set RAIL-12.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-12.usb_vbus_min` | 4.4 V | the lowest VBUS of a USB port with a Type-A, Type-B, Mini or Micro connector, or one of unknown kind, for a VBUS net the project file gives no voltage |
| `RAIL-12.usb_c_vbus_min` | 4.75 V | the lowest VBUS of a USB Type-C port, for a VBUS net the project file gives no voltage |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-12` reports on it.

### `rail-12_on_time_and_duty`

<div class="berc-sheet" markdown>
![The test schematic rail-12_on_time_and_duty](../../assets/schematics/rail-12_on_time_and_duty.svg#only-light){ width="2873" }
![The test schematic rail-12_on_time_and_duty](../../assets/schematics/rail-12_on_time_and_duty-dark.svg#only-dark){ width="2873" }
</div>

```text
  warning    RAIL-12 #t1k   U2 makes 1.2 V from +24V at up to 24 V: at 2.199 MHz its switch is on for 23 ns, less than its shortest on-time of 70 ns
                            net +1V2_B, net +24V, part U2
                            related: part R32
                            +24V highest voltage = 24 V (derived voltage from the net name)
                            +1V2_B voltage = 1.2 V (derived the reference of U2 (partdb builtin:ti/lm61460-q1.toml LM61460-Q1) through its divider R3, R4)
                            U2 switching frequency = 2.199 MHz (derived R32 of 6.04 kΩ, SNVSB70F table 8.5 p. 7, RT of 5.76 kΩ, 33.2 kΩ and 66.5 kΩ)
                            U2 shortest on-time = 70 ns (datasheet SNVSB70F table 8.6 p. 9)
                            fix: a lower switching frequency, a lower input voltage, two stages, or a converter with a shorter minimum on-time
                            input in1:1f7aaf1cbc5fa763
  warning    RAIL-12 #khk   U1 makes 3.327 V from VIN_A at up to 40 V: at 2 MHz its switch is on for 42 ns, less than its shortest on-time of 60 ns
                            net +3V3_A, net VIN_A, part U1
                            VIN_A highest voltage = 40 V (project rail-12_on_time_and_duty.berc.toml nets.VIN_A.voltage)
                            +3V3_A voltage = 3.327 V (derived the reference of U1 (partdb builtin:diodes/ap64060.toml AP64060) through its divider R1, R2)
                            U1 switching frequency = 2 MHz (datasheet DS44123 p. 5)
                            U1 shortest on-time = 60 ns (datasheet DS44123 p. 5)
                            fix: a lower switching frequency, a lower input voltage, two stages, or a converter with a shorter minimum on-time
                            input in1:486f264f781075f9
  warning    RAIL-12 #m2b   U3 makes 5.016 V from VIN_C, which goes down to 5.1 V: at its highest duty cycle of 95 % the output is at most 4.845 V
                            net +5V_C, net VIN_C, part U3
                            VIN_C lowest voltage = 5.1 V (project rail-12_on_time_and_duty.berc.toml nets.VIN_C.voltage)
                            +5V_C voltage = 5.016 V (derived the reference of U3 (partdb builtin:ti/lm61460-q1.toml LM61460-Q1) through its divider R5, R6)
                            U3 highest duty cycle = 95 % (datasheet SNVSB70F table 8.3 p. 5, output range)
                            fix: a higher input voltage, a converter that reaches 100 % duty cycle, or a buck-boost
                            input in1:f6e858f2304b2a77
```

### `rail-12_usb_ports`

<div class="berc-sheet" markdown>
![The test schematic rail-12_usb_ports](../../assets/schematics/rail-12_usb_ports.svg#only-light){ width="1651" }
![The test schematic rail-12_usb_ports](../../assets/schematics/rail-12_usb_ports-dark.svg#only-dark){ width="1651" }
</div>

```text
  warning    RAIL-12 #hny   U2 makes 4.23 V from /VBUS_B, which goes down to 4.4 V: at its highest duty cycle of 90 % the output is at most 3.96 V (estimate)
                            net +4V2_B, net /VBUS_B, part U2
                            /VBUS_B lowest voltage = 4.4 V (assumed RAIL-12.usb_vbus_min)
                            +4V2_B voltage = 4.23 V (derived the reference of U2 (partdb builtin:ti/lv14360.toml LV14360) through its divider R5, R6)
                            U2 highest duty cycle = 90 % (datasheet SNVSAZ1A table 7.6 p. 6, at 200 kHz)
                            fix: a higher input voltage, a converter that reaches 100 % duty cycle, or a buck-boost
                            input in1:acacc0f926768d93
```

<!-- berc:generated-end -->

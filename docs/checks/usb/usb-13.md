# `USB-13` VBUS straight into a sense pin above its rating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, CFG-2, RPT-6 |

**Data it needs:** graph, part classes, values, rails, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** VBUS of each USB connector, the resistors from it to IC pins, the pins' absolute maximum (part database), and the highest VBUS of the port: from the project file, else 20 V when a USB Power Delivery controller sits on CC, else 5.5 V.

**What it catches.** VBUS reaching a pin above its absolute maximum: with no divider, or with a divider sized for 5 V on a port that can negotiate 9, 15 or 20 V. A pin rated against its supply is also judged with the part off, when the resistors in front let more than 1 mA in and the supply does not come from the same VBUS. Left out are supply pins, regulators and load switches, a net that a Zener, a TVS or a diode to a rail holds, and a pin without a rating in the part database.

**Why it matters.** Even a "5 V-tolerant" STM32 pin is only tolerant up to about VDD + 4 V *while powered*; with the MCU off, 5 V on it exceeds the absolute maximum. A PD sink's VBUS goes to 20 V (21.5 V in transitions) once a contract is made, and an overvoltage-protected switch upstream may only cut at 24 V. A divider that gives 3.6 V at 5 V gives 14 V at 20 V.

**Example.** AN4879's recommended divider for 5 V VBUS sensing (33 kΩ to VBUS, 82 kΩ to GND, ratio 0.71) copied onto a PD sink: 20 V gives 14.3 V on PA9. A divider of 10 kΩ / 1.62 kΩ (÷7.17) fits a PD port: 2.8 V at 20 V, and still 3.35 V if an upstream switch cuts only at 24 V, right at the analog limit (`ANA-20`).

**How to check.** Follow the nets from VBUS to IC pins through resistors and compute the ratio (`RPT-6`). Take the highest VBUS from the project file or from a PD controller on the port, and compare the result with the pin's rating, also with the part unpowered. The 1 mA (`off_current_max`) is a chosen value, not a figure of a standard: where the datasheet of the part states an injection current, set it to that.

**Fix.** A divider sized for the highest VBUS plus margin, with a series resistor large enough to limit the clamp current with the MCU off; or a comparator or protector with a VBUS-rated input.

**References.** AN4879 §2.6 (PA9 at most VDD + 4 V, divider mandatory), §2.6.1 (33 kΩ/82 kΩ for VDD 3.0-3.6 V); TPD6S300A §8.3.1 (20 V PD VBUS up to 21.5 V in transitions); AN5225 §3.1 (VBUS power options, 5-20 V).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."USB-13"]`, or for one run with `--set USB-13.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `USB-13.vbus_max` | 5.5 V | the highest VBUS of a port with no USB Power Delivery and no voltage in the project file |
| `USB-13.pd_vbus_max` | 20 V | the highest VBUS taken for a port with a USB Power Delivery controller on CC, unless the project file states the net's voltage |
| `USB-13.off_current_max` | 0.001 A | the current VBUS may push into a pin of an unpowered part, limited by the resistors in front of it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only USB-13` reports on it.

### `usb-13_vbus_sense`

<div class="berc-sheet" markdown>
![The test schematic usb-13_vbus_sense](../../assets/schematics/usb-13_vbus_sense.svg#only-light){ width="2112" }
![The test schematic usb-13_vbus_sense](../../assets/schematics/usb-13_vbus_sense-dark.svg#only-dark){ width="2112" }
</div>

```text
  error      USB-13 #tnb    VBUS of USB connector J2 reaches U2.2 (VBUS) through the divider R21 and R22: 14.261 V at a VBUS of 20 V, which U21 can negotiate, above the absolute maximum of 6 V (estimate)
                            net /SENSE_2, pin U2.2
                            related: net /VBUS_2, part J2, part R21, part R22, part U21
                            highest VBUS = 20 V (assumed U21 can negotiate Power Delivery: VBUS up to `pd_vbus_max` unless the project file states less)
                            U2.2 absolute maximum = 6 V (USB3315-2.1 table 3.1 p. 12, table 3.2 p. 13) (partdb builtin:microchip/usb3315.toml USB3315)
                            divided voltage = 14.261 V (derived USB-13: highest VBUS × Rbottom / (Rtop + Rbottom))
                            R21 = 33 kΩ (sch usb-13_vbus_sense.kicad_sch)
                            R22 = 82 kΩ (sch usb-13_vbus_sense.kicad_sch)
                            fix: a divider sized for the highest VBUS, large enough to limit the current into an unpowered part, or a sense input rated for VBUS
                            input in1:15bc43108878957c
  error      USB-13 #pgt    VBUS of USB connector J1 reaches U1.2 (VBUS) directly: 20 V at a VBUS of 20 V, above the absolute maximum of 6 V
                            net /VBUS_1, pin U1.2
                            related: part J1
                            highest VBUS = 20 V (project usb-13_vbus_sense.berc.toml nets."/VBUS_1".voltage)
                            U1.2 absolute maximum = 6 V (USB3315-2.1 table 3.1 p. 12, table 3.2 p. 13) (partdb builtin:microchip/usb3315.toml USB3315)
                            fix: a divider sized for the highest VBUS, large enough to limit the current into an unpowered part, or a sense input rated for VBUS
                            input in1:289c4649f03aa517
  error      USB-13 #k6x    VBUS of USB connector J3 reaches U3.14 (SER) directly: 5.5 V at a VBUS of 5.5 V, above the absolute maximum of 500 mV while the part has no supply
                            net /VBUS_3, pin U3.14
                            related: part J3
                            highest VBUS = 5.5 V (derived USB-13 default)
                            U3.14 absolute maximum = 500 mV (SCLSA24 tables 5.1 and 5.3 p. 4, levels from 1.8 V up, unused inputs p. 16) (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            off_current_max = 1 mA (derived USB-13 default)
                            fix: a divider sized for the highest VBUS, large enough to limit the current into an unpowered part, or a sense input rated for VBUS
                            input in1:18517f66b518c459
```

<!-- berc:generated-end -->

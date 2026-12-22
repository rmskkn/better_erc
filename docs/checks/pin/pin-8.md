# `PIN-8` TVS standoff voltage below the input's operating maximum

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, CFG-2 |

**Data it needs:** graph, part classes, values, rails, rail voltages.

<!-- berc:facts-end -->

**Looks at.** TVSs from a power input, or a rail it reaches through a fuse, ferrite, diode or FET, to ground: the standoff and breakdown voltage in the MPN or value, and the net's highest voltage.

**What it catches.** A TVS on an input whose reverse standoff voltage VR (and in the worst case even its minimum breakdown voltage VBR) is below the highest voltage the input sees in normal operation.

**Why it matters.** VR is the voltage up to which the datasheet guarantees the diode stays off (below a stated leakage). Above VR its leakage climbs; above VBR it is in avalanche and conducts continuously, at a dissipation it is not rated for: it heats, fails short, and the input is shorted to ground.

**Example.** An SMF12A on a 12 V automotive rail that sits at 14.4 V while the alternator charges: VR 12 V and VBR min 13.3 V are both below 14.4 V, so the TVS conducts whenever the engine runs. Our B200A has the milder case: D1605 on VBUS has the value SMF5V0A (VR 5.0 V, VBR min 6.4 V, 400 µA leakage at VR) while USB Type-C VBUS may reach 5.5 V; above 5 V the leakage is no longer guaranteed. (The symbol says SMF22A, a second finding: `BOM`.)

**How to check.** TVS parts on power input rails (`NET-5`); VR from the number in the MPN of the common series (SMAJ, SMBJ, SMCJ, SMDJ, SMF, 1SMB, P6KE, P6SMB, SM6T, PTVS, PESD and others), or a value in volts. VBR(min) is 1.11 × VR (`breakdown_ratio`), or comes from the MPN where it is numbered by breakdown voltage (P6KE24A) or the series' 3.3 V or 5 V type breaks down later (SMAJ5.0A: 6.4 V). The rail's maximum is the range in the project file (`CFG-2`), else the voltage in its name; a USB input counts as 5.5 V (`usb_vbus_max`) unless the project states it. A name says nothing about a 12 V automotive rail reaching 14.4-16 V: state that range under `[nets]`. Error when the maximum is above VBR(min), warning when it is between VR and VBR(min). A TVS on any other rail is `SHORT-10`'s.

**Fix.** VR at or above the highest normal input, with margin: SMF15A or SMF16A on 12 V automotive, SMF5.0A only where the rail cannot exceed 5 V, a 6 V part on USB VBUS. Then check the clamp (`PIN-9`).

**References.** SMF datasheet, Electrical Characteristics table (VBR, VR, IR, VC); LM74700-Q1 §10.1.1.3 (breakdown above the highest system voltage, clamp below the protected part's rating); Wikipedia, Transient-voltage-suppression diode; Wikipedia, USB hardware "Voltage tolerance and limits".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PIN-8"]`, or for one run with `--set PIN-8.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PIN-8.usb_vbus_max` | 5.5 V | the highest VBUS voltage of a USB input whose net has no voltage in the project file |
| `PIN-8.breakdown_ratio` | 1.11 | the minimum breakdown voltage of a TVS over its standoff voltage, for an MPN that gives only the standoff |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-8` reports on it.

### `pin-8_tvs_standoff`

<div class="berc-sheet" markdown>
![The test schematic pin-8_tvs_standoff](../../assets/schematics/pin-8_tvs_standoff.svg#only-light){ width="2145" }
![The test schematic pin-8_tvs_standoff](../../assets/schematics/pin-8_tvs_standoff-dark.svg#only-dark){ width="2145" }
</div>

```text
  error      PIN-8 #tnr     D1 (SMF12A) sees up to 14.4 V from +12V_IN to GND, above its standoff voltage of 12 V and its minimum breakdown voltage of 13.32 V: it conducts in normal operation
                            net +12V_IN, part D1
                            related: net GND
                            standoff voltage = 12 V (derived SMF12A: the standoff voltage in the part number)
                            highest voltage = 14.4 V (project pin-8_tvs_standoff.berc.toml nets."+12V_IN".voltage)
                            minimum breakdown voltage = 13.32 V (derived PIN-8 default)
                            fix: a TVS whose standoff voltage is at or above the highest normal input (15 V or 16 V on 12 V automotive, 6 V on USB VBUS), then check its clamping voltage (PIN-9)
                            input in1:929bc749779bebdf
  warning    PIN-8 #jwj     D5 (SMBJ22CA) sees up to 24 V from +24V to GND, above its standoff voltage of 22 V: its leakage is not guaranteed there (it may break down from 24.42 V)
                            net +24V, part D5
                            related: net GND
                            standoff voltage = 22 V (derived SMBJ22CA: the standoff voltage in the part number)
                            highest voltage = 24 V (derived voltage from the net name)
                            minimum breakdown voltage = 24.42 V (derived PIN-8 default)
                            fix: a TVS whose standoff voltage is at or above the highest normal input (15 V or 16 V on 12 V automotive, 6 V on USB VBUS), then check its clamping voltage (PIN-9)
                            input in1:e28e58db809467a9
  warning    PIN-8 #bjs     D3 (SMF5V0A) sees up to 5.5 V from +5V_USB to GND, above its standoff voltage of 5 V: its leakage is not guaranteed there (it may break down from 6.4 V)
                            net +5V_USB, part D3
                            related: net GND
                            standoff voltage = 5 V (derived SMF5V0A: the standoff voltage in the part number)
                            highest voltage = 5.5 V (derived PIN-8 default)
                            minimum breakdown voltage = 6.4 V (derived SMF5V0A: the standoff voltage in the part number)
                            fix: a TVS whose standoff voltage is at or above the highest normal input (15 V or 16 V on 12 V automotive, 6 V on USB VBUS), then check its clamping voltage (PIN-9)
                            input in1:30989debfe63826a
```

PIN-8 also fires on the test schematics of other checks: `short-10_clamped_rails`.

<!-- berc:generated-end -->

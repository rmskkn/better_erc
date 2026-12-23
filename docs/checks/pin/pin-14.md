# `PIN-14` No bulk capacitance where a supply arrives through a long cable or is hot-plugged

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on CFG-2, RPT-1 |

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Power inputs that the project file marks as plugged in live (`hot_plug`) or gives a cable of `cable_min` or more (`cable_length`), and barrel jacks of which it says nothing. On them: the capacitors to ground on every net the supply gets to before a converter, and the absolute maximum of the supply pins there, from the [part data](../../part-database.md).

**What it catches.** An input with ceramic capacitors only, whose supply voltage times `overshoot` is above the absolute maximum of a part behind it.

**What it leaves out.** An input with a TVS, a Zener diode, a load switch, an eFuse or a part of unknown kind on it. A battery, and a USB port or a header without a statement in the project file. A part whose absolute maximum is not in the part data. The size of the bulk capacitor is not compared with the cable. `PAS-16` looks at the damping itself, whatever the parts behind it stand.

**Why it matters.** The cable's inductance and a ceramic capacitor form an almost undamped LC circuit. When the plug makes contact the voltage overshoots: up to twice the source voltage. A 24 V supply then puts close to 48 V on a regulator rated for 40 V. Nothing in the steady state shows it; the first hot plug does.

**Example.** A board fed with 24 V over 2 m of cable with 2 × 4.7 µF ceramics at a 40 V buck: the plug-in spike can approach 48 V. An aluminium electrolytic of 47 µF across the input damps it to a clean rise.

**How to check.** Set `[connectors.REF]` in the project file. A polarized capacitor, any capacitor of `bulk_min` or more, or a resistor of up to `damping_max` in series with a capacitor counts as damping. A TVS, a zener, a varistor, a load switch or an overvoltage controller also keeps an input quiet. A diode in series does not. What is left is an input that rings: compare twice its voltage with the lowest absolute maximum on it (`vin_abs_max` of a converter, `abs_max` of a pin). The factor of two is the one of AN88. The 1 m of `cable_min`, the 47 µF of `bulk_min` and the 10 Ω of `damping_max` are chosen values.

**Fix.** A bulk electrolytic or polymer capacitor of several times the ceramic capacitance at the input, an RC snubber, a TVS (`PIN-5`), or an inrush limiter that ramps the input.

**References.** AN88 (spikes twice the input voltage, damping with a high-ESR capacitor, comparison of snubbers); SLVA862A §3.9 (surge protection).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PIN-14"]`, or for one run with `--set PIN-14.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PIN-14.cable_min` | 1 m | the cable length from which its inductance makes the input ring |
| `PIN-14.overshoot` | 2 | the peak of an undamped input, as a multiple of its supply voltage |
| `PIN-14.bulk_min` | 0.000047 F | the capacitance from which any capacitor counts as bulk, whatever its type |
| `PIN-14.damping_max` | 10 Ω | the largest resistor in series with a capacitor that counts as a snubber |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-14` reports on it.

### `pin-14_ringing_inputs`

<div class="berc-sheet" markdown>
![The test schematic pin-14_ringing_inputs](../../assets/schematics/pin-14_ringing_inputs.svg#only-light){ width="4514" }
![The test schematic pin-14_ringing_inputs](../../assets/schematics/pin-14_ringing_inputs-dark.svg#only-dark){ width="4514" }
</div>

```text
  warning    PIN-14 #asf    the supply at J1.1 (Pin_1) (+12V_A) comes over 3 m of cable and meets only ceramic capacitors, C11: it can ring up to 24 V, above the 20 V that U1.1 (VIN) stands
                            net +12V_A, pin J1.1
                            related: part C11, pin U1.1
                            cable length = 3 m (project pin-14_ringing_inputs.berc.toml connectors.J1.cable_length)
                            U1.1 (VIN) absolute maximum = 20 V (datasheet SLVSAG7F table 7.1 p. 4)
                            overshoot = 2 (derived PIN-14 default)
                            +12V_A voltage = 12 V (derived voltage from the net name)
                            fix: an electrolytic or polymer capacitor of several times the ceramic capacitance across the input, a small resistor in series with a capacitor, or a TVS (PIN-5)
                            input in1:700a97aa5d367b94
  warning    PIN-14 #0tg    the supply at J2.1 (+12V_B) is plugged in live and meets only ceramic capacitors, C21: it can ring up to 24 V, above the 20 V that U2.1 (VIN) stands (estimate)
                            net +12V_B, pin J2.1
                            related: part C21, pin U2.1
                            hot plug = yes (assumed an adapter is plugged into a barrel jack with its power on)
                            U2.1 (VIN) absolute maximum = 20 V (datasheet SLVSAG7F table 7.1 p. 4)
                            overshoot = 2 (derived PIN-14 default)
                            +12V_B voltage = 12 V (derived voltage from the net name)
                            fix: an electrolytic or polymer capacitor of several times the ceramic capacitance across the input, a small resistor in series with a capacitor, or a TVS (PIN-5)
                            input in1:700a97aa5d367b94
  warning    PIN-14 #pwe    the supply at J3.1 (Pin_1) (+12V_C) is plugged in live and meets only ceramic capacitors, C31: it can ring up to 24 V, above the 20 V that U3.1 (VIN) stands
                            net +12V_C, pin J3.1
                            related: part C31, pin U3.1
                            hot plug = yes (project pin-14_ringing_inputs.berc.toml connectors.J3.hot_plug)
                            U3.1 (VIN) absolute maximum = 20 V (datasheet SLVSAG7F table 7.1 p. 4)
                            overshoot = 2 (derived PIN-14 default)
                            +12V_C voltage = 12 V (derived voltage from the net name)
                            fix: an electrolytic or polymer capacitor of several times the ceramic capacitance across the input, a small resistor in series with a capacitor, or a TVS (PIN-5)
                            input in1:700a97aa5d367b94
  warning    PIN-14 #1qr    the supply at J11.1 (Pin_1) (+12V_K) is plugged in live and meets only ceramic capacitors, C111: it can ring up to 24 V, above the 20 V that U111.1 (VIN) stands
                            net +12V_K, pin J11.1
                            related: part C111, pin U111.1
                            hot plug = yes (project pin-14_ringing_inputs.berc.toml connectors.J11.hot_plug)
                            U111.1 (VIN) absolute maximum = 20 V (datasheet SLVSAG7F table 7.1 p. 4)
                            overshoot = 2 (derived PIN-14 default)
                            +12V_K voltage = 12 V (derived voltage from the net name)
                            fix: an electrolytic or polymer capacitor of several times the ceramic capacitance across the input, a small resistor in series with a capacitor, or a TVS (PIN-5)
                            input in1:700a97aa5d367b94
```

PIN-14 also fires on the test schematics of other checks: `pas-16_ceramic_bulk`, `pin-16_sagging_inputs`.

<!-- berc:generated-end -->

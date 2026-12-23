# `PAS-16` Cable-fed or hot-plugged power input with only low-ESR ceramics

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, NET-23, NET-24, CFG-2 |

**Missing:** inputs with no known absolute maximum.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data, passive technology. **Folds in:** [`PIN-14`](../pin/pin-14.md).

<!-- berc:facts-end -->

**Looks at.** Which inputs are cable-fed or hot-plugged (connector, project), the technology of every capacitor on the input net, the absolute maximum voltages of the supply pins behind it.

**What it catches.** A power input that arrives through a cable or is plugged live, whose input net has only MLCCs (and the regulators behind them), with no damping element: no electrolytic or polymer bulk capacitor with ESR, no series resistance, no clamp.

**Why it matters.** The cable's inductance and the ceramic capacitance form an LC tank with almost no damping. At plug-in the voltage overshoots to nearly twice the supply and rings, beyond the regulator's absolute maximum on 12 V and 24 V inputs. A capacitor with ESR (or a series resistor) damps it; a TVS clamps it. `PIN-14` is the missing bulk capacitor; this is bulk that cannot damp.

**Example.** A 24 V input on a terminal block with 2 × 10 µF X7R in front of a 36 V-rated buck: hot-plugged on a two-metre cable it peaks near 45 V.

**How to check.** For inputs marked cable-fed or hot-pluggable, report when every capacitor on the net is a ceramic and no damping element (a capacitor with series resistance, a series resistor, a TVS) is present.

better_erc (`erc_checks/src/pas/pas_16.rs`) takes the inputs that ring from `PIN-14`: the project file says `hot_plug = true` or a `cable_length` from 1 m for the connector, or it is a barrel jack. `PIN-14` reports the inputs with small ceramic capacitors alone and takes any capacitor from 47 µF (`PIN-14.bulk_min`) as bulk that damps. This check reports the inputs with such a large capacitor when all of them are known to be ceramic by their order code, part data or footprint. As in `PIN-14`, the finding needs a supply pin behind the input with an absolute maximum below twice the input voltage (`PIN-14.overshoot`). A TVS, a load switch or a small resistor in series with a capacitor keeps the check quiet.

**Fix.** An electrolytic or polymer bulk capacitor with suitable ESR in parallel, a TVS, or an RC damper.

**References.** Linear Technology Application Note 88, Ceramic Input Capacitors Can Cause Overvoltage Transients ([analog.com](https://www.analog.com/media/en/technical-documentation/application-notes/an88f.pdf)); `PIN-14`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-16` reports on it.

### `pas-16_ceramic_bulk`

<div class="berc-sheet" markdown>
![The test schematic pas-16_ceramic_bulk](../../assets/schematics/pas-16_ceramic_bulk.svg#only-light){ width="2793" }
![The test schematic pas-16_ceramic_bulk](../../assets/schematics/pas-16_ceramic_bulk-dark.svg#only-dark){ width="2793" }
</div>

```text
  warning    PAS-16 #em4    the supply at J1.1 (Pin_1) (+12V_A) is plugged in live, and its bulk capacitance is ceramic, C11: without series resistance it does not damp the cable, and the input can ring up to 24 V, above the 20 V that U1.1 (VIN) stands
                            net +12V_A, pin J1.1
                            related: part C11, pin U1.1
                            hot plug = yes (project pas-16_ceramic_bulk.berc.toml connectors.J1.hot_plug)
                            U1.1 (VIN) absolute maximum = 20 V (datasheet SLVSAG7F table 7.1 p. 4)
                            overshoot = 2 (derived PIN-14 default)
                            C11 technology = multilayer ceramic (datasheet Murata, Chip Monolithic Ceramic Capacitors catalog (Cat.No.C02E-16), Part Numbering, p. 2-5)
                            +12V_A voltage = 12 V (derived voltage from the net name)
                            fix: an electrolytic or polymer capacitor of several times the ceramic capacitance across the input, a small resistor in series with a capacitor, or a TVS (PIN-5)
                            input in1:700a97aa5d367b94
  warning    PAS-16 #xvh    the supply at J2.1 (Pin_1) (+12V_B) comes over 3 m of cable, and its bulk capacitance is ceramic, C21: without series resistance it does not damp the cable, and the input can ring up to 24 V, above the 20 V that U2.1 (VIN) stands
                            net +12V_B, pin J2.1
                            related: part C21, pin U2.1
                            cable length = 3 m (project pas-16_ceramic_bulk.berc.toml connectors.J2.cable_length)
                            U2.1 (VIN) absolute maximum = 20 V (datasheet SLVSAG7F table 7.1 p. 4)
                            overshoot = 2 (derived PIN-14 default)
                            C21 technology = multilayer ceramic (datasheet Murata, Chip Monolithic Ceramic Capacitors catalog (Cat.No.C02E-16), Part Numbering, p. 2-5)
                            +12V_B voltage = 12 V (derived voltage from the net name)
                            fix: an electrolytic or polymer capacitor of several times the ceramic capacitance across the input, a small resistor in series with a capacitor, or a TVS (PIN-5)
                            input in1:700a97aa5d367b94
```

<!-- berc:generated-end -->

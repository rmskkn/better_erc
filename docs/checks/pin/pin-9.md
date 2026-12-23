# `PIN-9` TVS clamping voltage above the absolute maximum of what it protects

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, part data.

<!-- berc:facts-end -->

**Looks at.** Each TVS between a power input and ground, or on a rail behind the input's fuse, ferrite, diode or FET. Its standoff voltage, its clamping voltage and the pulse current that voltage is given at, from the part database; the absolute maximum of the pins it protects, from the same database. A TVS on a signal is not looked at.

**What it catches.** A TVS whose clamping voltage VC at its rated pulse current is above the absolute maximum input voltage of the regulator or IC it sits in front of.

**Why it matters.** VC is far above VR: an SMF22A has VR 22 V but clamps at 35.5 V at its 5.6 A rated pulse. The TVS only limits the spike to VC; if the part behind it is rated for less, the part breaks down first and the TVS protects nothing.

**Example.** An SMF22A on a 5 V VBUS clamps at up to 35.5 V in front of an RT5760 buck, whose absolute maximum input is 6.5 V. The SMF5.0A (VC 9.2 V at 21.7 A) is the right family member for a 5 V-only input, and still above 6.5 V at full pulse current: it protects the buck only against pulses well below the rated Ipp.

**How to check.** The voltage at the TVS reaches the pins on its net, and those behind a fuse, a ferrite, a filter inductor, a 0 Ω resistor or a diode (the setting `diode_drop` is taken off for each diode). A resistor limits the pulse current and a FET may cut the pulse off, so parts behind them are left out. The pin with the lowest absolute maximum decides. There are two cases:

- The standoff voltage is at or above the absolute maximum. The TVS does not conduct before the part is damaged, whatever the pulse. This holds for every TVS.
- The clamping voltage at the stated pulse current is above the absolute maximum. The TVS still protects the part against smaller pulses, so the finding names the current. A TVS whose clamping voltage is stated only for a pulse shorter than `pulse_min`, such as the 8/20 µs pulse of an ESD diode, is not compared this way: the rail's capacitors take up much of so short a pulse.

A TVS or a part without figures in the part database is not judged. No source gives the 100 µs of `pulse_min` or the 1 V of `diode_drop`: they are chosen values.

**Fix.** A TVS with a lower VC (often the lower VR is impossible because of `PIN-8`, which leaves a higher-power TVS with a flatter clamp), a series resistor that limits the pulse current, a regulator with a higher input rating, or an active OVP switch.

**References.** SMF datasheet, Electrical Characteristics table (VC at Ipp, 10/1000 µs); LM74700-Q1 §10.1.1.3; SLVA862A §3.5 (output voltage clamp during transient overvoltage).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PIN-9"]`, or for one run with `--set PIN-9.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PIN-9.pulse_min` | 0.0001 s | the shortest pulse whose clamping voltage is compared: the capacitors of the rail take up much of a shorter one (8/20 µs) |
| `PIN-9.diode_drop` | 1 V | the most a diode between the TVS and the part takes off the clamping voltage |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-9` reports on it.

### `pin-9_tvs_clamp`

<div class="berc-sheet" markdown>
![The test schematic pin-9_tvs_clamp](../../assets/schematics/pin-9_tvs_clamp.svg#only-light){ width="2186" }
![The test schematic pin-9_tvs_clamp](../../assets/schematics/pin-9_tvs_clamp-dark.svg#only-dark){ width="2186" }
</div>

```text
  warning    PIN-9 #8nz     D1 (SMF28A) on +24V_IN clamps to 45.4 V at its pulse current of 4.4 A, above the absolute maximum of 42 V at U1 VIN: it protects the part against smaller pulses only
                            net +24V_IN, part D1
                            related: pin U1.1
                            standoff voltage = 28 V (LITTELFUSE-SMF p. 2) (partdb builtin:littelfuse/smf.toml SMF)
                            clamping voltage = 45.4 V at its pulse current of 4.4 A (LITTELFUSE-SMF p. 2) (partdb builtin:littelfuse/smf.toml SMF)
                            U1.1 absolute maximum = 42 V (DS44123 p. 4, continuous) (partdb builtin:diodes/ap64060.toml AP64060)
                            fix: a TVS that clamps lower (one with more power has a flatter clamp), a part with a higher input rating, a resistor in series, or an overvoltage switch in front of the part
                            input in1:c2318557a69c0c3b
  warning    PIN-9 #b9e     D2 (SMF22A) on +5V_IN stays off up to 22 V, not below the absolute maximum of 6 V at U2 VIN: it protects the part at no current (it clamps to 35.5 V at its pulse current of 5.6 A)
                            net +5V_IN, part D2
                            related: pin U2.1
                            standoff voltage = 22 V (LITTELFUSE-SMF p. 2) (partdb builtin:littelfuse/smf.toml SMF)
                            clamping voltage = 35.5 V at its pulse current of 5.6 A (LITTELFUSE-SMF p. 2) (partdb builtin:littelfuse/smf.toml SMF)
                            U2.1 absolute maximum = 6 V (SLVSAG6D table 6.1 p. 4) (partdb builtin:ti/tlv702.toml TLV702)
                            fix: a TVS that clamps lower (one with more power has a flatter clamp), a part with a higher input rating, a resistor in series, or an overvoltage switch in front of the part
                            input in1:ea4799d803ec9750
```

PIN-9 also fires on the test schematics of other checks: `pin-14_ringing_inputs`, `rate-19_pd_vbus_ratings`.

<!-- berc:generated-end -->

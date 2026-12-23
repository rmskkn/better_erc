# `DEC-5` Datasheet-specified filter or bypass capacitors missing or off value

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The capacitors the part data requires at pins such as internal regulator outputs, charge pumps and filters, and the capacitors on the board between the pin's net and ground or the pin the entry names. A part without an entry in the part data is not checked.

**Split.** Five checks read the parts a datasheet requires at a pin, and each requirement belongs to one of them: bootstrap capacitors to `RAIL-10`; capacitors and resistors at soft-start, compensation and timing pins to `RAIL-16`; VCAP capacitors of an MCU to `DEC-3`; other capacitors to `DEC-5`; other resistors to `DEC-13`.

**What it catches.** A pin the datasheet says must carry a filter or bypass capacitor (an internal regulator output, a PLL filter, a charge pump, a filter) with no capacitor, with less than the datasheet's minimum or `value_share_min` (0.5) of its typical value, or with more than its maximum.

**Why it matters.** These pins are outputs of on-chip regulators or nodes of on-chip filters; the part was characterised with a specific capacitor and may not regulate, lock its PLL or meet its jitter without it. The failure ranges from "does not start" to "USB fails eye tests". The netlist shows a pin with nothing on it, which an ERC treats as a valid unconnected pin.

**Example.** The USB3315 asks for 2.2 µF at VDD3.3, the output of its own regulator. With 1 µF there, a value that looks like any other supply bypass, the regulator works below half the capacitance it was specified with.

**How to check.** For each capacitor the part data requires, the sum of the fitted capacitors on the pin's net, compared with the entry. Half of a typical value is a chosen limit: a datasheet that gives no minimum rarely says how much less still works. Supply inputs are left to `DEC-1`, `DEC-2` and `DEC-8`, reference pins to `RAIL-20`, regulator outputs to `RAIL-8` and `RAIL-21`. A pin that a rail supplies from outside needs only the datasheet's minimum, and a rail with no capacitor at all is `DEC-1`'s.

**Fix.** Fit what the datasheet specifies for the exact MPN; where vendor documents disagree, pick one, note it on the schematic and keep it the same in every variant.

**References.** USB3315 data sheet table 2.1 (VDD3.3); LAN8740A data sheet (VDDCR); ADS131M04 SBAS890D section 10.1 (CAP).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DEC-5"]`, or for one run with `--set DEC-5.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DEC-5.value_share_min` | 0.5 | the smallest capacitance accepted, as a share of the datasheet's typical value |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DEC-5` reports on it.

### `dec-5_filter_capacitors`

<div class="berc-sheet" markdown>
![The test schematic dec-5_filter_capacitors](../../assets/schematics/dec-5_filter_capacitors.svg#only-light){ width="3591" }
![The test schematic dec-5_filter_capacitors](../../assets/schematics/dec-5_filter_capacitors-dark.svg#only-dark){ width="3591" }
</div>

```text
  error      DEC-5 #q0c     C12 at U10.6 (VOUT): 100 µF; the datasheet asks for a capacitor of 1 µF to 50 µF to ground
                            part C12, pin U10.6
                            required at VOUT = a capacitor of 1 µF to 50 µF to ground (SBOS410O section 8.4.1, figure 8-6 p. 26) (partdb builtin:ti/ref50.toml REF50xxA, REF50xxI)
                            C12 = 100 µF (sch dec-5_filter_capacitors.kicad_sch)
                            fix: the capacitor the datasheet gives for this pin, next to it
                            input in1:e56cef19cb924409
  error      DEC-5 #70e     C2 at U3.18 (CAP): 10 nF; the datasheet asks for a capacitor of 220 nF to ground
                            part C2, pin U3.18
                            required at CAP = a capacitor of 220 nF to ground (SBAS890D section 10.1 p. 90, 100 nF where CAP is tied to a DVDD of 2 V or less) (partdb builtin:ti/ads131m04.toml ADS131M04)
                            C2 = 10 nF (sch dec-5_filter_capacitors.kicad_sch)
                            fix: the capacitor the datasheet gives for this pin, next to it
                            input in1:c8026cff69926dd0
  error      DEC-5 #3gs     C6 at U6.6 (VDDCR): 100 nF; the datasheet asks for a capacitor of 1 µF to ground
                            part C6, pin U6.6
                            required at VDDCR = a capacitor of 1 µF to ground (LAN8740A-1.1 table 2.7 p. 18, 1 µF beside 470 pF) (partdb builtin:microchip/lan8740a.toml LAN8740A)
                            C6 = 100 nF (sch dec-5_filter_capacitors.kicad_sch)
                            fix: the capacitor the datasheet gives for this pin, next to it
                            input in1:f36302c9d2980323
  error      DEC-5 #a8z     U8.46 (CP1) has C9 to GND and no capacitor to BAT; the datasheet asks for a capacitor of 470 nF to BAT
                            part C9, pin U8.46
                            related: net GND
                            required at CP1 = a capacitor of 470 nF to BAT (SLUSE14B p. 19) (partdb builtin:ti/bq76942.toml BQ76942)
                            fix: the capacitor the datasheet gives for this pin, next to it
                            input in1:a31b41a64b902c1e
  error      DEC-5 #d1b     U2.18 (CAP) is connected to nothing; the datasheet asks for a capacitor of 220 nF to ground
                            pin U2.18
                            required at CAP = a capacitor of 220 nF to ground (SBAS890D section 10.1 p. 90, 100 nF where CAP is tied to a DVDD of 2 V or less) (partdb builtin:ti/ads131m04.toml ADS131M04)
                            fix: the capacitor the datasheet gives for this pin, next to it
                            input in1:3d74924ecbda4f3e
```

<!-- berc:generated-end -->

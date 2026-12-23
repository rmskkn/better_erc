# `RF-8` DC present on an RF port that cannot take it

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-7, NET-10 |

**Missing:** antennas that are grounded at DC; pins without `rf_dc` data.

**Data it needs:** graph, part classes, values, rails, signal following. **Folds in:** [`RF-3`](rf-3.md).

<!-- berc:facts-end -->

**Looks at.** The resistors and inductors between rails and RF lines, the RF pins on those lines with what their part data says of DC, and the inductors from the lines to ground.

**What it catches.**

- A rail that feeds an RF pin whose datasheet asks for a series capacitor or a line at 0 V, with no capacitor in between.
- An antenna supply above the DC voltage that a pin with an internal capacitor takes.
- An RF line that connects a rail to ground through an inductor, such as a bias tee on the same side of the DC block as a shunt inductor.

**Why it matters.** The input of an LNA sits at its own bias, below 1 V, and takes little more: the MAX2659 has an absolute maximum of 1 V at RFIN. The ports of an RF switch have to be blocked or stay at 0 V. An antenna supply of 3.3 V shifts or destroys either. An inductor to ground is a match at RF and a short at DC, so a supply on the same line is shorted and only a current limiter saves the regulator.

**Example.** A receiver board for an active GNSS antenna: an inductor puts 3.3 V on the antenna line, and the line goes on to a receiver module that blocks DC inside. Later an LNA is added in front of the module, without the series capacitor its input needs. The LNA now has 3.3 V at a pin rated for 1 V.

**How to check.** Follow DC from each RF line through resistors, inductors, ferrites and links.

- A rail within `feed_max` of a pin with `rf_dc` set to `must_block` or `block_or_zero` in the [part database](../../part-database.md#pins) is an error.
- At a `blocked` pin the rail may not exceed the pin's `abs_max`. This is not judged if the line also conducts to ground, because that divides the voltage.
- An amplifier that takes its supply through its output (`supplied`) is right.
- A rail and ground that an RF line connects through less than `short_max` in total are a short, whatever the parts on the line. Resistance in the line before the two ways part does not count.

The defaults of `feed_max` and `short_max` are chosen values.

A pin without `rf_dc` is not judged. An antenna that is grounded at DC, such as an inverted-F, is not recognized: the schematic does not show it. Check by hand that no antenna supply reaches one, also when a passive antenna replaces an active one.

**Fix.** A series capacitor between the DC feed and the RF pin or the shunt inductor. Give every antenna supply a current limiter, and take the feed out of variants with a passive antenna.

**References.** Maxim MAX2659 datasheet 19-0797 Rev 10, absolute maximum ratings (RFIN to GND +1 V) and DC characteristics (0.83 V at RFIN); pSemi PE4259 datasheet DOC-03694-5.01, Table 7; Skyworks SKY13351-378LF datasheet 201132I, Table 1; u-blox MAX-M10S data sheet UBX-20035208 R08, Table 12 (±5.5 V DC at RF_IN); u-blox MAX-M10S integration manual UBX-20053088 R05, §3.3.1 (current limiter R8 in the antenna supply) and Tables 52 and 54 (DC block and bias-T inductor).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RF-8"]`, or for one run with `--set RF-8.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RF-8.parts_max` | 8 parts | the most parts in series an RF signal is followed through |
| `RF-8.feed_max` | 10000 ohm | the largest resistance between a rail and an RF line that counts as a DC feed |
| `RF-8.short_max` | 100 ohm | the largest resistance from a rail over an RF line to ground that counts as a short |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RF-8` reports on it.

### `rf-8_dc_feeds`

<div class="berc-sheet" markdown>
![The test schematic rf-8_dc_feeds](../../assets/schematics/rf-8_dc_feeds.svg#only-light){ width="4410" }
![The test schematic rf-8_dc_feeds](../../assets/schematics/rf-8_dc_feeds-dark.svg#only-dark){ width="4410" }
</div>

```text
  error      RF-8 #e28      L12 feeds +3V3 to an RF line that L13 connects to ground, with no resistance in between
                            part L12, part L13
                            related: net +3V3
                            DC resistance = 0 Ω (derived the sum of the resistors between the rail and ground, inductors taken as 0 Ω)
                            fix: a series capacitor between the DC feed and the part to ground
                            input in1:2987f316bf7a56b2
  error      RF-8 #qd4      L4 feeds +3V3 to an RF line that L5 connects to ground, with no resistance in between
                            part L4, part L5
                            related: net +3V3
                            DC resistance = 0 Ω (derived the sum of the resistors between the rail and ground, inductors taken as 0 Ω)
                            fix: a series capacitor between the DC feed and the part to ground
                            input in1:2987f316bf7a56b2
  error      RF-8 #tmk      L1 feeds DC from +3V3 to U1.5 (INPUT), with no series capacitor in between
                            pin U1.5
                            related: net +3V3, part L1
                            DC at U1.5 = asks for a series capacitor at the pin (201132I table 1 p. 2) (partdb builtin:skyworks/sky13351.toml SKY13351-378LF)
                            +3V3 = 3.3 V (derived voltage from the net name)
                            fix: a series capacitor between the DC feed and the RF pin
                            input in1:8db173ed3b4ace0d
  error      RF-8 #qp1      L2 feeds DC from +3V3 to U2.3 (RFIN), with no series capacitor in between
                            pin U2.3
                            related: net +3V3, part L2
                            DC at U2.3 = asks for a series capacitor at the pin (19-0797 absolute maximum ratings p. 2, pin description p. 6) (partdb builtin:adi/max2659.toml MAX2659)
                            +3V3 = 3.3 V (derived voltage from the net name)
                            fix: a series capacitor between the DC feed and the RF pin
                            input in1:693433f77f6c994d
  error      RF-8 #knn      L3 feeds DC from +12V to U3.11 (RF_IN), more than the capacitor in the part takes
                            pin U3.11
                            related: net +12V, part L3
                            DC at U3.11 = at most 5.5 V (UBX-20035208 table 12 p. 11, note 19 p. 12) (partdb builtin:u-blox/max-m10s.toml MAX-M10S)
                            +12V = 12 V (derived voltage from the net name)
                            fix: a lower antenna supply, or a series capacitor between the DC feed and the RF pin
                            input in1:400139525457d9b7
```

<!-- berc:generated-end -->

# `RF-3` Suggest DC block caps between RF parts

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7 |

**Missing:** pins without `rf_dc` data; paths through filters and baluns.

**Data it needs:** graph, part classes, values, rails, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The RF pins whose part data says how they take DC, and the RF parts, antennas and coaxial connectors that their line reaches without a capacitor in between.

**What it catches.** An RF pin whose datasheet asks for a series capacitor on the board, joined to another RF part, an antenna, a coaxial connector or a shunt inductor to ground with no capacitor in between.

**Why it matters.** Many RF pins carry a DC level of their own: an amplifier that takes its supply through its output, an LNA input on its bias, a GaAs switch biased by its control voltages. Joined directly, one part's bias flows into the other and shifts its operating point, or an antenna or inductor that is grounded at DC shorts the bias. A series capacitor of a few tens of pF is close to a short at GHz and an open at DC, and is a usual series element of the π network anyway.

**Example.** An SPDT switch such as the SKY13351 between a transceiver and two antennas. Its datasheet says "must be DC blocked" at all three RF ports and its evaluation board has 100 pF at each of them. With the transceiver wired straight to INPUT, nothing keeps the DC level of the transceiver from the switch.

**How to check.** Start at each RF pin with `rf_dc` in the [part database](../../part-database.md#pins) and follow DC through resistors, inductors, ferrites and links up to `series_max` in total.

- `must_block` and `supplied`: the line must reach no other RF pin, antenna, coaxial connector or ground. A part that blocks DC inside (`blocked`) does not count.
- `block_or_zero`: an antenna or a connector brings no DC, and an inductor to ground holds the line at 0 V. Only another RF pin that may have a DC level counts.
- A pin that a rail feeds through less than `feed_max` is [RF-8](rf-8.md)'s.

A pin without `rf_dc` is not judged: many radios need no capacitor, and only the datasheet says so. Filters and baluns are not followed. The default of `feed_max` is a chosen value.

**Fix.** A series C0G capacitor next to the pin, with the value of the datasheet's application circuit: tens of pF at 2.4 GHz, more at lower frequencies.

**References.** Skyworks SKY13351-378LF datasheet 201132I, Table 1 (RF ports "must be DC blocked") and evaluation board p. 6 (100 pF); pSemi PE4259 datasheet DOC-03694-5.01, Table 7 ("DC blocked with an external series capacitor or held at 0 VDC"); Maxim MAX2659 datasheet 19-0797 Rev 10, pin description (RFIN requires a DC-blocking capacitor, RFOUT has one inside); TI TRF37A73 datasheet SLASE39, pin functions (DC bias and signal on RFOUT); u-blox MAX-M10S integration manual UBX-20053088 R05, §1.3 (RF_IN "DC blocked internally").

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RF-3"]`, or for one run with `--set RF-3.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RF-3.series_max` | 100 ohm | the largest series resistor an RF signal is followed through |
| `RF-3.parts_max` | 8 parts | the most parts in series an RF signal is followed through |
| `RF-3.feed_max` | 10000 ohm | the largest resistance between a rail and an RF line that counts as a DC feed |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RF-3` reports on it.

### `rf-3_dc_blocks`

<div class="berc-sheet" markdown>
![The test schematic rf-3_dc_blocks](../../assets/schematics/rf-3_dc_blocks.svg#only-light){ width="4410" }
![The test schematic rf-3_dc_blocks](../../assets/schematics/rf-3_dc_blocks-dark.svg#only-dark){ width="4410" }
</div>

```text
  suggestion RF-3 #swv      U1.1 (OUTPUT1) conducts DC to AE1: the datasheet asks for a series capacitor at the pin
                            pin U1.1
                            related: part AE1
                            DC at U1.1 = asks for a series capacitor at the pin (201132I table 1 p. 2) (partdb builtin:skyworks/sky13351.toml SKY13351-378LF)
                            fix: a series C0G capacitor next to the pin, with the value of the datasheet's application circuit
  suggestion RF-3 #w3w      U1.5 (INPUT) conducts DC to U9.4 (RF_IO): the datasheet asks for a series capacitor at the pin
                            pin U1.5
                            related: pin U9.4
                            DC at U1.5 = asks for a series capacitor at the pin (201132I table 1 p. 2) (partdb builtin:skyworks/sky13351.toml SKY13351-378LF)
                            fix: a series C0G capacitor next to the pin, with the value of the datasheet's application circuit
  suggestion RF-3 #pjw      U3.7 (RFOUT) conducts DC to AE3: the datasheet asks for a series capacitor between the pin and the next part
                            pin U3.7
                            related: part AE3
                            DC at U3.7 = asks for a series capacitor between the pin and the next part (SLASE39 pin functions p. 3) (partdb builtin:ti/trf37x73.toml TRF37A73)
                            fix: a series C0G capacitor next to the pin, with the value of the datasheet's application circuit
  suggestion RF-3 #143      U5.3 (RFIN) conducts DC to ground through L4: the datasheet asks for a series capacitor at the pin
                            pin U5.3
                            related: part L4
                            DC at U5.3 = asks for a series capacitor at the pin (19-0797 absolute maximum ratings p. 2, pin description p. 6) (partdb builtin:adi/max2659.toml MAX2659)
                            fix: a series C0G capacitor next to the pin, with the value of the datasheet's application circuit
  suggestion RF-3 #607      U7.5 (RFC) conducts DC to U13.4 (RF_IO): the datasheet asks for a series capacitor at the pin or a line at 0 V
                            pin U7.5
                            related: pin U13.4
                            DC at U7.5 = asks for a series capacitor at the pin or a line at 0 V (DOC-03694-5 table 7 p. 11) (partdb builtin:psemi/pe4259.toml PE4259)
                            fix: a series C0G capacitor next to the pin, with the value of the datasheet's application circuit
```

RF-3 also fires on the test schematics of other checks: `rf-4_test_access`.

<!-- berc:generated-end -->

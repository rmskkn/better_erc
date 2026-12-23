# `CONN-3` Unipolar protector on a bipolar signal

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on CFG-2 |

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The direction of each TVS and Zener diode from a line to ground, and what says that the line goes below ground: a CAN, RS-485 or RS-232 transceiver on it, or its range in the project file.

**What it catches.** A unidirectional TVS or ESD diode on a line whose normal signal goes below ground: CAN, RS-485, RS-232, analog audio, a ±10 V analog input, an AC sense line.

**Why it matters.** A unidirectional diode is forward biased below about −0.7 V. On a line that swings negative in normal operation it clamps every negative half: an RS-485 receiver must work from −7 V to +12 V common mode, CAN sees ground offsets between nodes, RS-232 idles at −5 to −15 V. The result is a distorted or dead bus, or a diode that carries the full driver current and burns.

**Example.** An SMF12A (unidirectional, 12 V) on each line of an RS-485 port: fine on the bench with both nodes on one supply, but a remote node with a 3 V ground offset pulls the A line below −0.7 V on every low bit; the diode conducts, the differential signal collapses and the bus sees framing errors. The bidirectional SMF12CA, or a two-channel RS-485 or CAN ESD part (TI ESD2CAN24-Q1, ±24 V), is the right part.

**How to check.** Take the direction of a protector from its description, its anode and cathode pins, and the `A` or `CA` at the end of its part number. If these disagree, the part is not judged. A line is bipolar if it reaches a bus pin of a CAN, RS-485 or RS-232 transceiver over at most 1 kΩ (`series_max`), or if `voltage` under `[nets]` in the project file runs from below to above 0 V. Each transceiver with one-way protectors gives one finding. Audio lines, op-amp outputs and AC sense lines count only if the project file states their range. `series_max` is a chosen value.

**Fix.** A bidirectional part with a working voltage above the signal's range in both directions (SSZB130 §2.1: "must not exceed the working voltage ... in either the negative or positive direction").

**References.** SSZB130 §2.1, §2.2, §3.3 (CAN: ±24 V parts), §3.13 (RS-485: "must be bidirectional", −7 V to 12 V); Wikipedia, CAN bus "Layers" (common-mode range, the 0 V rail).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."CONN-3"]`, or for one run with `--set CONN-3.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `CONN-3.series_max` | 1000 ohm | the series resistance up to which a protector still loads the line: a filter or damping resistor, not a divider |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CONN-3` reports on it.

### `conn-3_one_way_on_bus`

<div class="berc-sheet" markdown>
![The test schematic conn-3_one_way_on_bus](../../assets/schematics/conn-3_one_way_on_bus.svg#only-light){ width="2614" }
![The test schematic conn-3_one_way_on_bus](../../assets/schematics/conn-3_one_way_on_bus-dark.svg#only-dark){ width="2614" }
</div>

```text
  error      CONN-3 #hd4    D9, D10, D11 and D12 (SMF12A) conduct from a diode drop below ground, each on a line of the RS-232 bus of U5, which goes below ground: the clamp cuts that half of the signal off on /RX_A, /RX_B, /TX_A and /TX_B
                            part D9, part D10, part D11, part D12, part U5
                            related: net /RX_A, net /RX_B, net /TX_A, net /TX_B, pin U5.3
                            direction of D9 = one way (derived described as unidirectional)
                            direction of D10 = one way (derived described as unidirectional)
                            direction of D11 = one way (derived described as unidirectional)
                            direction of D12 = one way (derived described as unidirectional)
                            fix: a bidirectional protector with a standoff voltage above the range of the signal on both sides
  error      CONN-3 #qwr    D1 and D2 (SMF24A) conduct from a diode drop below ground, each on a line of the CAN bus of U1, which goes below ground: the clamp cuts that half of the signal off on /CAN1_H and /CAN1_L
                            part D1, part D2, part U1
                            related: net /CAN1_H, net /CAN1_L, pin U1.7
                            direction of D1 = one way (derived described as unidirectional)
                            direction of D2 = one way (derived described as unidirectional)
                            fix: a bidirectional protector with a standoff voltage above the range of the signal on both sides
  error      CONN-3 #1sn    D3 (SMF12A) conducts from a diode drop below ground, on a line of the RS-485 bus of U2, which goes below ground: the clamp cuts that half of the signal off on /BUS_A
                            part D3, part U2
                            related: net /BUS_A, pin U2.6
                            direction of D3 = one way (derived described as unidirectional)
                            fix: a bidirectional protector with a standoff voltage above the range of the signal on both sides
  error      CONN-3 #51b    D4 (SMF12A) conducts from a diode drop below ground, on a signal from -10 V to 10 V: the clamp cuts that half of the signal off on /SENSE
                            part D4
                            related: net /SENSE
                            range of /SENSE = -10 V to 10 V (project conn-3_one_way_on_bus.berc.toml nets."/SENSE".voltage)
                            direction of D4 = one way (derived described as unidirectional)
                            fix: a bidirectional protector with a standoff voltage above the range of the signal on both sides
```

<!-- berc:generated-end -->

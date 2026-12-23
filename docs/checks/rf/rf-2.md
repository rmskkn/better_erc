# `RF-2` RF net to connector without PI network

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** Fitted antennas and coaxial connectors, the RF pins of radios and of RF switches, amplifiers and front-end modules, and the capacitors, inductors and 0 Ω resistors between them, also those not fitted.

**What it catches.** An RF net that reaches an antenna or an RF connector (u.FL, SMA, MHF4) without a shunt-series-shunt (π) or series-shunt-series (T) group of footprints on the way.

**Why it matters.** The antenna is the part whose impedance the designer controls least: ground-plane size, housing, battery, PCB thickness and nearby parts all detune it, and so does a cable to an external antenna. Antenna vendors give matching values for their evaluation board only and tell you to expect different ones on yours. A π network costs three 0402 footprints; filled with one 0 Ω or a DC-block capacitor it is invisible when the antenna happens to be matched, and it is the only way to fix a mismatch without a new board spin. A VSWR above 2 (return loss under 9.5 dB) already costs link budget.

**Example.** A 2450AT18A100 chip antenna fed straight from a 50 Ω trace. Johanson's own evaluation board needs a 1.0 pF / 2.7 nH / 3.9 nH network to match it, and the datasheet notes that the values and topology on a client's PCB will be different. TI says the same for its inverted-F PCB antenna: add a π network close to the feed point.

**How to check.** From each antenna and coaxial connector, follow the signal back to an RF pin and look for a shunt part, a series part and another shunt part, or a series, a shunt and a series part (capacitors, inductors, 0 Ω; shunts may be unfitted; a capacitor and an inductor in series to ground, a harmonic trap, are one shunt). Report the antenna when no path has either. Not reported: a radio chip with no matching part at all (`RF-1`), a receive-only radio on a cable, because an active antenna drives the line itself, and a connector with two signals, which is a test connector in line. A feed that comes from a filter, a balun or a test connector in line is not judged.

**Fix.** Three footprints right at the feed point: shunt, series, shunt. Fit the series one with 0 Ω or a DC-block capacitor and leave the shunts DNP until the board is measured.

**References.** AN058 §3.4 (VSWR, pi-matching recommendation), §6.2.5 (antenna matching); SWRU120D §1; 2450AT18A100 "Mounting Considerations"; ESP32-C3 HDG §1.3.6 (CLC near the antenna).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RF-2"]`, or for one run with `--set RF-2.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RF-2.series_max` | 100 ohm | the largest series resistor an RF signal is followed through |
| `RF-2.parts_max` | 8 parts | the most parts in series an RF signal is followed through |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RF-2` reports on it.

### `rf-2_pi_network`

<div class="berc-sheet" markdown>
![The test schematic rf-2_pi_network](../../assets/schematics/rf-2_pi_network.svg#only-light){ width="2571" }
![The test schematic rf-2_pi_network](../../assets/schematics/rf-2_pi_network-dark.svg#only-dark){ width="2571" }
</div>

```text
  warning    RF-2 #6y7      U1.3 (ANT) goes straight to AE1: no footprints to match the antenna on this board
                            part AE1
                            related: pin U1.3
                            RF source = U1.3 (ANT) (derived RF pin by its name on a radio or an RF front-end part)
                            fix: a shunt, a series and a shunt footprint next to the feed point, the series one fitted with 0 Ω or a DC-block capacitor until the board is measured
  warning    RF-2 #33n      between U6.4 (RF_IO) and AE3 there is only C5 and L3: too few footprints to match the antenna on this board
                            part AE3
                            related: part C5, part L3, pin U6.4
                            RF source = U6.4 (RF_IO) (derived RF pin by its name on a radio or an RF front-end part)
                            fix: a shunt, a series and a shunt footprint next to the feed point, the series one fitted with 0 Ω or a DC-block capacitor until the board is measured
  warning    RF-2 #3pt      between U2.3 (ANT) and J2 there is only C1: too few footprints to match the antenna on this board
                            part J2
                            related: part C1, pin U2.3
                            RF source = U2.3 (ANT) (derived RF pin by its name on a radio or an RF front-end part)
                            fix: a shunt, a series and a shunt footprint next to the feed point, the series one fitted with 0 Ω or a DC-block capacitor until the board is measured
```

RF-2 also fires on the test schematics of other checks: `rf-1_tuning_network`, `rf-3_dc_blocks`, `rf-4_test_access`, `rf-8_dc_feeds`.

<!-- berc:generated-end -->

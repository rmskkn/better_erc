# `RF-1` RF port without tuning network

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The RF pins of radio chips, by the pin name (ANT, RF_P, LNA_IN, RFIO, and TX, RXp and RXn together on a sub-GHz chip) on a part whose description or library makes it a radio; antennas (an `AE` designator, an antenna symbol) and coaxial connectors; the capacitors, inductors and resistors on the path, also those not fitted.

**What it catches.** The RF pin of a radio chip wired straight to an antenna or a coaxial connector, with no footprint of a matching network anywhere on the path: no series inductor, capacitor or 0 Ω, and no shunt footprint.

**Why it matters.** A radio's RF port is rarely 50 Ω. Its optimum load is a complex impedance set by the PA and LNA and the package, and the vendor's reference design gets there with a small LC network that also filters the harmonics. Without it the transmitter sees a mismatch: less output power, more harmonics (a failed emissions test), worse sensitivity. The values depend on the board, so even a correct network needs footprints to tune. Modules have the network inside; chip-down designs copied from a module's pinout lose it.

**Example.** An ESP32-C3 chip-down design routes LNA_IN over a 50 Ω trace straight to a 2450AT18A100 chip antenna. Espressif asks for a CLC network close to the chip (C11 1.2-1.8 pF, L2 2.0-3.0 nH, C12 in 0201) tuned until S11 sits near the chip's conjugate point 35+j0 and S21 is below −35 dB at the second and third harmonics (4.8 and 7.2 GHz). Without it there is nothing to tune and nothing that suppresses the harmonics.

**How to check.** From each RF pin of a radio chip, follow the RF signal through capacitors, inductors, ferrites and resistors up to `series_max`. Report an antenna or coaxial connector reached with no capacitor, inductor or 0 Ω in series and no such footprint to ground. A path with a few of these parts is `RF-2`'s. A path that ends at a balun, filter, switch or front-end part is not judged, and neither is a radio that is a module or whose symbol does not say which it is. `RF1` next to `RF0` or `RF2` on a microcontroller is a port pin. The defaults of `series_max` and `parts_max`, here and in the other RF checks, are chosen values.

**Fix.** Copy the vendor's matching topology with its footprints next to the pin, even if some start as 0 Ω or DNP, and tune it on the real board with a network analyser.

**References.** ESP32-C3 HDG §1.3.6 "RF Circuit" and "RF Tuning", Table 2, §1.4.4; Wikipedia, Impedance matching.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RF-1"]`, or for one run with `--set RF-1.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RF-1.series_max` | 100 ohm | the largest series resistor an RF signal is followed through |
| `RF-1.parts_max` | 8 parts | the most parts in series an RF signal is followed through |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RF-1` reports on it.

### `rf-1_tuning_network`

<div class="berc-sheet" markdown>
![The test schematic rf-1_tuning_network](../../assets/schematics/rf-1_tuning_network.svg#only-light){ width="2571" }
![The test schematic rf-1_tuning_network](../../assets/schematics/rf-1_tuning_network-dark.svg#only-dark){ width="2571" }
</div>

```text
  warning    RF-1 #asj      U1.4 (RF_IO) of the radio chip goes straight to AE1: no footprint of a matching network is between them
                            part AE1, pin U1.4
                            RF port = U1.4 (RF_IO) (derived RF port by the pin's name on a radio)
                            fix: the matching network of the vendor's reference design next to the pin, with footprints to tune it
  warning    RF-1 #tte      U8.3 (TX) and U8.4 (RXp) of the radio chip goes straight to AE6: no footprint of a matching network is between them
                            part AE6, pin U8.3, pin U8.4
                            RF port = U8.3 (TX) and U8.4 (RXp) (derived RF port by the pin's name on a radio)
                            fix: the matching network of the vendor's reference design next to the pin, with footprints to tune it
  warning    RF-1 #6nz      U9.3 (RF_P) of the radio chip goes straight to AE7: no footprint of a matching network is between them
                            part AE7, pin U9.3
                            RF port = U9.3 (RF_P) (derived RF port by the pin's name on a radio)
                            fix: the matching network of the vendor's reference design next to the pin, with footprints to tune it
  warning    RF-1 #qbv      U10.3 (RF) of the radio chip goes straight to AE8: no footprint of a matching network is between them
                            part AE8, pin U10.3
                            RF port = U10.3 (RF) (derived RF port by the pin's name on a radio)
                            fix: the matching network of the vendor's reference design next to the pin, with footprints to tune it
  warning    RF-1 #asp      U2.4 (RF_IO) of the radio chip goes straight to J2: no footprint of a matching network is between them
                            part J2, pin U2.4
                            RF port = U2.4 (RF_IO) (derived RF port by the pin's name on a radio)
                            fix: the matching network of the vendor's reference design next to the pin, with footprints to tune it
```

RF-1 also fires on the test schematics of other checks: `rf-2_pi_network`.

<!-- berc:generated-end -->

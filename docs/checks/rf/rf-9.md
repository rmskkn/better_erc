# `RF-9` Radio with nothing on its RF port

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-10 |

**Missing:** one open port beside a port in use; separate power amplifiers.

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The RF pins of radios, the parts their signal passes, and the antenna, connector, resistor to ground or other part it ends at.

**What it catches.** A radio whose RF pins, followed through the matching network, reach no antenna, connector, load or other part: an unconnected pin, an unfitted 0 Ω or connector, or a matching network that stops at nothing.

**Why it matters.** A transmitter into an open reflects all of its power back into the PA. Datasheets limit the mismatch the PA survives: Semtech allows at most 10:1 VSWR at the SX126x antenna port, and Espressif warns that running with RF enabled and no antenna "may result in unstable behavior or potential damage to the RF circuit". Firmware that starts the radio stack by default makes this a real risk on a board where the antenna was left off.

**Example.** An SX1262 board whose antenna is a PCB trace drawn only in the layout: the schematic RF net ends at the last matching capacitor, and nothing tells a reviewer (or better_erc) whether an antenna is there. Or a variant where the u.FL is DNP to save cost while the firmware still transmits.

**How to check.** From each RF pin follow the fitted series parts. One of the pins must reach a part that is not a passive one, or a resistor to ground between `load_min` and `load_max`: chosen values around 50 Ω that also accept two 100 Ω resistors in parallel. An open pin counts on a radio chip and on a module whose part data says that it needs an antenna; on another module it may be right. Not reported: an RF pin on ground, a module with an antenna of its own, and an MCU whose RF pins all have a no-connect flag, because its radio is not used. One open port beside a port in use is not covered. A layout-only antenna should be in the schematic as a part (an `AE` designator, net-tie style), so the check can see it.

**Fix.** Put every antenna in the schematic as a part, fit a 50 Ω load or connector on variants without one, and keep the radio's transmitter off in firmware when no antenna is fitted.

**References.** SX1261/2 DS Table 3-3 (VSWR 10:1 at the antenna port); ESP32-C3 HDG §1.3.6 (note on running without an antenna).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RF-9"]`, or for one run with `--set RF-9.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RF-9.series_max` | 100 ohm | the largest series resistor an RF signal is followed through |
| `RF-9.parts_max` | 8 parts | the most parts in series an RF signal is followed through |
| `RF-9.load_min` | 40 ohm | the smallest resistor to ground that counts as an RF load |
| `RF-9.load_max` | 100 ohm | the largest resistor to ground that counts as an RF load |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RF-9` reports on it.

### `rf-9_open_ports`

<div class="berc-sheet" markdown>
![The test schematic rf-9_open_ports](../../assets/schematics/rf-9_open_ports.svg#only-light){ width="2571" }
![The test schematic rf-9_open_ports](../../assets/schematics/rf-9_open_ports-dark.svg#only-dark){ width="2571" }
</div>

```text
  warning    RF-9 #p0k      U1.4 (RF_IO) is not connected: no antenna, connector or load, and transmitting into an open can damage the power amplifier
                            pin U1.4
                            RF port = U1.4 (RF_IO) (derived RF port by the pin's name on a radio)
                            fix: an antenna, a connector or a 50 Ω load; a no-connect flag on an MCU whose radio is never turned on
  warning    RF-9 #gv9      U11.4 (RF_IO) reaches only D1: no antenna, connector or load, and transmitting into an open can damage the power amplifier
                            pin U11.4
                            related: part D1
                            RF port = U11.4 (RF_IO) (derived RF port by the pin's name on a radio)
                            fix: the antenna as a part in the schematic, also one drawn in copper only, or a connector or a 50 Ω load
  warning    RF-9 #qgh      U2.4 (RF_IO) reaches only C1 and L1: no antenna, connector or load, and transmitting into an open can damage the power amplifier
                            pin U2.4
                            related: part C1, part L1
                            RF port = U2.4 (RF_IO) (derived RF port by the pin's name on a radio)
                            fix: the antenna as a part in the schematic, also one drawn in copper only, or a connector or a 50 Ω load
  warning    RF-9 #ecy      U3.4 (RF_IO) reaches only C2, with J2 not fitted: no antenna, connector or load, and transmitting into an open can damage the power amplifier
                            pin U3.4
                            related: part C2, part J2
                            RF port = U3.4 (RF_IO) (derived RF port by the pin's name on a radio)
                            fix: the antenna as a part in the schematic, also one drawn in copper only, or a connector or a 50 Ω load
  warning    RF-9 #yvk      U6.3 (ANT) is not connected: no antenna, connector or load, and transmitting into an open can damage the power amplifier
                            pin U6.3
                            RF port = U6.3 (ANT) (partdb builtin:u-blox/nina-w10.toml NINA-W101)
                            fix: an antenna, a connector or a 50 Ω load; a no-connect flag on an MCU whose radio is never turned on
```

RF-9 also fires on the test schematics of other checks: `rf-2_pi_network`, `rf-5_front_end_controls`, `rf-6_radio_crystal_tolerance`.

<!-- berc:generated-end -->

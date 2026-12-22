# `USB-15` SuperSpeed pairs without an orientation mux

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-10 |

**Data it needs:** graph, part classes, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The SuperSpeed contacts of each Type-C receptacle (A2, A3, B10, B11 and B2, B3, A10, A11), followed through coupling capacitors, chokes and small series resistors, and the SuperSpeed pins of the ICs they reach.

**What it catches.** A SuperSpeed lane of an IC wired to only one set of TX/RX pairs of a Type-C receptacle (TX1/RX1 or TX2/RX2) while the other set goes nowhere, or both sets joined on the same pins. Either way there is no mux and no PHY that handles both orientations.

**Why it matters.** Which TX/RX pair set is live depends on the plug orientation and the cable twist; the spec requires "the functional equivalent of a switch" in both host and device to route the PHY to the connected pairs, steered by which CC pin is terminated. Without one, the link is SuperSpeed in one orientation and falls back to USB 2.0 (or fails) in the other.

**Example.** A USB 3 camera board routes its controller's single SuperSpeed lane to A2/A3 (TX1) and B11/B10 (RX1) only. Flipped, the camera enumerates as a High-Speed device at a tenth of the bandwidth. A HD3SS3212 between the PHY and both pair sets, its select pin driven by the CC controller's orientation output, fixes it.

**How to check.** On each Type-C receptacle where one set of pairs reaches an IC's SuperSpeed pins, the other set must reach a part on nets of its own: a mux, or a PHY with a second lane. Whether that part does handle both orientations, and whether its select input follows CC, is not checked. A plug is left out: its cable has one live lane.

**Fix.** A 2:1 SuperSpeed mux (HD3SS3212 class) steered by orientation, a controller with an integrated mux, or a dual-lane PHY.

**References.** Type-C §4.5.1.1 (data bus interface and plug flip-ability, Figure 4-3), Table 3-4 (pin assignments); TI, *HD3SS3212x Two-Channel Differential 2:1/1:2 USB3.1 Mux/Demux*, SLASE74F (2016), §10 (application), [ti.com/lit/ds/symlink/hd3ss3212.pdf](https://www.ti.com/lit/ds/symlink/hd3ss3212.pdf).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."USB-15"]`, or for one run with `--set USB-15.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `USB-15.series_max` | 10 ohm | the largest resistance in series with a lane that the lane is followed through |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only USB-15` reports on it.

### `usb-15_one_lane`

<div class="berc-sheet" markdown>
![The test schematic usb-15_one_lane](../../assets/schematics/usb-15_one_lane.svg#only-light){ width="3753" }
![The test schematic usb-15_one_lane](../../assets/schematics/usb-15_one_lane-dark.svg#only-dark){ width="3753" }
</div>

```text
  error      USB-15 #7eb    Type-C receptacle J1: SuperSpeed contacts J1.A2 (TX1+), J1.A3 (TX1-), J1.B10 (RX1-) and J1.B11 (RX1+) go to U1, and J1.A10 (RX2-), J1.A11 (RX2+), J1.B2 (TX2+) and J1.B3 (TX2-) go nowhere: SuperSpeed works in one plug orientation only
                            part J1, part U1
                            related: pin J1.A2, pin J1.A3, pin J1.A10, pin J1.A11, pin J1.B2, pin J1.B3, pin J1.B10, pin J1.B11, pin U1.1, pin U1.2, pin U1.3, pin U1.4
                            fix: a 2:1 SuperSpeed mux switched by the CC orientation, or a controller with both lanes on the connector
  error      USB-15 #gn8    Type-C receptacle J3: SuperSpeed contacts J3.A2 (TX1+), J3.A3 (TX1-), J3.B10 (RX1-) and J3.B11 (RX1+) are joined to J3.A10 (RX2-), J3.A11 (RX2+), J3.B2 (TX2+) and J3.B3 (TX2-) on the way to U4: the lane that is not plugged in hangs on the pairs as a stub
                            part J3, part U4
                            related: pin J3.A2, pin J3.A3, pin J3.A10, pin J3.A11, pin J3.B2, pin J3.B3, pin J3.B10, pin J3.B11, pin U4.1, pin U4.2, pin U4.3, pin U4.4
                            fix: a 2:1 SuperSpeed mux switched by the CC orientation, or a controller with both lanes on the connector
```

USB-15 also fires on the test schematics of other checks: `hs-12_lane_directions`, `hs-1_coupling_capacitors`, `hs-8_line_capacitance`.

<!-- berc:generated-end -->

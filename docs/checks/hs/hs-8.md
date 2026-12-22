# `HS-8` Protection capacitance too high for the data rate

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, CFG-2 |

**Missing:** DisplayPort and SATA lanes, limits by HDMI or USB 3 generation, USB ports of unstated speed.

**Data it needs:** graph, part classes, rails, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The line capacitance of protection parts, from the part data, and the bus of the lines they are on: USB 2.0 ports known to run at high speed, HDMI pairs, and USB 3 and PCIe lanes.

**What it catches.** An ESD or TVS part on a high-speed line whose capacitance is above what the data rate tolerates: by default over 4 pF on USB 2.0 high speed, over 1.2 pF on HDMI, and over 0.5 pF on USB 3 and PCIe lanes.

**Why it matters.** The diode capacitance is a shunt load at the worst place, right at the connector: it slows edges, reflects and adds insertion loss. A general-purpose TVS of 10-50 pF that is fine on a button or a UART closes the eye at 480 Mbit/s and kills a 5 Gbit/s lane outright.

**Example.** TI's own ratings show the scale: the TPD1E10B06 (12 pF) is rated for data rates up to 400 Mbit/s, below USB high speed; the TPD2E2U06 (1.5 pF typical) names USB 2.0 as its application; the TPD2EUSB30 (0.7 pF) supports more than 5 Gbit/s and the TPDxE05U06 (0.42-0.5 pF) up to 6 Gbit/s. A TPD1E10B06 pair on a high-speed USB port is the finding. An RCLAMP0502BA on a full-speed RP2350 port is not: 12 Mbit/s tolerates far more.

**How to check.** better_erc (`erc_checks/src/hs/hs_8.rs`) takes every fitted part with a `line_capacitance` in its part data (the typical figure, else the maximum) and compares it with the limit of the line it is on:

| Line | Recognised by | Setting | Source of the default |
|---|---|---|---|
| USB 2.0 high speed | The `speed` of the net in the project file, else the `usb_rate` of the transceivers in the part data, from `high_speed_rate` | `usb2_max` | TI SSZT796 table 1: under 4 pF |
| HDMI | A TMDS contact of an HDMI connector | `hdmi_max` | TI TPD12S016 datasheet: a protection chip for HDMI 1.4 that adds 1.0 to 1.2 pF to each TMDS line |
| USB 3, PCIe | The names of the net and its pins, or a Type-C SuperSpeed contact | `lane_max` | TI SSZT796 table 1: under 0.5 pF for USB at 5 Gbit/s |

These are guide values, not limits of the bus specifications. SSZT796 names stricter ones for faster links: 0.7 pF for HDMI 1.4, 0.5 pF for HDMI 2.0, 0.3 pF for USB at 10 Gbit/s and other fast serial links. Set the limits to those where the board runs that fast. A USB port whose speed nothing states is not judged, and neither is a part without a capacitance in its data. DisplayPort and SATA lanes are not judged.

**Fix.** Pick a part rated for the interface (the datasheet's data-rate line is the better guide than the thresholds above), with flow-through pinout, placed right at the connector (SPRAAR7 §3.13-3.14).

**References.** TI *ESD Fundamentals, Part 4: ESD Capacitance*, SSZT796 (2018), table 1; TI datasheets: *TPD12S016*, SLLSE96F, [ti.com](https://www.ti.com/lit/ds/symlink/tpd12s016.pdf); *TPD1E10B06*, SLLSEB1G, [ti.com](https://www.ti.com/lit/ds/symlink/tpd1e10b06.pdf); *TPD2E2U06*, SLLSEG9C, [ti.com](https://www.ti.com/lit/ds/symlink/tpd2e2u06.pdf); *TPDxEUSB30*, SLVSAC2G, §8.2.2.2, [ti.com](https://www.ti.com/lit/ds/symlink/tpd4eusb30.pdf); *TPDxE05U06*, SLVSBO7O, [ti.com](https://www.ti.com/lit/ds/symlink/tpd4e05u06.pdf); SPRAAR7 §3.13-3.14.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."HS-8"]`, or for one run with `--set HS-8.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `HS-8.max_hops` | 4 parts | how many parts in series (resistors, chokes, switches, capacitors) a line may pass between its two ends |
| `HS-8.series_max` | 100 ohm | the largest resistance between a USB transceiver and a protection part on its line |
| `HS-8.high_speed_rate` | 480000000 bit/s | the bit rate from which a USB 2.0 port is judged |
| `HS-8.usb2_max` | 0.000000000004 F | the highest capacitance a protection part may add to a line of a USB 2.0 high-speed port |
| `HS-8.hdmi_max` | 0.0000000000012 F | the highest capacitance a protection part may add to a TMDS line of HDMI |
| `HS-8.lane_max` | 0.0000000000005 F | the highest capacitance a protection part may add to a line of a USB 3 or PCIe lane |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only HS-8` reports on it.

### `hs-8_line_capacitance`

<div class="berc-sheet" markdown>
![The test schematic hs-8_line_capacitance](../../assets/schematics/hs-8_line_capacitance.svg#only-light){ width="1825" }
![The test schematic hs-8_line_capacitance](../../assets/schematics/hs-8_line_capacitance-dark.svg#only-dark){ width="1825" }
</div>

```text
  warning    HS-8 #gb8      D1 and D2 (PESD5V0S1UB): 152 pF on each protected line of the USB 2.0 high-speed link at J1, over the 4 pF that such a line takes
                            net /A_DM, net /A_DP, part D1, part D2
                            related: part J1
                            PESD5V0S1UB line capacitance = 152 pF (datasheet PESD5V0S1UB p. 4, at 0 V)
                            USB 2.0 high-speed limit = 4 pF (derived HS-8 default)
                            fix: take a protection part that its datasheet rates for USB 2.0 high-speed, and place it at the connector
                            input in1:8ed78c491359be19
  warning    HS-8 #s94      D6 and D7 (PESD5V0S1UB): 152 pF on each protected line of the USB 2.0 high-speed link at J4, over the 4 pF that such a line takes
                            net /D_DM, net /D_DP, part D6, part D7
                            related: part J4
                            PESD5V0S1UB line capacitance = 152 pF (datasheet PESD5V0S1UB p. 4, at 0 V)
                            USB 2.0 high-speed limit = 4 pF (derived HS-8 default)
                            fix: take a protection part that its datasheet rates for USB 2.0 high-speed, and place it at the connector
                            input in1:8ed78c491359be19
  warning    HS-8 #wan      D8 and D9 (PESD5V0S1UB): 152 pF on each protected line of the HDMI link at J5, over the 1.2 pF that such a line takes
                            net /E_D0_N, net /E_D0_P, part D8, part D9
                            related: part J5
                            PESD5V0S1UB line capacitance = 152 pF (datasheet PESD5V0S1UB p. 4, at 0 V)
                            HDMI limit = 1.2 pF (derived HS-8 default)
                            fix: take a protection part that its datasheet rates for HDMI, and place it at the connector
                            input in1:f027049dbc7c369d
  warning    HS-8 #pys      D11 (TPD4E1U06): 0.8 pF on each protected line of the USB 3 link at J6, over the 0.5 pF that such a line takes
                            net /F_TX_N, net /F_TX_P, part D11
                            related: part J6
                            TPD4E1U06 line capacitance = 0.8 pF (datasheet SLVSBQ9E table 5.6 p. 5, line to ground at 1 MHz)
                            USB 3 limit = 0.5 pF (derived HS-8 default)
                            fix: take a protection part that its datasheet rates for USB 3, and place it at the connector
                            input in1:66b66de704a4d99b
```

<!-- berc:generated-end -->

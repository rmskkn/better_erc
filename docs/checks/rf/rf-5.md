# `RF-5` RF switch, LNA or PA control pins floating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-9 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The control inputs of RF switches, amplifiers and front-end modules, by the pin name (CTRL, CONTROL1, V1, A and B, PA_EN, LNA_EN, HGM, TXEN); what drives or pulls their nets; the part data of the drivers for their level in reset.

**What it catches.** The control inputs of an RF switch, front-end module, LNA or PA left without a driver and a pull (error), or driven only by ports of an MCU or FPGA with no pull resistor (warning).

**Why it matters.** These are plain CMOS inputs with no defined default. Floating, they pick a random mode: the switch connects the antenna to the wrong port, the PA is enabled while the radio receives, or the LNA sits in the wrong gain. Since the MCU's pins float during reset and until firmware configures them, the front end can transmit noise or draw PA current at every boot, and a radio that drives the switch itself (SX1262 DIO2) only does so after firmware has enabled that function.

**Example.** A CC2592 range extender on a CC2530: PA_EN and LNA_EN select power down (both 0), RX (LNA_EN 1) or TX (PA_EN 1), HGM selects 11 dB or 6 dB of RX gain. With HGM left open the gain is undefined; with PA_EN and LNA_EN on GPIOs without pull-downs the part is not in power down while the CC2530 is in reset. A PE4259 switch with CTRL floating connects RFC to RF1 or RF2 at random.

**How to check.** Find the control pins of RF front-end parts. Report them when nothing drives or pulls the net, or when only controller ports drive it, no resistor pulls it and the part data gives the ports no level in reset. An enable pin on a port alone is `IO-3`'s. A pin with a pull inside the part, or one the datasheet allows open, is right. Without part data the missing inner pull is an assumption and the finding is an estimate.

**Fix.** A pull to the safe state on every control line (usually receive or power down: 10-100 kΩ to ground), or tie unused controls to a fixed level per the truth table.

**References.** CC2592 §8 (control terminal levels), Table 9-1 (control logic); PE4259 Table 5 and Table 6 (control logic truth tables); SX1261/2 DS §13.3.5 (SetDIO2AsRfSwitchCtrl).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RF-5` reports on it.

### `rf-5_front_end_controls`

<div class="berc-sheet" markdown>
![The test schematic rf-5_front_end_controls](../../assets/schematics/rf-5_front_end_controls.svg#only-light){ width="2608" }
![The test schematic rf-5_front_end_controls](../../assets/schematics/rf-5_front_end_controls-dark.svg#only-dark){ width="2608" }
</div>

```text
  error      RF-5 #z64      U10.7 (B): nothing drives or pulls it, so the path, gain or mode of U10 is undefined (estimate)
                            pin U10.7
                            related: part U10
                            U10.7 left open = no defined level (assumed no pull inside the part is known)
                            fix: a pull to the safe state, usually receive or power down, or a tie to a fixed level for an input that never changes
  error      RF-5 #1w3      U2.3 (CTRL): nothing drives or pulls it, so the path, gain or mode of U2 is undefined (estimate)
                            pin U2.3
                            related: part U2
                            U2.3 left open = no defined level (assumed no pull inside the part is known)
                            fix: a pull to the safe state, usually receive or power down, or a tie to a fixed level for an input that never changes
  error      RF-5 #xkc      U4.5 (HGM): nothing drives or pulls it, so the path, gain or mode of U4 is undefined (estimate)
                            pin U4.5
                            related: part U4
                            U4.5 left open = no defined level (assumed no pull inside the part is known)
                            fix: a pull to the safe state, usually receive or power down, or a tie to a fixed level for an input that never changes
  error      RF-5 #ggv      U9.6 (CONTROL1): nothing drives or pulls it, so the path, gain or mode of U9 is undefined (estimate)
                            pin U9.6
                            related: part U9
                            U9.6 left open = no defined level (assumed no pull inside the part is known)
                            fix: a pull to the safe state, usually receive or power down, or a tie to a fixed level for an input that never changes
  warning    RF-5 #246      U3.3 (V1) and U3.4 (V2): only U1.3 (PA9) and U1.4 (PA10) drives it and nothing pulls it, so the path, gain or mode of U3 is undefined from power-up and through every reset of U1 until its firmware sets the pin (estimate)
                            pin U3.3, pin U3.4
                            related: part U1, part U3, pin U1.3, pin U1.4
                            U3.3 left open = no defined level (assumed no pull inside the part is known)
                            U3.4 left open = no defined level (assumed no pull inside the part is known)
                            fix: a pull to the safe state, usually receive or power down, or a tie to a fixed level for an input that never changes
```

<!-- berc:generated-end -->

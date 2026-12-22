# `DRV-13` Low-side switch under a load with ground-referenced signals

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** Transistors that switch a net to ground, the parts whose ground pin is on that net, and the ICs that their other pins reach.

**What it catches.** An N-channel FET or NPN switching the ground of a load (a module, a sensor, a display) that also has signal lines to the rest of the board, referenced to the main ground.

**Why it matters.** With the switch off, the load's ground is no longer ground: it floats up towards its supply through the load's own circuitry. Its signal pins then sit far above their ground, the signals from the board drive its clamps (`BKF-2`), and its outputs push current back into the board's inputs. Low-side switching is fine for a plain load (an LED, a motor); it does not work for anything that talks to the board.

**Example.** A GPS module whose GND is switched by an NMOS to save power, with its UART on the MCU: with the switch off, the module's ground rises to about 3 V through its internals, its TX pin drives the MCU's RX near 3.3 V, and the MCU's TX powers the module through its RX clamp.

**How to check.** A part is a switched load when its ground pins are all on the drain or collector of a low-side transistor. The check reports it when one of its signal pins reaches, directly or through resistors, an IC whose ground is the one behind the transistor. Two parts behind the same switch may talk to each other. The check reports nothing for a load without such signals, for a part with a second ground (an isolator or a floating gate driver), for the midpoint of a half bridge, or for a transistor that only resistors control and that is therefore always on. A load behind a connector is seen only when the connector's pins are named, and a low-side switch inside an IC is not seen.

**Fix.** Switch the supply on the high side, or use a load switch with power-off-safe IO isolation.

**References.** SLVA716 §6 "NMOS Discrete Circuits"; catalogue `BKF-2`, `DRV-2`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-13` reports on it.

### `drv-13_switched_ground`

<div class="berc-sheet" markdown>
![The test schematic drv-13_switched_ground](../../assets/schematics/drv-13_switched_ground.svg#only-light){ width="2706" }
![The test schematic drv-13_switched_ground](../../assets/schematics/drv-13_switched_ground-dark.svg#only-dark){ width="2706" }
</div>

```text
  warning    DRV-13 #9pt    Q1 switches /RETURN_A, the ground of U2, but its signals U2.2 (TXD) go to U1 on /GND: with the switch off that ground floats up and current flows through the signals
                            net /RETURN_A, part U2
                            related: net /GND, part Q1, part U1, pin U2.2
                            fix: switch the supply on the high side, with the signals isolated or low while it is off
  warning    DRV-13 #ab4    Q2 switches /RETURN_B, the ground of U3, but its signals U3.2 (TXD) go to U1 on /GND: with the switch off that ground floats up and current flows through the signals
                            net /RETURN_B, part U3
                            related: net /GND, part Q2, part U1, pin U3.2
                            fix: switch the supply on the high side, with the signals isolated or low while it is off
```

<!-- berc:generated-end -->

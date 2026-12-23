# `ETH-10` PoE PD without isolation or classification resistor

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-5, NET-7 |

**Missing:** debug headers, other cables, metal cases; the class against the power drawn.

**Data it needs:** graph, part classes, values, rails, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The PoE powered device controllers that the part data describes: the detection and classification resistors their datasheet asks for, the nets of the negative supply before and after the controller's switch, and the ground pins of USB and HDMI connectors.

**What it catches.** A PoE powered device whose PD side is not isolated from everything a user or another cable can touch, or whose PD controller has no classification resistor (or no detection resistor).

**Why it matters.** IEEE 802.3 Clause 33 keeps the cable floating: the PSE's up to 57 V and the cable pairs must stay isolated from ground and every other system potential, tested at 1500 Vac. A PD converter that ties the cable side to the board ground is only acceptable when nothing else on the board reaches the outside; with a USB port, a debug header or a metal case it makes a ground loop through the PSE or a shock path. Without the class resistor the PSE sees class 0 and budgets 13 W, or a wrong resistor claims too little power and the PSE cuts the PD under load; without the 24.9 kΩ detection signature the PSE never turns power on.

**Example.** A TPS2378 PD followed by a non-isolated buck on a board that also has a USB-C port and two isolated CAN channels: the USB host's ground is now tied to a PoE pair. Same board with RCLS left out: a 25 W design negotiates class 0 and the PSE allows 13 W.

**How to check.** A classification or detection pin that is open, has no resistor to the pin its datasheet names, or has one outside the allowed values is a finding. A resistor that the controller has inside, or that its datasheet allows to be absent, is not asked for. For isolation, no ground pin of a USB or HDMI connector may be on the negative supply of the cable side, also not through ties, ferrites or inductors. Debug headers, other cables and metal cases are not judged, because nothing in a schematic says that a user reaches them, and the class is not compared with the power the board draws.

**Fix.** RDEN 24.9 kΩ, RCLS from the class table, and an isolated converter (flyback, active clamp forward) unless the product is fully enclosed with no other port.

**References.** TPS2378 §7.3.3 and Table 1 (class resistor), §7.3.4 (DEN 24.9 kΩ), §7.4.1 (PoE overview, IEEE 802.3at / Clause 33), §7.4.11 (cable isolated from ground, 1500 Vac); IEEE 802.3 Clause 33; Wikipedia, Power over Ethernet.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ETH-10` reports on it.

### `eth-10_powered_device`

<div class="berc-sheet" markdown>
![The test schematic eth-10_powered_device](../../assets/schematics/eth-10_powered_device.svg#only-light){ width="1373" }
![The test schematic eth-10_powered_device](../../assets/schematics/eth-10_powered_device-dark.svg#only-dark){ width="1373" }
</div>

```text
  error      ETH-10 #4mr    PoE powered device U2: its cable side is not isolated from J1 (both on GND), so a device plugged in there grounds the network cable
                            part J1, part U2
                            related: net GND
                            cable side = VSS and RTN (datasheet SLVSB99C pin functions p. 3)
                            fix: an isolated converter (flyback, active clamp forward) between the powered device and the rest of the board
  error      ETH-10 #x0n    PoE powered device U2: U2.3 (CLS) is open: the power source cannot tell how much power the device draws
                            pin U2.3
                            related: part U2, pin U2.4
                            classification resistor = 63.4 Ω to 1.27 kΩ (datasheet SLVSB99C table 1 p. 11)
                            fix: a classification resistor of 63.4 Ω to 1.27 kΩ from CLS to VSS
  error      ETH-10 #gz0    PoE powered device U3: the detection resistor of U3.2 (DEN), R5, is 10 kΩ, outside 23.75 kΩ to 26.25 kΩ
                            pin U3.2
                            related: part R5, part U3, pin U3.1
                            detection resistor = 23.75 kΩ to 26.25 kΩ (datasheet SLVSB99C section 7.3.4 p. 11)
                            R5 = 10k (sch eth-10_powered_device.kicad_sch)
                            fix: a detection resistor of 23.75 kΩ to 26.25 kΩ from DEN to VDD
                            input in1:17a1e341cc3c95fa
```

<!-- berc:generated-end -->

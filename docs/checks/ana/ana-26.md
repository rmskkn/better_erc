# `ANA-26` Signal on an analog switch or mux pin beyond the switch's supply

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, NET-10, CFG-2 |

**Missing:** the part's absolute maximum from part data (no fact key yet), NET-10 beyond one resistor.

**Data it needs:** graph, part classes, values, rails, rail voltages.

<!-- berc:facts-end -->

**Looks at.** The channel pins of analog switches and multiplexers (COM, NO, NC, S, D, X, Y, Z, D+ and D-), the voltages on their nets or one series resistor away, and the switch's supply pins.

**What it catches.** A channel pin whose net carries a voltage above the switch's highest supply or below its lowest supply (ground for a single-supply part) by more than 0.3 V. The voltage may also sit one series resistor away, for example 12 V through 1 kΩ on a switch powered from 3.3 V.

**Why it matters.** A CMOS analog switch has ESD diodes from each channel pin to its supply pins. Beyond the supply these diodes conduct. The signal back-powers the switch's rail and everything else on it, an off channel stops isolating, and the injected current can latch the part up. A series resistor only limits that current: the channel still sits on the diode. The usual absolute maximum of such a switch is its supply plus or minus 0.3 V. Fault-protected and overvoltage-tolerant parts are built to take more, and so are many USB data switches: the TS3USB221A's I/O pins take 5.5 V on a 3.3 V supply.

**Example.** A board has two TS3USB221A USB 2.0 muxes, U1 and U2, on `+3V3`. Their channel nets carry USB data and Type-C SBU lines with no stated voltage, so the check reports nothing. A voltage for those nets in the project file would let the check judge them.

**How to check.** Find the analog switches and multiplexers by part class: descriptions that say analog switch, analog multiplexer, bilateral switch, or a multiplexer that calls itself a switch; the KiCad `Analog_Switch` library. The supply span runs from the lowest supply voltage (at most 0 V) to the highest, taken from the nets on power-input pins or pins named VCC, VDD, V+, VSS, V-, VEE or GND. A switch with no supply rail of known voltage is skipped. Channel pins are found by name; input, output and power pins (select, enable) are left out. A channel net's voltage comes from the project file (CFG-2: one voltage or a range), else from a rail name, else from the far side of one fitted two-pin resistor. Following longer paths waits for NET-10. A part whose description says USB, tolerant, fault-protected or overvoltage is judged only below its lowest supply, until part data gives its absolute maximum. The `margin` parameter (0.3 V) sets how far beyond the supply a signal may go.

**Fix.** Keep the signal within the switch's supply. Use a fault-protected switch, supplies that span the signal, or a clamp or divider before the switch.

**References.** TI SCDS277 (TS3USB221A) Rev C, §5.1 Absolute Maximum Ratings and §5.3 Recommended Operating Conditions, p. 4: switch I/O voltage −0.5 V to 7 V; data I/O 0 V to 5.5 V on a 2.3 V to 3.6 V supply.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ANA-26"]`, or for one run with `--set ANA-26.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ANA-26.margin` | 0.3 V | How far a signal may go beyond the switch's supply pins: the usual absolute maximum of a CMOS analog switch is its supply plus or minus 0.3 V |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-26` reports on it.

### `ana-26_switch_supply`

<div class="berc-sheet" markdown>
![The test schematic ana-26_switch_supply](../../assets/schematics/ana-26_switch_supply.svg#only-light){ width="1156" }
![The test schematic ana-26_switch_supply](../../assets/schematics/ana-26_switch_supply-dark.svg#only-dark){ width="1156" }
</div>

```text
  error      ANA-26 #nxc    U1.6 (NC) sees -12 V, beyond U1's supply 0 V to 3.3 V (+3V3, GND): its ESD diode to the negative supply conducts and the switch leaks into the other channels or latches up
                            net -12V, part U1, pin U1.6
                            related: net +3V3, net GND
                            voltage of -12V = -12 V (derived voltage from the net name)
                            margin = 300 mV (derived ANA-26 default)
                            fix: keep the signal within the switch's supply: a fault-protected switch, supplies that span the signal, or a clamp or divider before the switch
  error      ANA-26 #dkw    U4.8 (1D-) sees -12 V, beyond U4's supply 0 V to 3.3 V (+3V3, GND): its ESD diode to the negative supply conducts and the switch leaks into the other channels or latches up
                            net -12V, part U4, pin U4.8
                            related: net +3V3, net GND
                            voltage of -12V = -12 V (derived voltage from the net name)
                            margin = 300 mV (derived ANA-26 default)
                            fix: keep the signal within the switch's supply: a fault-protected switch, supplies that span the signal, or a clamp or divider before the switch
  error      ANA-26 #s4j    U2.4 (COM) sees -20 V to 20 V, beyond U2's supply 0 V to 3.3 V (+3V3, GND): its ESD diodes to both supplies conduct, back-power the rails and let the signal leak into the other channels
                            net /FAULT, part U2, pin U2.4
                            related: net +3V3, net GND
                            voltage of /FAULT = -20 V to 20 V (project ana-26_switch_supply.berc.toml nets."/FAULT".voltage)
                            margin = 300 mV (derived ANA-26 default)
                            fix: keep the signal within the switch's supply: a fault-protected switch, supplies that span the signal, or a clamp or divider before the switch
  error      ANA-26 #f5p    U2.6 (NC) sees 7 V through R3 from /INJ, beyond U2's supply 0 V to 3.3 V (+3V3, GND): its ESD diode to the positive supply conducts, back-powers that rail and lets the signal leak into the other channels
                            net /NC_2, part U2, pin U2.6
                            related: net +3V3, net /INJ, net GND, part R3
                            voltage of /INJ = 7 V (project ana-26_switch_supply.berc.toml nets."/INJ".voltage)
                            margin = 300 mV (derived ANA-26 default)
                            fix: keep the signal within the switch's supply: a fault-protected switch, supplies that span the signal, or a clamp or divider before the switch
  error      ANA-26 #prn    U1.5 (NO) sees 12 V through R1 from +12V, beyond U1's supply 0 V to 3.3 V (+3V3, GND): its ESD diode to the positive supply conducts, back-powers that rail and lets the signal leak into the other channels
                            net /NO_1, part U1, pin U1.5
                            related: net +3V3, net +12V, net GND, part R1
                            voltage of +12V = 12 V (derived voltage from the net name)
                            margin = 300 mV (derived ANA-26 default)
                            fix: keep the signal within the switch's supply: a fault-protected switch, supplies that span the signal, or a clamp or divider before the switch
```

<!-- berc:generated-end -->

# `SHORT-9` Power to ground through a forward-biased diode or a body diode

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, rails, rail voltages, signal following.

<!-- berc:facts-end -->

**Looks at.** Diodes, Zeners, one-way TVS diodes and MOSFET body diodes straight between two power nets, and the voltages of both nets.

**What it catches.** A diode with its anode on a rail and its cathode on ground (or on a lower rail by more than a diode drop), and a MOSFET whose body diode points the same way, from a higher rail to a lower one.

**Why it matters.** A diode that should be reverse-biased (a clamp, a reverse-polarity diode, a TVS drawn as a diode) and is drawn forward is a short at power-up: the rail supplies whatever the diode can take until it fails, then usually shorted. The same with a FET whose source and drain were swapped in the symbol: the body diode conducts no matter the gate.

**Example.** A reverse-polarity diode across a 12 V input, drawn with the anode on `+12V` and the cathode on `GND`: the bench supply goes into current limit at turn-on, on a battery the diode explodes.

**How to check.** Diodes from pin names (A/K) and FETs from pin names and channel type (`LIB-3`); for each, the voltages of the two nets (`NET-5`) tell whether the diode is forward-biased in normal operation. The check reports one with more than `forward_voltage` (1 V, a chosen value) across it at any voltage the two rails may have; a series diode that drops a supply on purpose stays below that. A ground counts as 0 V, and a rail without a known voltage is not judged. LEDs are left to [`DRV-17`](../drv/drv-17.md).

**Fix.** Turn the diode around; swap source and drain of the FET (`DRV-11`).

**References.** SLVA139 Figures 1-3 (series diode, NMOS in the ground return, PMOS in the power path: which way the diode must point); catalogue `DRV-11`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SHORT-9"]`, or for one run with `--set SHORT-9.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SHORT-9.forward_voltage` | 1 V | the voltage across a diode, anode over cathode, above which it counts as a short; a diode in series with a supply on purpose drops less |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SHORT-9` reports on it.

### `short-9_forward_diodes`

<div class="berc-sheet" markdown>
![The test schematic short-9_forward_diodes](../../assets/schematics/short-9_forward_diodes.svg#only-light){ width="2256" }
![The test schematic short-9_forward_diodes](../../assets/schematics/short-9_forward_diodes-dark.svg#only-dark){ width="2256" }
</div>

```text
  error      SHORT-9 #k73   D1 conducts from +12V (12 V) to GND (0 V): nothing limits the current through it
                            net +12V, net GND, part D1
                            +12V voltage = 12 V (derived voltage from the net name)
                            fix: turn the diode around, or correct the net it is on
                            input in1:ec89ed3aa20a960c
  error      SHORT-9 #3x6   D3 conducts from +5V (5 V) to +3V3 (3.3 V): nothing limits the current through it
                            net +3V3, net +5V, part D3
                            +5V voltage = 5 V (derived voltage from the net name)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            fix: turn the diode around, or correct the net it is on
                            input in1:cd6b74d785b8f9bb
  error      SHORT-9 #vcd   the body diode of Q1 conducts from +5V (5 V) to +3V3 (3.3 V): nothing limits the current through it
                            net +3V3, net +5V, part Q1
                            +5V voltage = 5 V (derived voltage from the net name)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            fix: swap source and drain, so the body diode points to the higher voltage
                            input in1:cd6b74d785b8f9bb
  error      SHORT-9 #a9a   D5 conducts from +5V (5 V) to GND (0 V): nothing limits the current through it
                            net +5V, net GND, part D5
                            +5V voltage = 5 V (derived voltage from the net name)
                            fix: turn the diode around, or correct the net it is on
                            input in1:ac2cd11dc3bb2a0e
```

<!-- berc:generated-end -->

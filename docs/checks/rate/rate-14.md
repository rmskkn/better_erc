# `RATE-14` TVS clamp above the protected pin's maximum

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, CFG-5 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data. **Folds in:** [`PIN-9`](../pin/pin-9.md).

<!-- berc:facts-end -->

**Looks at.** The standoff, Zener and clamping voltages of the diodes from a signal to ground, and the absolute maximum of the IC pins on the same line, all from the part database.

**What it catches.** A TVS or Zener diode on a signal that lets the line go above the absolute maximum of the IC pin it is meant to protect. Clamps on rails and power inputs belong to `PIN-9`.

**Why it matters.** A TVS does not hold the line at its standoff voltage: it starts conducting at its breakdown voltage and, at the surge current, clamps at a voltage well above it. If that is higher than the protected pins can stand, the TVS conducts, and the IC fails anyway. A TVS chosen by standoff voltage alone often clamps at one and a half to two times that voltage.

**Example.** Two lines go to a level translator's 3.3 V side, whose pins stand 4.6 V at most, and each has a 5.6 V Zener diode to ground. The Zener diode conducts from 5.2 V at the earliest, so the translator's own structures take the whole overload. A 3.6 V type conducts in time.

**How to check.** For each TVS and Zener diode from a signal to ground, take the lowest absolute maximum of the IC pins on the line, over ferrites, windings and 0 Ω links. Report the diode if it still is off at that voltage: a TVS by its standoff voltage, a Zener diode by its lowest Zener voltage. Report it too if its clamping voltage is above the limit at a pulse of 100 µs or longer (`pulse_min`, a chosen value between the usual 8/20 µs and 10/1000 µs pulses). A shorter pulse (8/20 µs) is not compared, because the pin's own ESD structure takes part of it. A line with a resistor in front of the pin, or with another diode that conducts lower, is left out.

**Fix.** A TVS with a lower clamping voltage (a standoff just above the rail's maximum), series resistance between the TVS and the pin to share the surge, or a protected IC with a higher rating.

**References.** Wikipedia, Transient-voltage-suppression diode ([en.wikipedia.org/wiki/Transient-voltage-suppression_diode](https://en.wikipedia.org/wiki/Transient-voltage-suppression_diode)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RATE-14"]`, or for one run with `--set RATE-14.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RATE-14.pulse_min` | 0.0001 s | the shortest pulse whose clamping voltage is compared: a pin's own ESD structure takes part of a shorter one (8/20 µs) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-14` reports on it.

### `rate-14_signal_clamps`

<div class="berc-sheet" markdown>
![The test schematic rate-14_signal_clamps](../../assets/schematics/rate-14_signal_clamps.svg#only-light){ width="2653" }
![The test schematic rate-14_signal_clamps](../../assets/schematics/rate-14_signal_clamps-dark.svg#only-dark){ width="2653" }
</div>

```text
  warning    RATE-14 #06x   D1 and D2 (MM5Z5V6T1G) on /IN1 and /IN2 stay off up to 5.2 V, not below the absolute maximum of 4.6 V at U1.4 (A1) and U1.6 (A2): the pin is overloaded before the clamp takes the surge
                            part D1, part D2, part U1
                            related: net /IN1, net /IN2, pin U1.4, pin U1.6
                            highest voltage the clamp surely stays off at = 5.2 V (MM5Z2V4T1D electrical characteristics p. 3) (partdb builtin:onsemi/mm5z.toml MM5ZxxxT1G)
                            U1.4 absolute maximum = 4.6 V (SCES640L table 5.1 p. 4, pull-up p. 17) (partdb builtin:ti/txs0102.toml TXS0102)
                            fix: a clamp with a lower voltage that is still above the signal, a resistor between the clamp and the pin, or an IC whose pins stand more
                            input in1:d74a17565f6cea8f
  warning    RATE-14 #fbj   D3 (SMF5.0A) on /IN3 clamps to 9.2 V, above the absolute maximum of 6.5 V at U2.2 (A): the pin is overloaded before the clamp takes the surge
                            part D3, part U2
                            related: net /IN3, pin U2.2
                            highest voltage the clamp surely stays off at = 5 V (LITTELFUSE-SMF p. 2) (partdb builtin:littelfuse/smf.toml SMF)
                            U2.2 absolute maximum = 6.5 V (SCES351Y table 5.1 p. 4, table 5.3 p. 5, power-down current p. 6) (partdb builtin:ti/sn74lvc1g17.toml SN74LVC1G17)
                            clamping voltage = 9.2 V (LITTELFUSE-SMF p. 2) (partdb builtin:littelfuse/smf.toml SMF)
                            fix: a clamp with a lower voltage that is still above the signal, a resistor between the clamp and the pin, or an IC whose pins stand more
                            input in1:5ec0c6b3eb22ec5b
```

<!-- berc:generated-end -->

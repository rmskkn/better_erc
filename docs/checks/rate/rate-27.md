# `RATE-27` Resistor pulse energy above its pulse rating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-23, CFG-5, CFG-7, RPT-26 |

**Missing:** gate resistors, surges on connector lines; only the CRCW series has pulse curves.

**Data it needs:** graph, part classes, values, rail voltages, signal following, passive roles, passive technology. **Folds in:** [`PAS-19`](../pas/pas-19.md).

<!-- berc:facts-end -->

**Looks at.** Resistors beside the switch of a supply, resistors that a transistor or switch puts across a rail, and the resistors of RC snubbers at a converter's switching node; the voltage, the capacitance they charge or discharge, the converter's frequency, and the single-pulse curve and power rating of each order code.

**What it catches.** A resistor that takes a pulse of known energy (an inrush limiter charging bulk capacitance, a bleeder or discharge resistor emptying a capacitor, a pre-charge resistor, a gate resistor of a large FET, a snubber resistor, a series resistor in front of a surge clamp) whose single-pulse or repetitive pulse rating at that duration is below it.

**Why it matters.** A resistor's continuous power rating says nothing about a millisecond pulse: for pulses shorter than a few hundred microseconds the heat cannot leave the element, and the limit is the element's mass and construction. Standard thick-film chips with small trimmed elements are the weakest; anti-surge thick film, thin-film MELF and wirewound take orders of magnitude more (Vishay: wirewound about 1000 times its rated power for 3 ms). A pre-charge resistor charging 1000 µF to 400 V absorbs 80 J.

**Example.** A 0603 100 Ω resistor as the pre-charge path of a 470 µF capacitor on a 48 V input: 0.54 J in a few tens of milliseconds, beyond any 0603's pulse curve.

**How to check.** For a resistor that charges or discharges the capacitors of a rail, the pulse starts at `V² / R` and falls exponentially. It heats the resistor as a rectangular pulse of the same power that lasts `R × C / 2`, with the energy `½ C V²`. The check compares that power with the single-pulse curve of the order code, read between the points of its data sheet on logarithmic scales. `pulse_max` is the largest part of the curve to use, 1 by default, which is the curve itself. A pulse shorter than 10 µs is not judged, and for one longer than 1 s the power at 1 s counts.

- **Inrush**: a resistor up to 1 kΩ between two rails, with a transistor or switch beside it that shorts it later. The side that a connector, battery or regulator feeds charges the capacitors of the other side.
- **Discharge**: a resistor from a rail to ground in series with a transistor or switch, with nothing else on the net between the two.
- **Snubber**: a resistor in series with a capacitor at the switching node of a converter whose frequency is known. It takes `C × V² × f` on average, and its rated power must be `derating.resistor_p` times that.

A resistor whose data gives no curve is not judged. Gate resistors, and resistors on a connector line that take a surge, are not covered: for the latter, `PAS-19` looks at the technology.

**Fix.** A pulse-rated part (anti-surge thick film, MELF, wirewound, a ceramic composition resistor for high energy), several in series, or an NTC or active limiter.

**References.** Keys of the [PAS page](../pas/index.md) reference list: V-PULSE12 (also the rectangular pulse equal to an exponential one); V-MELF; P-ERJP; R-ESR; V-ICL (NTC energy ratings).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RATE-27"]`, or for one run with `--set RATE-27.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RATE-27.pulse_max` | 1 | the largest part of its single-pulse power that a resistor may take |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-27` reports on it.

### `rate-27_resistor_pulses`

<div class="berc-sheet" markdown>
![The test schematic rate-27_resistor_pulses](../../assets/schematics/rate-27_resistor_pulses.svg#only-light){ width="2764" }
![The test schematic rate-27_resistor_pulses](../../assets/schematics/rate-27_resistor_pulses-dark.svg#only-dark){ width="2764" }
</div>

```text
  warning    RATE-27 #vs3   R1 charges 470 µF on +48V_AF from +48V_A: 0.54 J, as in a pulse of 23 W for 23.5 ms, in which R1 CRCW0603100RFKEA stands 627 mW
                            part R1
                            related: net +48V_A, net +48V_AF, part C1
                            +48V_A voltage = 48 V (derived voltage from the net name)
                            R1 CRCW0603100RFKEA pulse power = 627 mW (datasheet Vishay D/CRCW e3 Standard Thick Film Chip Resistors (Document Number 20035, revision 14-Apr-2026), p. 5, single pulse, read from the graph)
                            fix: a pulse-rated resistor (anti-surge thick film, MELF or wirewound), a larger case, several in series, or an NTC made for the energy
                            input in1:7cfa96d88a879c62
  warning    RATE-27 #nc6   R3 discharges 1 mF on +12V_C when Q3 closes: 0.07 J, as in a pulse of 1.44 W for 50.0 ms, in which R3 CRCW0805100RFKEA stands 696 mW
                            part R3
                            related: net +12V_C, part C3, part Q3
                            +12V_C voltage = 12 V (derived voltage from the net name)
                            R3 CRCW0805100RFKEA pulse power = 696 mW (datasheet Vishay D/CRCW e3 Standard Thick Film Chip Resistors (Document Number 20035, revision 14-Apr-2026), p. 5, single pulse, read from the graph)
                            fix: a pulse-rated resistor (anti-surge thick film, MELF or wirewound), a larger case, or a higher value where the discharge may take longer
                            input in1:68c8dfed271f3c1c
  warning    RATE-27 #z7r   R5 takes the charge of C5 twice in each period of U5, about 86.4 mW at the 24 V of +24V: R5 CRCW060310R0FKEA is rated for 100 mW, less than 2 times that
                            part R5
                            related: net +24V, part C5, part U5
                            +24V voltage = 24 V (derived voltage from the net name)
                            derating.resistor_p = 2 (derived default derating.resistor_p)
                            R5 CRCW060310R0FKEA power rating = 100 mW (datasheet Vishay D/CRCW e3 Standard Thick Film Chip Resistors (Document Number 20035, revision 14-Apr-2026), p. 1-2, standard operation mode)
                            U5 switching frequency = 150 kHz (datasheet SNVS124G table 7.9 p. 7)
                            fix: a resistor with a higher power rating, or a smaller snubber capacitor
                            input in1:775bc815e17ce5e7
```

<!-- berc:generated-end -->

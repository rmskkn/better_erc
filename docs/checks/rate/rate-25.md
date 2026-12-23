# `RATE-25` Capacitor ripple current rating below the RMS current it carries

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-5, CFG-7, RPT-3 |

**Missing:** PFC bulk and snubber capacitors, frequency and temperature multipliers.

**Data it needs:** graph, part classes, values, rail voltages, pin roles, signal following, passive technology, part data, project file: nets.current.

<!-- berc:facts-end -->

**Looks at.** The capacitors from the input and from the output of a step-down or step-up converter to ground, their capacitance, ESR and rated ripple current, the converter's frequency and inductor, the two voltages, and the load that the project file states.

**What it catches.** A capacitor whose ripple current rating, at the circuit's frequency and the board's temperature, is below the RMS current it carries: a buck converter's input capacitors (about half the output current RMS at 50 % duty), a boost's output capacitors, PFC and rectifier bulk capacitors, snubber and resonant capacitors.

**Why it matters.** Ripple current heats a capacitor by `I² × ESR`. Electrolytics' lifetime is set by their core temperature, so ripple above the rating shortens it directly (Nichicon: the temperature rise grows with the square of the ripple ratio); polymers and MLCCs have ratings too, and a film capacitor's rating limits its self-heating. The ratings are given at a frequency and a temperature with multipliers for others.

**Example.** A step-down converter makes 5 V at 2.5 A from 12 V. Its input capacitors carry 1.2 A RMS together. A lone 100 µF electrolytic of 8 mm diameter, rated for 300 mA, gets four times what it may carry. With 20 µF of ceramic beside it, its share falls to about 220 mA.

**How to check.** State the load as `current` of the output net under `[nets]` in the project file. The check computes the RMS current of the capacitors for a converter without losses, at the nominal input voltage. Where the input has a range that takes in twice the output voltage, a step-down converter's input current is highest there, up to half the load current: compare that by hand. The input of a step-down converter and the output of a step-up converter carry pulses of the load current; the other side carries the ripple of the inductor. Capacitors in parallel share the current by their impedance, harmonic by harmonic. A neighbour whose ESR is not stated counts as having none, and the capacitors behind a ferrite bead count too, so that the share of the judged capacitor is never too high.

The share of each order code is compared with its `ripple_current` in the part data. `load_max` is the largest part of the rating to use, 1 by default, which is the rating itself. A lower value, such as 0.8, gives a wet electrolytic a longer life. One finding covers the input of a converter, and one its output.

The rating is the one at 100 kHz and the highest temperature of the capacitor; the factors of the data sheet for other frequencies and temperatures are not applied. A capacitor without a stated rating is not judged, nor is a converter whose frequency, inductor or load is not known, or whose inductor current stops within each period.

**Fix.** More capacitors in parallel, a part with a higher ripple rating (polymer, a larger case), or a lower ripple design.

**References.** Texas Instruments: SLYT670, *How to select input capacitors for a buck converter* (input capacitors); SLVA477C, *Basic Calculation of a Buck Converter's Power Stage*; SLVA372D, *Basic Calculation of a Boost Converter's Power Stage*; SLVA061, *Understanding Boost Power Stages in Switchmode Power Supplies* (output capacitors). Keys of the [PAS page](../pas/index.md) reference list: NIC-AL (ripple heating `Δt = I²R / (βA)`); CDE-AL; VIS-FILM.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RATE-25"]`, or for one run with `--set RATE-25.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RATE-25.load_max` | 1 | the largest part of its rated ripple current that a capacitor may carry; less keeps an electrolytic cooler and gives it a longer life |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-25` reports on it.

### `rate-25_ripple_current`

<div class="berc-sheet" markdown>
![The test schematic rate-25_ripple_current](../../assets/schematics/rate-25_ripple_current.svg#only-light){ width="2698" }
![The test schematic rate-25_ripple_current](../../assets/schematics/rate-25_ripple_current-dark.svg#only-dark){ width="2698" }
</div>

```text
  warning    RATE-25 #f45   ripple current at the input of U1 with 2.5 A of +5V_A: C1 EEEFK1E101P carries about 1.24 A RMS and is rated for 300 mA
                            part C1
                            related: net +5V_A, net +12V_A, part L1, part U1
                            L1 inductance = 33 µH (sch rate-25_ripple_current.kicad_sch)
                            +12V_A voltage = 12 V (derived voltage from the net name)
                            +5V_A voltage = 5.031 V (derived the reference of U1 (partdb builtin:ti/lm2596.toml LM2596) through its divider R11, R12)
                            C1 EEEFK1E101P rated ripple current = 300 mA (partdb builtin:panasonic/eee-fk.toml EEE-FK E 300 mA (2) ripple_current)
                            U1 switching frequency = 150 kHz (datasheet SNVS124G table 7.9 p. 7)
                            +5V_A current = 2.5 A (project rate-25_ripple_current.berc.toml nets."+5V_A".current)
                            fix: a capacitor with a higher rated ripple current, more of them in parallel, or ceramic capacitors beside it
                            input in1:c6fdaa677d602326
  warning    RATE-25 #wpv   ripple current at the output of U2 with 2.5 A of +5V_B: C12 EEEFK1E331P carries about 1.2 A RMS and is rated for 600 mA
                            part C12
                            related: net +5V_B, net +12V_B, part L2, part U2
                            L2 inductance = 4.7 µH (sch rate-25_ripple_current.kicad_sch)
                            +12V_B voltage = 12 V (derived voltage from the net name)
                            +5V_B voltage = 5.031 V (derived the reference of U2 (partdb builtin:ti/lm2596.toml LM2596) through its divider R21, R22)
                            C12 EEEFK1E331P rated ripple current = 600 mA (partdb builtin:panasonic/eee-fk.toml EEE-FK F 600 mA (2) ripple_current)
                            U2 switching frequency = 150 kHz (datasheet SNVS124G table 7.9 p. 7)
                            +5V_B current = 2.5 A (project rate-25_ripple_current.berc.toml nets."+5V_B".current)
                            fix: a capacitor with a higher rated ripple current, more of them in parallel, or ceramic capacitors beside it
                            input in1:b56534becd901d15
```

RATE-25 also fires on the test schematics of other checks: `rate-26_electrolytic_life`.

<!-- berc:generated-end -->

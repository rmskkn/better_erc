# `RATE-31` Capacitors in series without voltage balancing

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, CFG-5, CFG-7 |

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following.

<!-- berc:facts-end -->

**Looks at.** Strings of polarized capacitors or supercapacitors in series, the voltage across the string, each capacitor's rating, and the resistors across each.

**What it catches.** Two or more supercapacitors or electrolytic capacitors in series across a voltage higher than one can take, without a balancing resistor (or an active balancer) across each.

**Why it matters.** In DC steady state the voltage divides by leakage, not capacitance, and leakage of supercapacitors and electrolytics varies widely: the cell with the least leakage takes most of the voltage and is overstressed. Eaton: with ±20 % cells on a 5 V supply, one cell sees 3 V, its surge rating; balancing resistors should draw at least 50 times the worst-case leakage (3.3 to 22 kΩ for their cells), or use active balancing.

**Example.** Two 2.7 V supercapacitors in series on a 5 V hold-up rail with no resistors across them.

**How to check.** A string is a chain of capacitors whose middle nets carry nothing else but resistors across those capacitors, other capacitors and test points. Any other part on a middle net, such as a balancing IC, a clamp or a tap, makes the check quiet. So do two capacitors back to back, which form one bipolar capacitor.

The voltage across the string is the difference between its two ends, from the rails' highest voltages and 0 V for a ground. The string is reported when this is above the lowest rating in it and at least one capacitor has no resistor across it. The ratings come from the parts snapshot, the `Voltage` field or the value; a string without any is not judged.

The value of the resistors is not checked: compare their current with 50 times the worst-case leakage in the capacitor's datasheet.

**Fix.** Balancing resistors across each part, an active balancer, or parts rated for the full voltage.

**References.** Keys of the [PAS page](../pas/index.md) reference list: EAT-SC.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-31` reports on it.

### `rate-31_series_capacitors`

<div class="berc-sheet" markdown>
![The test schematic rate-31_series_capacitors](../../assets/schematics/rate-31_series_capacitors.svg#only-light){ width="1302" }
![The test schematic rate-31_series_capacitors](../../assets/schematics/rate-31_series_capacitors-dark.svg#only-dark){ width="1302" }
</div>

```text
  warning    RATE-31 #nza   C1 and C2 are in series across 5 V (+5V to GND) without balancing resistors: their leakage decides how they share it, and C1, rated 2.7 V, can see more than its rating
                            part C1, part C2
                            related: net +5V, net /MID_1, net GND
                            +5V voltage = 5 V (derived voltage from the net name)
                            GND voltage = 0 V (derived a ground is 0 V)
                            C1 Voltage = 2.7 V (sch rate-31_series_capacitors.kicad_sch)
                            fix: a resistor across each capacitor that draws at least 50 times its leakage, an active balancer, or one capacitor rated for the whole voltage
                            input in1:1eaa4d2505c41f31
  warning    RATE-31 #fnw   C5, C6 and C7 are in series across 7.5 V (+7V5 to GND) without a balancing resistor across C7: their leakage decides how they share it, and C5, rated 2.7 V, can see more than its rating
                            part C5, part C6, part C7
                            related: net +7V5, net /MID_3, net /MID_4, net GND, part R3, part R4
                            +7V5 voltage = 7.5 V (derived voltage from the net name)
                            GND voltage = 0 V (derived a ground is 0 V)
                            C5 Voltage = 2.7 V (sch rate-31_series_capacitors.kicad_sch)
                            fix: a resistor across each capacitor that draws at least 50 times its leakage, an active balancer, or one capacitor rated for the whole voltage
                            input in1:4b0cc2ea7dce33d1
```

<!-- berc:generated-end -->

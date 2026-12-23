# `RATE-13` Diode current or reverse voltage

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, CFG-2, CFG-5 |

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The rails at a diode's cathode and anode, the current that the project file states for a net in series with the diode, and the diode's reverse voltage and forward current ratings from the part database.

**What it catches.** A diode whose average forward current exceeds its rating, or whose reverse voltage in the circuit is above (or close to) its maximum repetitive reverse voltage: a 20 V Schottky on a 24 V rail, a 200 mA diode in a 1 A path.

**Why it matters.** Schottky diodes in particular have low reverse ratings and a leakage current that rises steeply with temperature; near the rating they leak, heat, leak more and fail short. Overloaded in the forward direction, small diodes overheat. Reverse-polarity and OR-ing diodes carry the whole board's current, so a small-signal part chosen "because it was in the library" is overloaded at once.

**Example.** A BAT54 (Schottky, 30 V VRRM, 200 mA) used as an OR-ing diode between USB and a battery pack on a board drawing 500 mA: more than twice its rated current. The same diode on a 24 V rail has only 25 % reverse margin, before transients.

**How to check.** Two limits are compared. The reverse voltage is the highest voltage at the cathode against an anode at 0 V, or at its own voltage if that is negative. It comes from the rail behind the cathode, from the input of the buck converter whose switching node the cathode is on, or from the other supplies that diodes join there. A diode in series with a power input also has to hold the input's voltage when the input is connected the wrong way round. This voltage times `derating.diode_vr` (1.25 unless the project file sets it) must not exceed the rating.

The forward current is the `current` of a net in the project file. The check uses it only if all of that current goes through the diode: the net at the anode feeds nothing else, or every way into the net at the cathode is a diode from a supply of its own. A resistor beside the diode may take up to `side_current` (10 %) of it. That share and the factor 1.25 are chosen values.

The check says nothing about LEDs, zeners and TVS diodes, a diode without ratings in the part database, or a voltage that is not known. It does not add ringing or the voltage of a transformer winding.

**Fix.** A diode rated for the current and with margin on reverse voltage (Schottkys at 1.5-2× the rail), or an ideal-diode controller with a FET for higher currents.

**References.** Diodes Inc., BAT54 datasheet DS11005 (VRRM 30 V, IO 200 mA) ([diodes.com](https://www.diodes.com/assets/Datasheets/ds11005.pdf)); SLVA477 §4 (rectifier diode current rating in a buck converter).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RATE-13"]`, or for one run with `--set RATE-13.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RATE-13.side_current` | 0.1 | the most a resistor beside the diode may take of a net's current, as a fraction, for the diode to count as carrying all of it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-13` reports on it.

### `rate-13_diode_ratings`

<div class="berc-sheet" markdown>
![The test schematic rate-13_diode_ratings](../../assets/schematics/rate-13_diode_ratings.svg#only-light){ width="2657" }
![The test schematic rate-13_diode_ratings](../../assets/schematics/rate-13_diode_ratings-dark.svg#only-dark){ width="2657" }
</div>

```text
  warning    RATE-13 #mbj   D1 (RB751S40T1G) blocks 28 V from +28V: its reverse voltage rating of 30 V is below 1.25 times that
                            net +28V, part D1
                            +28V voltage = 28 V (derived voltage from the net name)
                            reverse voltage rating = 30 V (RB751S40T1D maximum ratings p. 1, VR; the peak rating VRM is 40 V) (partdb builtin:onsemi/rb751s40t1.toml RB751S40T1G)
                            derating.diode_vr = 1.25 (derived default derating.diode_vr)
                            fix: a diode with a higher reverse voltage rating
                            input in1:7fab523bc6e79dae
  warning    RATE-13 #jv7   D3 (RB751S40T1G) blocks 36 V when +36V_IN is connected the wrong way round, above its reverse voltage rating of 30 V
                            net +36V_IN, part D3
                            +36V_IN voltage = 36 V (derived voltage from the net name)
                            reverse voltage rating = 30 V (RB751S40T1D maximum ratings p. 1, VR; the peak rating VRM is 40 V) (partdb builtin:onsemi/rb751s40t1.toml RB751S40T1G)
                            derating.diode_vr = 1.25 (derived default derating.diode_vr)
                            fix: a diode with a higher reverse voltage rating
                            input in1:0d036b6f9d452522
  warning    RATE-13 #bs7   D9 (RB751S40T1G) carries the whole 400 mA of +5V_AUX, above its forward current rating of 30 mA
                            net +5V_AUX, part D9
                            +5V_AUX current = 400 mA (project rate-13_diode_ratings.berc.toml nets."+5V_AUX".current)
                            forward current rating = 30 mA (RB751S40T1D maximum ratings p. 1, DC) (partdb builtin:onsemi/rb751s40t1.toml RB751S40T1G)
                            fix: a diode rated for the current, or an ideal-diode controller with a MOSFET
                            input in1:e0feed4e2f8b39fa
  warning    RATE-13 #mdk   D5 (RB751S40T1G) carries the whole 500 mA of +VSYS, above its forward current rating of 30 mA
                            net +VSYS, part D5
                            +VSYS current = 500 mA (project rate-13_diode_ratings.berc.toml nets."+VSYS".current)
                            forward current rating = 30 mA (RB751S40T1D maximum ratings p. 1, DC) (partdb builtin:onsemi/rb751s40t1.toml RB751S40T1G)
                            fix: a diode rated for the current, or an ideal-diode controller with a MOSFET
                            input in1:8afe95bb0dea21e8
  warning    RATE-13 #4zp   D6 (RB751S40T1G) carries the whole 500 mA of +VSYS, above its forward current rating of 30 mA
                            net +VSYS, part D6
                            +VSYS current = 500 mA (project rate-13_diode_ratings.berc.toml nets."+VSYS".current)
                            forward current rating = 30 mA (RB751S40T1D maximum ratings p. 1, DC) (partdb builtin:onsemi/rb751s40t1.toml RB751S40T1G)
                            fix: a diode rated for the current, or an ideal-diode controller with a MOSFET
                            input in1:2ea1f20375c8282f
```

<!-- berc:generated-end -->

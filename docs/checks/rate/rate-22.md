# `RATE-22` Zener power at the maximum current its series resistor allows

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, CFG-2, CFG-5 |

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** A zener's voltage and power rating from the part database, the resistors in series with it, and the highest voltage of the rails behind them.

**What it catches.** A zener diode used as a clamp or a shunt regulator whose dissipation, at the highest input voltage and with the series resistor as the only limit, exceeds its power rating.

**Why it matters.** A zener clamp is sized for the normal signal and forgotten for the fault: when the input goes to the maximum the connector can see, the zener carries (Vmax − Vz) / R and dissipates Vz times that. Small zeners (SOD-323, SOD-523) are rated 200-300 mW; beyond that they fail, often short, which pulls the protected line to ground for good.

**Example.** An IO line goes through 255 Ω to a 5.6 V zener at the MCU side, with a 12 V TVS at the connector. If the line is held at 12 V, the zener carries (12 − 5.6) / 255 ≈ 25 mA and dissipates about 0.14 W, continuously: within a typical 200 mW SOD-323 zener's rating at room temperature but with little margin when the board is warm, and several lines faulted at once put their heat into one corner of the board.

**How to check.** The zener takes the current that the resistors let through at the highest voltage of the rail, with no load beside it: (Vmax − Vz) / R. A second resistor to ground is counted as a divider, and a transistor in the path is taken as switched on. Of the zener voltages that the tolerance allows, the one with the highest power counts. The power must not exceed the rating.

For a clamp on an input, the schematic does not show the highest voltage that the other side can apply. State it as the `voltage` of the connector's net in the project file, and the check uses it. The check says nothing about a zener without a voltage and a power rating in the part database, about two zeners in series, or behind a net of unknown voltage. The rating is the one at 25 °C, so a hot board needs more margin.

**Fix.** A larger series resistor, a zener in a bigger package, or a clamp to a rail through a Schottky where the rail can absorb the current.

**References.** Wikipedia, Zener diode ([en.wikipedia.org/wiki/Zener_diode](https://en.wikipedia.org/wiki/Zener_diode)); AoE3 chapter 9.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-22` reports on it.

### `rate-22_zener_power`

<div class="berc-sheet" markdown>
![The test schematic rate-22_zener_power](../../assets/schematics/rate-22_zener_power.svg#only-light){ width="2641" }
![The test schematic rate-22_zener_power](../../assets/schematics/rate-22_zener_power-dark.svg#only-dark){ width="2641" }
</div>

```text
  warning    RATE-22 #2md   D1 (MM5Z5V1T1G) takes about 186 mA from +24V through R1 and dissipates 1 W, above its power rating of 500 mW
                            part D1
                            related: net +24V, part R1
                            +24V voltage = 24 V (derived voltage from the net name)
                            zener voltage = 5.4 V (MM5Z2V4T1D electrical characteristics p. 3) (partdb builtin:onsemi/mm5z.toml MM5ZxxxT1G)
                            power rating = 500 mW (MM5Z2V4T1D maximum ratings p. 1, at 25 °C with a 1 cm² pad) (partdb builtin:onsemi/mm5z.toml MM5ZxxxT1G)
                            fix: a larger series resistor, or a zener in a package with a higher power rating
                            input in1:5bbea94fdbc176eb
  warning    RATE-22 #42r   D4 (MM5Z12VT1G) takes about 54.5 mA from +24V through R6 and dissipates 640 mW, above its power rating of 500 mW
                            part D4
                            related: net +24V, part R6
                            +24V voltage = 24 V (derived voltage from the net name)
                            zener voltage = 11.7 V (MM5Z2V4T1D electrical characteristics p. 3) (partdb builtin:onsemi/mm5z.toml MM5ZxxxT1G)
                            power rating = 500 mW (MM5Z2V4T1D maximum ratings p. 1, at 25 °C with a 1 cm² pad) (partdb builtin:onsemi/mm5z.toml MM5ZxxxT1G)
                            fix: a larger series resistor, or a zener in a package with a higher power rating
                            input in1:f786e59d71c7f9f4
```

<!-- berc:generated-end -->

# `RATE-22` Zener power at the maximum current its series resistor allows

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, CFG-2, CFG-5 |

<!-- berc:facts-end -->

**Looks at.** The zener's voltage and power rating, the series resistor, the highest voltage at its input.

**What it catches.** A zener diode used as a clamp or a shunt regulator whose dissipation, at the highest input voltage and with the series resistor as the only limit, exceeds its power rating.

**Why it matters.** A zener clamp is sized for the normal signal and forgotten for the fault: when the input goes to the maximum the connector can see, the zener carries (Vmax − Vz) / R and dissipates Vz times that. Small zeners (SOD-323, SOD-523) are rated 200-300 mW; beyond that they fail, often short, which pulls the protected line to ground for good.

**Example.** An IO line goes through 255 Ω to a 5.6 V zener at the MCU side, with a 12 V TVS at the connector. If the line is held at 12 V, the zener carries (12 − 5.6) / 255 ≈ 25 mA and dissipates about 0.14 W, continuously: within a typical 200 mW SOD-323 zener's rating at room temperature but with little margin when the board is warm, and several lines faulted at once put their heat into one corner of the board.

**How to check.** For each zener with a series resistor, take the highest voltage the input side can see (the TVS clamp, the connector's rated maximum, the supply in the same cable) and compute the current and power; compare with the zener's rating from the part data, derated for temperature.

**Fix.** A larger series resistor, a zener in a bigger package, or a clamp to a rail through a Schottky where the rail can absorb the current.

**References.** Wikipedia, Zener diode ([en.wikipedia.org/wiki/Zener_diode](https://en.wikipedia.org/wiki/Zener_diode)); AoE3 chapter 9.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

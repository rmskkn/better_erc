# GND checks

The `GND` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **MT-031** · Analog Devices, *Grounding Data Converters and Solving the Mystery of "AGND" and "DGND"*, tutorial MT-031 (Rev. A, October 2008): ground planes, star ground, separating analog and digital ground planes, AGND and DGND pins (fetched through a headless browser, analog.com refuses plain clients). [analog.com MT-031.pdf](https://www.analog.com/media/en/training-seminars/tutorials/MT-031.pdf)
- **SLYT499 / SLYT512** · S. Pithadia, S. More, TI, *Grounding in mixed-signal systems demystified*, Part 1 and Part 2, Analog Applications Journal (1Q and 2Q 2013): split vs partitioned planes, signals crossing a split. [ti.com/lit/an/slyt499](https://www.ti.com/lit/an/slyt499/slyt499.pdf), [ti.com/lit/an/slyt512](https://www.ti.com/lit/an/slyt512/slyt512.pdf)
- **SLLA284** · TI, *Digital Isolator Design Guide*, SLLA284G (July 2022, revised September 2023); §4.3 creepage distance, §4.5 reference planes. [ti.com/lit/an/slla284a](https://www.ti.com/lit/an/slla284a/slla284a.pdf)
- **SLLA353** · TI, *Isolation Glossary*, SLLA353A (October 2014, revised September 2017): VIOWM, VIORM, VIOTM, VISO, VIOSM, CIO, creepage, CTI. [ti.com/lit/an/slla353](https://www.ti.com/lit/an/slla353/slla353.pdf)
- **SLLA368** · TI, *Low-Emission Designs With ISOW7841 Integrated Signal and Power Isolator*, SLLA368C (May 2017, revised February 2019); §4 interlayer side 1-to-side 2 capacitor, §5 direct and capacitive connection to protection earth. [ti.com/lit/an/slla368](https://www.ti.com/lit/an/slla368/slla368.pdf)
- **Wikipedia** · [Galvanic isolation](https://en.wikipedia.org/wiki/Galvanic_isolation), [Ground loop (electricity)](https://en.wikipedia.org/wiki/Ground_loop_%28electricity%29), [Chassis ground](https://en.wikipedia.org/wiki/Chassis_ground).
- **Ott** · H. W. Ott, *Electromagnetic Compatibility Engineering* (Wiley, 2009), chapter 3 (grounding), chapter 17 (mixed-signal PCB layout).
- **IEC 60384-14** · *Fixed capacitors for use in electronic equipment, Part 14: Sectional specification: Fixed capacitors for electromagnetic interference suppression and connection to the supply mains* (X and Y classes); by title, not fetched.

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`GND-1` Split grounds without an isolated circuit, except the local ground of a single regulator: warn, point to books and pages](gnd-1.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`GND-2` Suggest a Y cap between isolated grounds](gnd-2.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`GND-3` Analog and digital grounds joined at more than one point, or not joined at all, except the local ground of a single regulator](gnd-3.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`GND-4` Net crossing an isolation barrier: a label or power symbol of one side used on the other (`GND` on the isolated side)](gnd-4.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`GND-5` Non-isolated part or structure spanning the barrier: a pull-up, capacitor, resistor or protection diode between the two sides, a debug header ground, a shield or a mounting hole bonded on both](gnd-5.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`GND-6` Isolation rating of the isolators, transformers and Y capacitors vs the voltage the barrier must hold](gnd-6.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`GND-7` Connector shield or case bond not straight on the ground the enclosure asks for (`grounds.enclosure`), or a floating chassis net ≈ USB-4](gnd-7.md) | warning | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->

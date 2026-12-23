# RATE checks

The `RATE` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **AVX derating** · T. Zedníček, J. Gill (KYOCERA AVX), *Voltage Derating Rules for Solid Tantalum and Niobium Capacitors*, technical paper (hosted on ethertronics.com, an AVX site). [ethertronics.com/.../voltaged.pdf](https://ethertronics.com/docs/techinfo/Tantalum-NiobiumCapacitors/voltaged.pdf)
- **SLVA477** · TI, *Basic Calculation of a Buck Converter's Power Stage*, Rev. C. [ti.com/lit/an/slva477](https://www.ti.com/lit/an/slva477/slva477.pdf)
- **SLVA118** · TI, *Linear Regulator Design Guide for LDOs* (Digital Designer's Guide to Linear Voltage Regulators and Thermal Management), Rev. A (2008). [ti.com/lit/an/slva118](https://www.ti.com/lit/an/slva118/slva118.pdf)
- **SPRA953** · TI, *Semiconductor and IC Package Thermal Metrics*, Rev. D (2024). [ti.com/lit/an/spra953](https://www.ti.com/lit/an/spra953/spra953.pdf)
- **TLV702** · TI, *TLV702 300-mA, Low-IQ, Low-Dropout Regulator*, datasheet SLVSAG6D. [ti.com/lit/ds/symlink/tlv702](https://www.ti.com/lit/ds/symlink/tlv702.pdf)
- **Wikipedia, Ceramic capacitor** · class 2 temperature codes (X7R, X5R, Y5V) and "Voltage dependence of capacitance". [en.wikipedia.org/wiki/Ceramic_capacitor](https://en.wikipedia.org/wiki/Ceramic_capacitor)
- **Wikipedia, Derating** · a short overview. [en.wikipedia.org/wiki/Derating](https://en.wikipedia.org/wiki/Derating)
- **AoE3** · Horowitz & Hill, *The Art of Electronics*, 3rd ed. (Cambridge, 2015), chapter 9 (voltage regulation and power conversion).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`RATE-1` Capacitor voltage rating margins](rate-1.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-2` Resistor power rating](rate-2.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-3` Shunt power ratings](rate-3.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-4` MOSFET Vds rating](rate-4.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-5` MOSFET power dissipation estimate](rate-5.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-6` LDO current rating, when power draw is known](rate-6.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-7` LED brightness estimate: warn if too bright](rate-7.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-8` Temperature ranges that make no sense, e.g. X7R caps but 85 °C ICs](rate-8.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-9` Resistor voltage rating (high voltage dividers, a single 0402 across 100 V)](rate-9.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-10` LED current above its maximum forward current ≈ RATE-7](rate-10.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-11` Supply pin voltage outside the part's operating range or above its absolute maximum (a 3.3 V rail into a 1.8 V-only part)](rate-11.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RATE-12` Regulator input above its maximum Vin (24 V into a 6 V LDO)](rate-12.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RATE-13` Diode forward current or reverse voltage vs the circuit (a 20 V Schottky on a 24 V rail, a 200 mA diode in a 1 A path)](rate-13.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-14` TVS clamping voltage above the absolute maximum of the pin it protects ≈ PIN-9](rate-14.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-15` Inductor saturation current below the peak current of its converter (Iout plus half the ripple)](rate-15.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RATE-16` Ceramic capacitor DC-bias derating ignored: effective capacitance at the working voltage below what the circuit needs](rate-16.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-17` Electrolytic or tantalum without voltage derating (50 % for tantalum), or tantalum on a low-impedance rail without surge limiting](rate-17.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-18` Relay, solenoid or motor current above its driver's rating (BJT Ic, driver IC, GPIO)](rate-18.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-19` Parts on a PD-capable VBUS rated below 22 V: the port can negotiate 20 V](rate-19.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-20` Bus termination resistors not rated for a bus fault (RS-485 or CAN shorted to the supply)](rate-20.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-21` Linear regulator dissipation (Vin − Vout) × Iout vs its package (a SOT-23 at 200 °C/W does not do 0.3 W) ≈ RATE-6](rate-21.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-22` Zener power at the maximum current its series resistor allows](rate-22.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-23` Optocoupler LED current vs its CTR at the load: not enough drive, or over its maximum](rate-23.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-24` LED reverse voltage exceeded (LEDs across AC or a reversed supply)](rate-24.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-25` Capacitor ripple current rating (at the frequency and temperature) below the RMS current it carries: converter input and output, PFC bulk, snubber](rate-25.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-26` Electrolytic (wet, polymer, hybrid) lifetime at the board's ambient plus ripple self-heating below the product's life](rate-26.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-27` Resistor pulse energy above its pulse rating (pre-charge, inrush limiter, capacitor discharge, gate, snubber, surge) ≈ PAS-19](rate-27.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-28` Inductor RMS current above its thermal (Irms) rating, or ambient plus temperature rise above its maximum part temperature ≈ RATE-15](rate-28.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-29` Zero-ohm jumper or bridge carrying more than its current rating (0402: 1 A)](rate-29.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-30` Film capacitor dV/dt rating below the circuit's slew (snubber, resonant, pulse discharge) ≈ PAS-12](rate-30.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-31` Capacitors in series (supercapacitors, electrolytics) without voltage balancing: leakage mismatch puts most of the voltage on one](rate-31.md) | warning | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->

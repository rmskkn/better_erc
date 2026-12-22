# RAIL checks

The `RAIL` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **SLVA477** · TI, *Basic Calculation of a Buck Converter's Power Stage*, SLVA477C. Duty cycle (§2), inductor (§3), rectifier diode (§4), feedback divider (§5), capacitors (§6, §7). [ti.com/lit/an/slva477](https://www.ti.com/lit/an/slva477/slva477.pdf)
- **SLVA372** · TI, *Basic Calculation of a Boost Converter's Power Stage*, SLVA372D (2022). The same for boost. [ti.com/lit/an/slva372](https://www.ti.com/lit/an/slva372/slva372.pdf)
- **SLVA079** · TI, *Understanding the Terms and Definitions of LDO Voltage Regulators* (1999). Dropout (§1), instability (§10). [ti.com/lit/an/slva079](https://www.ti.com/lit/an/slva079/slva079.pdf)
- **SLVA115** · TI, *ESR, Stability, and the LDO Regulator*, SLVA115A (2020). [ti.com/lit/an/slva115](https://www.ti.com/lit/an/slva115/slva115.pdf)
- **TLV702** · TI, *TLV702 300-mA, Low-IQ, Low-Dropout Regulator*, SLVSAG6D (2019): the LDO family of our TLV70233 / TLV70218. [ti.com/lit/ds/symlink/tlv702.pdf](https://www.ti.com/lit/ds/symlink/tlv702.pdf)
- **TLV743P** · TI, *TLV743P* datasheet, SBVS310C (2019): the family of B200A's 1.1 V core LDO TLV74311. [ti.com/lit/ds/symlink/tlv743p.pdf](https://www.ti.com/lit/ds/symlink/tlv743p.pdf)
- **AP64060** · Diodes, *AP64060/AP64062 4.5V to 40V Input, 600mA Synchronous Buck*, DS44123 Rev. 4-2 (May 2025): B153A's buck. [diodes.com/datasheet/download/AP64060_AP64062.pdf](https://www.diodes.com/datasheet/download/AP64060_AP64062.pdf)
- **RT5760** · Richtek, *RT5760A/B/C/D 6V 1A ACOT Buck Converter*, DS5760A/B/C/D-04 (November 2020): B200A's buck. [richtek.com](https://www.richtek.com/SaveDownload.aspx?specid=RT5760A/RT5760B/RT5760C/RT5760D)
- **AOZ1375DI** · Alpha & Omega, *AOZ1375DI 23 V 18 mΩ Bidirectional Load Switch*, Rev. 2.1 (February 2025): B153A's VBUS switch. [aosmd.com/res/datasheets/AOZ1375DI-02.pdf](https://www.aosmd.com/res/datasheets/AOZ1375DI-02.pdf)
- **TPS61099** · TI, *TPS61099x Synchronous Boost Converter With Ultra-Low Quiescent Current*, SLVSD88M: a boost with true load disconnect. [ti.com/lit/ds/symlink/tps61099.pdf](https://www.ti.com/lit/ds/symlink/tps61099.pdf)
- **LT3080** · Analog Devices (Linear), *LT3080 Adjustable 1.1A Single Resistor Low Dropout Regulator*, rev. C: output capacitance and DC bias (Figure 2), paralleling devices (Figure 4; fetched 21 Oct 2026 through a headless browser, analog.com refuses plain HTTP clients). [analog.com/…/3080fc.pdf](https://www.analog.com/media/en/technical-documentation/data-sheets/3080fc.pdf)
- **AN2834** · ST, *How to optimize the ADC accuracy in the STM32 MCUs*, Rev 10 (October 2024; fetched through a headless browser). Reference noise and decoupling (§3.2.1-§3.2.3, §4.2.1). [st.com/…/an2834](https://www.st.com/resource/en/application_note/an2834-how-to-get-the-best-adc-accuracy-in-stm32-microcontrollers-stmicroelectronics.pdf)
- **RP2350** · Raspberry Pi, *RP2350 Datasheet* (build 1 Oct 2026), §6.1.5 ADC supply, §12.4.3.7 Supply; and *Hardware design with RP2350* (build 20 Aug 2026), §2.1. B200A's MCU. [datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf](https://datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf), [hardware-design-with-rp2350.pdf](https://datasheets.raspberrypi.com/rp2350/hardware-design-with-rp2350.pdf)
- **KiCad ERC** · KiCad 9 Schematic Editor manual, "Power pins and power flags". [docs.kicad.org/9.0/en/eeschema](https://docs.kicad.org/9.0/en/eeschema/eeschema.html#power-pins-and-power-flags)
- **Wikipedia** · [Low-dropout regulator](https://en.wikipedia.org/wiki/Low-dropout_regulator), [Buck converter](https://en.wikipedia.org/wiki/Buck_converter), [Boost converter](https://en.wikipedia.org/wiki/Boost_converter): readable overviews.
- **AoE3** · Horowitz & Hill, *The Art of Electronics*, 3rd ed. (Cambridge, 2015), chapter 9 (voltage regulation and power conversion).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`RAIL-1` Power input pins of parts not powered](rail-1.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-2` DC-DC or LDO ref voltage known: find the divider, calculate output, compare with net name or specified voltage ≈ RAIL-3](rail-2.md) | error | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-3` Net name carries a voltage (e.g. `_3V3`) that is wrong](rail-3.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RAIL-4` Fixed-output regulator whose MPN voltage differs from the net it feeds (a 3.3 V TLV70233 on `+1V8_LDO`) ≈ RAIL-2](rail-4.md) | error | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-5` Power net with loads but no source: no regulator output, connector, switch, ferrite or 0R from a sourced net (`+5V0_FLT` with nothing feeding it) ≈ RAIL-1](rail-5.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-6` Current-limit resistor (ILIM, ISET, RLIM) vs the limit the design states: recompute from the datasheet formula](rail-6.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-7` Feedback divider impedance outside the datasheet range: too high for the FB bias current and noise, too low for the quiescent budget](rail-7.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-8` LDO output capacitor not what the part needs for stability: value below the minimum, ceramic on a part that needs ESR, or the other way round](rail-8.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-9` LDO headroom below its dropout at load (3.3 V from a 3.6 V battery through a 0.5 V dropout part)](rail-9.md) | error | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-10` Switching regulator bootstrap (BST, BOOT) capacitor missing or far from the datasheet value](rail-10.md) | error | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-11` Feedback divider sensing the wrong node: before a ferrite, filter or switch, so the regulated voltage is not the one the load sees](rail-11.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-12` Conversion ratio vs switching frequency: minimum on-time or maximum duty cycle violated (24 V to 1 V at 2 MHz, 3.3 V from 3.6 V on a buck without 100 % mode)](rail-12.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-13` Boost converter output not isolated when disabled: the input reaches the output through the inductor and diode, so "off" is Vin](rail-13.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-14` PGOOD / PG open-drain output without a pull-up, or pulled to a rail that is not up when it is read](rail-14.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-15` Enable pin tied or driven above its maximum (EN rated 6 V tied to a 12 V Vin), or driven from a rail below its high threshold](rail-15.md) | error | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-16` Soft-start, compensation or timing pins (SS, COMP, RT, CT) without the parts the datasheet requires](rail-16.md) | error | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-17` Regulator configuration pins (MODE, SYNC, FREQ, FPWM, VSEL) floating where the datasheet says tie them](rail-17.md) | error | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-18` Two regulator outputs tied together without a part that allows it (parallel LDOs fight, one sinks)](rail-18.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-19` Analog supply (VDDA, AVDD, VREF+) fed straight from the digital rail without a filter](rail-19.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-20` Reference input (VREF+, REF, VREFIN) without its own decoupling, or sourced from a noisy rail](rail-20.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-21` Total output capacitance of a regulator outside its stable range after ceramic DC-bias derating (a 10 µF 0603 at 5 V is about 4 µF), or more than its soft-start and current limit can charge](rail-21.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-22` Inductor value outside the datasheet range for the switching frequency and current](rail-22.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-23` Regulator symbol shared by orderable siblings with different VFB or Vout (0.6 / 0.8 V, 1.8 / 3.3 V): the divider or the net was computed for the other sibling, the MPN decides ≈ RAIL-2, RAIL-4](rail-23.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-24` Regulator EN pin floating on a part without an internal pull: never starts, or starts at random](rail-24.md) | error | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-25` Input range below the regulator's minimum Vin or UVLO at the low end (a 4.5 V-minimum buck on a 3-cell battery) ≈ RATE-12](rail-25.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`RAIL-26` Asynchronous converter rectifying through a slow diode or a MOSFET body diode instead of a Schottky: losses and reverse recovery](rail-26.md) | warning | <span class="berc-dot berc-planned">○</span> planned |

<!-- berc:checks-end -->

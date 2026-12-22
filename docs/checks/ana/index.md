# ANA checks

The `ANA` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **AN2834** · ST, *How to optimize the ADC accuracy in the STM32 MCUs*, AN2834 Rev 10 (October 2024). Section numbers below refer to it (fetched 22 Oct 2026 through a headless browser, st.com refuses plain HTTP clients). [st.com/resource/en/application_note/an2834](https://www.st.com/resource/en/application_note/an2834-how-to-get-the-best-adc-accuracy-in-stm32-microcontrollers-stmicroelectronics.pdf)
- **DS13560** · ST, *STM32G0B1xB/xC/xE* datasheet, DS13560 Rev 6 (February 2026): the MCU of B153A. [st.com/resource/en/datasheet/stm32g0b1ce.pdf](https://www.st.com/resource/en/datasheet/stm32g0b1ce.pdf)
- **RP2350** · Raspberry Pi, *RP2350 Datasheet*: the MCU of B200A. [datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf](https://datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf)
- **INA181** · TI, *INAx181 Bidirectional, Low- and High-Side Voltage Output, Current-Sense Amplifiers*, SBOS793H (November 2023): the sense amplifier of B153A. [ti.com/lit/ds/symlink/ina181.pdf](https://www.ti.com/lit/ds/symlink/ina181.pdf)
- **TLV9004** · TI, *TLV900x Low-Power, RRIO, 1-MHz Operational Amplifier*, SBOS833R (November 2021): the buffer op-amp of B200A. [ti.com/lit/ds/symlink/tlv9004.pdf](https://www.ti.com/lit/ds/symlink/tlv9004.pdf)
- **LM358** · TI, *LMx58, LM2904x* datasheet, SLOS068AB (October 2024): the classic non-rail-to-rail op-amp. [ti.com/lit/ds/symlink/lm358.pdf](https://www.ti.com/lit/ds/symlink/lm358.pdf)
- **TS3USB221A** · TI, *TS3USB221A ESD Protected, High-Speed USB 2.0 (480Mbps) 1:2 Multiplexer and Demultiplexer Switch*, SCDS277C (October 2024): the USB data switch of B153B, with 5.5 V tolerant I/O. [ti.com/lit/ds/symlink/ts3usb221a.pdf](https://www.ti.com/lit/ds/symlink/ts3usb221a.pdf)
- **Kitchin** · Charles Kitchin (ADI), *Avoid Common Problems When Designing Amplifier Circuits*, Analog Dialogue 41-08 (August 2007). DC return paths, in-amp and op-amp references, dividers, decoupling of bias points. [analog.com/media/en/analog-dialogue/volume-41/number-3](https://www.analog.com/media/en/analog-dialogue/volume-41/number-3/articles/common-problems-when-designing-amplifier-circuits.pdf)
- **MT-xxx** · Walt Kester (ADI) tutorials, Rev. 0 / Rev. A (October 2008): MT-002 *What the Nyquist Criterion Means to Your Sampled Data System Design*, MT-031 *Grounding Data Converters and Solving the Mystery of "AGND" and "DGND"*, MT-035 *Op Amp Inputs, Outputs, Single-Supply, and Rail-to-Rail Issues*, MT-036 *Op Amp Output Phase-Reversal and Input Over-Voltage Protection*, MT-038 *Op Amp Input Bias Current*, MT-068 *Difference and Current Sense Amplifiers*. URLs follow one pattern, [analog.com/media/en/training-seminars/tutorials/MT-035.pdf](https://www.analog.com/media/en/training-seminars/tutorials/MT-035.pdf) (each fetched through a headless browser): [MT-002](https://www.analog.com/media/en/training-seminars/tutorials/MT-002.pdf), [MT-031](https://www.analog.com/media/en/training-seminars/tutorials/MT-031.pdf), [MT-036](https://www.analog.com/media/en/training-seminars/tutorials/MT-036.pdf), [MT-038](https://www.analog.com/media/en/training-seminars/tutorials/MT-038.pdf), [MT-068](https://www.analog.com/media/en/training-seminars/tutorials/MT-068.pdf).
- **SBOA204** · TI, *How to Properly Configure Unused Operational Amplifiers*, SBOA204A (2018). [ti.com/lit/an/sboa204](https://www.ti.com/lit/an/sboa204/sboa204.pdf)
- **SBOA313** · TI, *Non-Inverting Comparator with Hysteresis Circuit*, SBOA313A (2019). [ti.com/lit/an/sboa313](https://www.ti.com/lit/an/sboa313/sboa313.pdf)
- **SBOA418** · TI, *Determine Optimal Isolation Resistance for Driving Capacitive Load*, SBOA418 (July 2023). [ti.com/lit/an/sboa418](https://www.ti.com/lit/an/sboa418/sboa418.pdf)
- **SLOA020** · TI, *Stability Analysis of Voltage-Feedback Op Amps Including Compensation Techniques*, SLOA020A (March 2001). [ti.com/lit/an/sloa020a](https://www.ti.com/lit/an/sloa020a/sloa020a.pdf)
- **SBAA275** · TI, *A Basic Guide to RTD Measurements*, SBAA275A (2023). [ti.com/lit/an/sbaa275](https://www.ti.com/lit/an/sbaa275/sbaa275.pdf)
- **Wikipedia** · readable overviews: [Operational amplifier](https://en.wikipedia.org/wiki/Operational_amplifier), [Schmitt trigger](https://en.wikipedia.org/wiki/Schmitt_trigger), [Anti-aliasing filter](https://en.wikipedia.org/wiki/Anti-aliasing_filter), [Four-terminal sensing](https://en.wikipedia.org/wiki/Four-terminal_sensing), [Electrical resistivity and conductivity](https://en.wikipedia.org/wiki/Electrical_resistivity_and_conductivity).
- **AoE3** · Horowitz & Hill, *The Art of Electronics*, 3rd ed. (Cambridge, 2015), chapter 4 (operational amplifiers), chapter 5 (precision circuits), chapter 13 (digital meets analog: ADCs and DACs).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`ANA-1` ADC input from a high impedance source without buffer](ana-1.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`ANA-2` Sensitive signals (ADC, high impedance) next to high speed ones on a part (by pin or ball number)](ana-2.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`ANA-3` Shunt lines to the amplifier without a filter](ana-3.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`ANA-4` Current sense resistor straight to ground or power: suggest net ties](ana-4.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`ANA-5` Reference or bias input (REF, VBIAS) fed from a divider: divider impedance vs the pin's input current shifts the reference](ana-5.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`ANA-6` Op-amp input common-mode range vs the signal: a signal at a rail on a non-rail-to-rail input](ana-6.md) | error | <span class="berc-dot berc-planned">○</span> planned |
| [`ANA-7` Op-amp output swing vs what the next stage needs: an output expected at 0 V on a single-supply part that stops 50 mV short](ana-7.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`ANA-8` Op-amp input driven beyond its supply with no series resistance: phase reversal on older parts, damage on all](ana-8.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ANA-9` Op-amp driving a capacitive load (an ADC input, a long line) without an isolation resistor](ana-9.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`ANA-10` Op-amp with no feedback path, or feedback into the non-inverting input (a comparator by accident)](ana-10.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`ANA-11` Unused op-amp channel left floating: wire it as a buffer to mid-rail or ground](ana-11.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`ANA-12` Comparator on a slow or noisy signal without hysteresis](ana-12.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`ANA-13` ADC input range exceeded without scaling (a 5 V signal into a 3.3 V ADC) ≈ LVL-10](ana-13.md) | error | <span class="berc-dot berc-planned">○</span> planned |
| [`ANA-14` Current sense amplifier common-mode rating below the bus it sits on (a 26 V part on 48 V)](ana-14.md) | error | <span class="berc-dot berc-planned">○</span> planned |
| [`ANA-15` Sense gain times shunt drop saturates below the current that must be measured, or wastes most of the ADC range](ana-15.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`ANA-16` Gain or filter resistors far outside the sane range for the op-amp (10 Ω loading the output, 10 MΩ against bias current)](ana-16.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`ANA-17` Thermistor or sensor divider referenced to VDD while the ADC uses a separate reference (or the reverse): the ratio drifts with the rail](ana-17.md) | suggestion | <span class="berc-dot berc-planned">○</span> planned |
| [`ANA-18` No anti-aliasing filter before an ADC on a noisy or fast source](ana-18.md) | suggestion | <span class="berc-dot berc-planned">○</span> planned |
| [`ANA-19` DAC output into a load it cannot drive (low impedance, capacitance) without a buffer](ana-19.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`ANA-20` Analog input (ADC, comparator, op-amp) above VDDA + 0.3 V, also on a 5 V-tolerant pin: tolerance is for the digital input, the analog path has its own diodes ≈ LVL-10, ANA-13](ana-20.md) | error | <span class="berc-dot berc-planned">○</span> planned |
| [`ANA-21` AC-coupled (or transformer-coupled) amplifier input with no DC return path for the bias current: the coupling capacitor charges until the amplifier saturates, hours later](ana-21.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`ANA-22` Mid-rail bias divider without a capacitor to ground: the supply noise rides on the bias](ana-22.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`ANA-23` Sense path from a shunt through a copper trace or a part with high TCR (copper is 3900 ppm/°C), or sense lines taken from the power pads instead of Kelvin points ≈ ANA-4](ana-23.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`ANA-24` Weakest link along a chain (signal, reference, power or clock path: reference → buffer → ADC, sensor → amp → filter → ADC, LDO → reference → DAC, oscillator → PLL → converter) whose noise, offset, drift, accuracy, bandwidth, jitter, PSRR or leakage swamps what a precise part of the chain delivers; figures from part data, combined by the class figure table, no pair-specific rules ≈ PAS-40, BOM-19](ana-24.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`ANA-25` Over-specified part a chain cannot use: its contribution on every figure it is graded on is negligible against the rest of the chain or below what the sink resolves (lost cost) ≈ PAS-41, BOM-19](ana-25.md) | suggestion | <span class="berc-dot berc-planned">○</span> planned |
| [`ANA-26` Signal on an analog switch or mux pin (COM, NO, NC, S, D, X, Y, Z, D±) beyond the switch's supply: its ESD diodes conduct, back-power the switch and leak into the other channels; tolerant and USB switches below their supply only ≈ ANA-20, BKF-7](ana-26.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |

<!-- berc:checks-end -->

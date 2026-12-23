# LEAK checks

The `LEAK` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

These checks matter most on battery and energy-harvesting boards, where a sleep budget of a few microamps is easily eaten by one resistor. On mains or USB-powered boards most findings are reminders, not faults.

References used throughout:

- **AN4899** · ST, *Guidelines for GPIO hardware settings and low-power consumption on STM32 MCUs*, AN4899 Rev 4 (May 2026; fetched 21 Oct 2026 through a headless browser, st.com refuses plain HTTP clients). [st.com/resource/en/application_note/an4899](https://www.st.com/resource/en/application_note/an4899-stm32-microcontroller-gpio-configuration-for-hardware-settings-and-lowpower-consumption-stmicroelectronics.pdf)
- **Microchip analog TB** · Microchip, *Analog Applications in 8-bit PIC and AVR Microcontrollers* (technical brief, online docs), section 5 "Measure Power Supplies and Batteries". [onlinedocs.microchip.com](https://onlinedocs.microchip.com/oxy/GUID-2B17BE2C-35EB-43A9-ACC2-59322EFEA913-en-US-2/GUID-E57B23FD-FCDD-40C0-8F12-B0F2EB6DBBCA.html)
- **SLAA689** · TI, *ESD Diode Current Specification*, SLAA689B (2015, rev. 2021). [ti.com/lit/pdf/slaa689](https://www.ti.com/lit/pdf/slaa689)
- **RM0008** · ST, *STM32F101xx, STM32F102xx, STM32F103xx, STM32F105xx and STM32F107xx reference manual*, RM0008 Rev 21 (2021; fetched through a headless browser). [st.com/resource/en/reference_manual/rm0008](https://www.st.com/resource/en/reference_manual/rm0008-stm32f101xx-stm32f102xx-stm32f103xx-stm32f105xx-and-stm32f107xx-advanced-armbased-32bit-mcus-stmicroelectronics.pdf)
- **SCBA004** · TI, *Implications of Slow or Floating CMOS Inputs*, SCBA004E (1994, rev. 2021). [ti.com/lit/pdf/scba004](https://www.ti.com/lit/pdf/scba004)
- **Wikipedia** · *Voltage divider*, *LED circuit*: readable overviews. [en.wikipedia.org/wiki/Voltage_divider](https://en.wikipedia.org/wiki/Voltage_divider), [en.wikipedia.org/wiki/LED_circuit](https://en.wikipedia.org/wiki/LED_circuit)

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`LEAK-1` Resistor divider straight on a power rail, draining power all the time](leak-1.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LEAK-2` Pins that can't be high in some power states (go to another domain): list them even if the warning is suppressed ≈ BKF-1, ≈ BKF-2](leak-2.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`LEAK-3` NC pins: suggest setting them to analog or pulling them to cut power draw](leak-3.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LEAK-4` Resistor divider or pull through a normally closed button or switch: current flows in the rest state](leak-4.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LEAK-5` Indicator LED permanently on a battery rail](leak-5.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`LEAK-6` Pull-up on a line that is held low in sleep (or pull-down on one held high): steady current in the low power state](leak-6.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LEAK-7` Battery measurement divider always connected: suggest a switched divider or a high-side switch ≈ LEAK-1](leak-7.md) | suggestion | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->

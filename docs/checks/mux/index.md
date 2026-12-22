# MUX checks

The `MUX` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **stm32-data** · embassy-rs, machine-readable STM32 pin and alternate-function data generated from ST's sources; the catalogue links its AF parser (`stm32-data-gen/src/gpio_af.rs`). [github.com/embassy-rs/stm32-data](https://github.com/embassy-rs/stm32-data)
- **CMSIS-SVD** · Arm, *Open-CMSIS-SVD: System View Description* (register descriptions, no pin mux). [open-cmsis-pack.github.io/svd-spec](https://open-cmsis-pack.github.io/svd-spec/main/index.html)
- **STM32G0B1** · ST datasheet DS13560 Rev 6 (2026): Table 11 (pin structure legend: FT, FT_a, FT_c ...), Table 12 (pin assignment, `PF2-NRST`), Table 21 (input voltage per pin structure). [st.com/stm32g0b1re.pdf](https://www.st.com/resource/en/datasheet/stm32g0b1re.pdf)
- **RM0444** · ST, *STM32G0x1 reference manual*, Rev 6 (2024): `NRST_MODE` and `nBOOT_SEL` in FLASH_OPTR (§3.7.8), PF2-NRST in GPIO mode (§7.3.17). [st.com/rm0444](https://www.st.com/resource/en/reference_manual/rm0444-stm32g0x1-advanced-armbased-32bit-mcus-stmicroelectronics.pdf)
- **AN5096** · ST, *Getting started with STM32G0 MCUs hardware development*, Rev 4 (2025): NRST modes (§1.3.2), SWD pins and their pulls (§4.3.2). [st.com/an5096](https://www.st.com/resource/en/application_note/an5096-getting-started-with-stm32g0-series-hardware-development-stmicroelectronics.pdf)
- **AN4899** · ST, *Guidelines for GPIO hardware settings and low-power consumption on STM32 MCUs*, Rev 4 (2026): five-volt tolerant GPIO (§5.2.2), no tolerance without VDD (§6.3), debug pins (§6.6). [st.com/an4899](https://www.st.com/resource/en/application_note/an4899-stm32-microcontroller-gpio-hardware-settings-and-lowpower-consumption-stmicroelectronics.pdf)
- **RM0008** · ST, *STM32F101xx ... STM32F107xx reference manual*, Rev 21 (2021): USB and CAN share a 512-byte SRAM (§23.2). [st.com/rm0008](https://www.st.com/resource/en/reference_manual/rm0008-stm32f101xx-stm32f102xx-stm32f103xx-stm32f105xx-and-stm32f107xx-advanced-armbased-32bit-mcus-stmicroelectronics.pdf)
- **RP2350** · Raspberry Pi, *RP2350 Datasheet*: ADC inputs only on GPIO26-29 (QFN-60) or GPIO40-47 (QFN-80) (§12.4). [datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf](https://datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf)
- **GreenPAK** · Renesas, *GreenPAK: Programmable Mixed-Signal Products*, and the SLG46826 product page. [renesas.com GreenPAK](https://www.renesas.com/en/products/programmable-mixed-signal-asic-ip-products/greenpak-programmable-mixed-signal-products), [renesas.com/en/products/slg46826](https://www.renesas.com/en/products/slg46826)

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`MUX-1` SCL goes to a pin named SCL, MISO to MISO etc](mux-1.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`MUX-2` MCUs with SVD/pin data: check the alternate function actually supports the mode used](mux-2.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`MUX-3` SLG* (GreenPAK): suggest using all pins, e.g. to monitor things, connect to ENs, route EN through if inverting or delay is needed](mux-3.md) | suggestion | <span class="berc-dot berc-planned">○</span> planned |
| [`MUX-4` GPIO on a pin that is NRST, BOOT or another reset-time function by default (STM32G0 PF2-NRST, option-byte controlled): the firmware never gets the pin, or a low resets the chip](mux-4.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`MUX-5` Debug pins (SWDIO, SWCLK, JTAG) reused as GPIO: debugging and flashing lost once the firmware runs ≈ DBG-1](mux-5.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`MUX-6` Analog signal (ADC, DAC, comparator) on a pin without that analog function](mux-6.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`MUX-7` One peripheral signal on two pins, or two uses of a shared peripheral (USB and CAN on an STM32F103 share one SRAM block)](mux-7.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`MUX-8` 5 V net on a pin that is not 5 V tolerant where the part has tolerant (FT) pins to choose from ≈ LVL-10](mux-8.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |

<!-- berc:checks-end -->

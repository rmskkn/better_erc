# ERR checks

The `ERR` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **RP2350** · Raspberry Pi, *RP2350 Datasheet* (build 01/10/2026), Appendix D "Errata". [datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf](https://datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf)
- **ES0340** · ST, *STM32F101xC/D/E, STM32F103xC/D/E device errata*, ES0340 Rev 17 (2022); the medium-density parts (STM32F103x8/B) have the same erratum in ES096 Rev 15 §2.8.7 (fetched 21 Oct 2026 through a headless browser). [st.com/resource/en/errata_sheet/es0340](https://www.st.com/resource/en/errata_sheet/es0340-stm32f101xcde-stm32f103xcde-device-errata-stmicroelectronics.pdf), [es096](https://www.st.com/resource/en/errata_sheet/es096-stm32f101x8b-stm32f102x8b-and-stm32f103x8b-mediumdensity-device-limitations-stmicroelectronics.pdf)
- **RM0008** · ST, *STM32F101xx ... STM32F107xx reference manual*, RM0008 Rev 21 (2021; fetched through a headless browser). [st.com/resource/en/reference_manual/rm0008](https://www.st.com/resource/en/reference_manual/rm0008-stm32f101xx-stm32f102xx-stm32f103xx-stm32f105xx-and-stm32f107xx-advanced-armbased-32bit-mcus-stmicroelectronics.pdf)
- **Advamation** · Advamation, *Raspberry Pi I2C clock-stretching bug* (BCM2835). [advamation.com/knowhow/raspberrypi/rpi-i2c-bug.html](https://www.advamation.com/knowhow/raspberrypi/rpi-i2c-bug.html)

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`ERR-1` Part with a known hardware erratum that touches this circuit (by MPN, from a database): RP2350-E9 input pull-down latch needs an external 8.2k, STM32 I2C v1 BUSY flag stuck after a glitch, BCM2835 clock stretching, STM32F103 USB and CAN sharing one SRAM](err-1.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |

<!-- berc:checks-end -->

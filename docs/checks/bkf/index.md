# BKF checks

The `BKF` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

Backfeed is current flowing into a power domain that is meant to be off, through a path that was never drawn as a supply: input clamp diodes, MOSFET body diodes, pull-up resistors, a regulator run backwards. The off domain then sits at some undefined voltage, its parts start half-way and latch up or hold a bus, and the domain that feeds it carries a load it was not designed for. Nearly every check here needs to know which rails can be off while others are on: the power states of `NET-8`.

References used throughout:

- **SZZA036** · TI, *Understanding and Interpreting Standard-Logic Data Sheets*, SZZA036C (2002, rev. 2016). [ti.com/lit/an/szza036c](https://www.ti.com/lit/an/szza036c/szza036c.pdf)
- **SSZTAP0** · TI, *Logic Gates and Switches with Ioff or Powered-off Protection: Empowering You to Power Down*, technical article SSZTAP0 (2016). [ti.com/lit/pdf/ssztap0](https://www.ti.com/lit/pdf/ssztap0)
- **SLAA689** · TI, *ESD Diode Current Specification*, SLAA689B (2015, rev. 2021). [ti.com/lit/pdf/slaa689](https://www.ti.com/lit/pdf/slaa689)
- **AN10441** · NXP, *Level shifting techniques in I²C-bus design*, Rev. 2 (2020). nxp.com no longer serves it at its old address; fetched from Mouser's copy through a headless browser. [mouser.com/pdfDocs/AN10441.pdf](https://www.mouser.com/pdfDocs/AN10441.pdf)
- **TXS0102** · TI, *TXS0102 2-Bit Bidirectional Voltage-Level Translator for Open-Drain and Push-Pull Applications*, SCES640L (2007, rev. 2026). [ti.com/lit/ds/symlink/txs0102.pdf](https://www.ti.com/lit/ds/symlink/txs0102.pdf)
- **SLUA962** · TI, *Methods to Eliminate Damage Caused by Reverse Current in Synchronous Buck Converters*, SLUA962 (2019). [ti.com/lit/pdf/slua962](https://www.ti.com/lit/pdf/slua962)
- **SSZT658** · TI, *LDO Basics: Preventing Reverse Current*, technical article SSZT658 (2018). [ti.com/lit/pdf/sszt658](https://www.ti.com/lit/pdf/sszt658)
- **TPS7A02** · TI, *TPS7A02 datasheet*, SBVS277C (2022). [ti.com/lit/ds/symlink/tps7a02.pdf](https://www.ti.com/lit/ds/symlink/tps7a02.pdf)
- **SLVAE57** · TI, *Basics of Ideal Diodes*, SLVAE57B (2021). [ti.com/lit/an/slvae57](https://www.ti.com/lit/an/slvae57/slvae57.pdf)
- **AN4899** · ST, *Guidelines for GPIO hardware settings and low-power consumption on STM32 MCUs*, AN4899 Rev 4 (2026; fetched through a headless browser). [st.com/resource/en/application_note/an4899](https://www.st.com/resource/en/application_note/an4899-stm32-microcontroller-gpio-configuration-for-hardware-settings-and-lowpower-consumption-stmicroelectronics.pdf)
- **USB 2.0** · USB-IF, *Universal Serial Bus Specification*, Revision 2.0 (`usb_20.pdf` in the specification zip). [usb.org/document-library/usb-20-specification](https://www.usb.org/document-library/usb-20-specification)

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`BKF-1` Power backfeed through IO, suggest Ioff capable buffers](bkf-1.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BKF-2` General case: two power domains, IO across, one domain goes off, IO powers it through protection diodes ≈ BKF-1](bkf-2.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BKF-3` Same through a MOSFET body diode, e.g. in an I2C voltage translator](bkf-3.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BKF-4` Backfeed through MOSFETs, e.g. in DC-DC converters](bkf-4.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BKF-5` Backfeed through LDOs](bkf-5.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BKF-6` Backfeed through internal IC structure where known (beyond IO protection diodes)](bkf-6.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`BKF-7` Power through IO or I2C lines; also spots 1-Wire, can exclude](bkf-7.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BKF-8` I2C device on a rail that can be off (backfeed should catch this)](bkf-8.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BKF-9` Pins on a connector that an external device can drive while this board is unpowered: op-amp and MCU input clamps, pull-up PMOS body diodes and ESD diodes feed the rails. Needs powered-off-safe inputs, large series resistance or back-to-back switches](bkf-9.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BKF-10` Level shifter or buffer whose own pull-ups feed an unpowered target through its outputs](bkf-10.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BKF-11` USB VBUS joined to a system rail without a diode or switch on a board that can also be externally powered or act as host](bkf-11.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BKF-12` Pull-up from a rail that can be off onto a bus that stays on: the bus feeds the off rail through the resistor and drags low ≈ BKF-7](bkf-12.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |

<!-- berc:checks-end -->

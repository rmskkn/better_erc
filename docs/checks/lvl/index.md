# LVL checks

The `LVL` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **SCEA035A** · TI, *Selecting the Right Level-Translation Solution* (2004). Translator families, why a pull-up on a CMOS output is no translator (§3.2), overvoltage-tolerant inputs (§5), TTL-threshold inputs (§6). [ti.com/lit/an/scea035a](https://www.ti.com/lit/an/scea035a/scea035a.pdf)
- **SCEA044** · TI, *A Guide to Voltage Translation With TXS-Type Translators* (2010). Driver requirements (§3), external loads and the one-shot (§4), output enable (§5). [ti.com/lit/an/scea044](https://www.ti.com/lit/an/scea044/scea044.pdf)
- **SCEA043** · TI, *A Guide to Voltage Translation With TXB-Type Translators* (2010), the push-pull sibling: external loads (§3), output enable (§4). [ti.com/lit/an/scea043](https://www.ti.com/lit/an/scea043/scea043.pdf)
- **AN10441** · NXP, *Level shifting techniques in I²C-bus design*, Rev. 2 (2020). The BSS138-pair shifter (§2). [mouser.com/pdfDocs/AN10441.pdf](https://www.mouser.com/pdfDocs/AN10441.pdf) (the nxp.com copy answers 404 today)
- **UM10204** · NXP, *I²C-bus specification and user manual*, Rev. 7.0 (2021). Table 10 (VIL 0.3·VDD, VIH 0.7·VDD, note 1 on legacy fixed levels). [nxp.com/docs/en/user-guide/UM10204.pdf](https://www.nxp.com/docs/en/user-guide/UM10204.pdf)
- **AN4899** · ST, *Guidelines for GPIO hardware settings and low-power consumption on STM32 MCUs*, Rev 4 (2026). Five-volt tolerant pins (§5.2.2), cross-domain leakage (§6.2), no tolerance without VDD (§6.3). [st.com/an4899](https://www.st.com/resource/en/application_note/an4899-stm32-microcontroller-gpio-hardware-settings-and-lowpower-consumption-stmicroelectronics.pdf)
- **TXS0102** · TI datasheet SCES640L (2026): internal 10 kΩ pull-ups (§7.3.5), OE pull-down and power-up (§8.3). [ti.com/lit/ds/symlink/txs0102.pdf](https://www.ti.com/lit/ds/symlink/txs0102.pdf)
- **SN74LVC2T45** · TI datasheet SCES516N (2024): DIR referenced to VCCA, application information (§8.1). [ti.com/lit/ds/symlink/sn74lvc2t45.pdf](https://www.ti.com/lit/ds/symlink/sn74lvc2t45.pdf)
- **ADuM1201** · Analog Devices, *ADuM1200/ADuM1201 Dual-Channel Digital Isolators*, Rev. L (2025): pin function tables 15 and 16 (fixed channel directions). [analog.com/ADuM1200_1201.pdf](https://www.analog.com/media/en/technical-documentation/data-sheets/ADuM1200_1201.pdf)
- **Wikipedia, Logic level** and **Level shifter** · readable overviews. [en.wikipedia.org/wiki/Logic_level](https://en.wikipedia.org/wiki/Logic_level), [en.wikipedia.org/wiki/Level_shifter](https://en.wikipedia.org/wiki/Level_shifter)
- **AoE3** · Horowitz & Hill, *The Art of Electronics*, 3rd ed. (Cambridge, 2015), chapter 12 (logic interfacing).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`LVL-1` Pull-up, divider or other circuitry to a different voltage level (needs IO bank voltage; easy for single supply parts)](lvl-1.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`LVL-2` 1V8 output to 3V3 input and similar: compare thresholds](lvl-2.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`LVL-3` I2C thresholds may allow skipping a translator, e.g. 1V8 into a 3V3 device with Vth 1.4 V](lvl-3.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LVL-4` I2C discrete translator pull-up to the wrong voltage](lvl-4.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`LVL-5` Bidirectional level shifter used for unidirectional signals (e.g. USART + boot mode)](lvl-5.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LVL-6` A better suited bank exists for the net voltage or target bank voltage](lvl-6.md) | suggestion | <span class="berc-dot berc-planned">○</span> planned |
| [`LVL-7` Several power rails on a part and no banks defined: warn](lvl-7.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LVL-8` Signal not referenced to GND, e.g. an inverting buck and its enable signal](lvl-8.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LVL-9` Discrete translator (BSS138 pair) with a gate reference that gives the wrong threshold for one side](lvl-9.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`LVL-10` Higher-voltage output into a lower-voltage input above its absolute maximum (5 V into a 3.3 V pin that is not 5 V tolerant)](lvl-10.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`LVL-11` Edge-accelerated auto-direction shifter (TXS01xx class) driving push-pull signals into a pull-down, a long line or capacitance: the high is held only by its weak pull-up, so SWD, UART and SPI come out slow and low. Use a direction-controlled translator (2T45 class)](lvl-11.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LVL-12` Level shifter direction pin (DIR) floating, or fixed against the signal's direction](lvl-12.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`LVL-13` Level shifter output enable floating, or enabled before both of its rails are up](lvl-13.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LVL-14` Digital isolator or transceiver channel direction against the signal (TX into an input channel)](lvl-14.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`LVL-15` Single-MOSFET open-drain shifter (BSS138 pair) on a fast push-pull line (SPI over a few MHz, WS2812 data): too slow, use a buffer or a direction-controlled translator](lvl-15.md) | warning | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->

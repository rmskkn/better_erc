# RF checks

The `RF` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **ESP32-C3 HDG** · Espressif, *ESP32-C3 Hardware Design Guidelines*, release master (12 Oct 2026). §1.3.5 clock source, §1.3.6 RF, §1.4.4 RF layout. [docs.espressif.com/…/esp32c3](https://docs.espressif.com/projects/esp-hardware-design-guidelines/en/latest/esp32c3/esp-hardware-design-guidelines-en-master-esp32c3.pdf)
- **ESP32-S3-WROOM-1 DS** · Espressif, *ESP32-S3-WROOM-1 / ESP32-S3-WROOM-1U Datasheet*, v1.8. The PCB-antenna and the connector variant of one module. [espressif.com](https://www.espressif.com/sites/default/files/documentation/esp32-s3-wroom-1_wroom-1u_datasheet_en.pdf)
- **NINA-W10 DS** · u-blox, *NINA-W10 series data sheet*, UBX-17065507 R17 (May 2025). [content.u-blox.com](https://content.u-blox.com/sites/default/files/NINA-W10_DataSheet_UBX-17065507.pdf)
- **SX1261/2 DS** · Semtech, *SX1261/2 Datasheet*, Rev 2.2 (December 2024), linked from the product page (fetched 21 Oct 2026 through a headless browser, semtech.com refuses plain HTTP clients). [semtech.com/products/wireless-rf/lora-connect/sx1262](https://www.semtech.com/products/wireless-rf/lora-connect/sx1262)
- **MAX-M10S IM** · u-blox, *MAX-M10S Integration manual*, UBX-20053088 R05 (April 2026). Active antenna supply and supervisor. [content.u-blox.com](https://content.u-blox.com/sites/default/files/MAX-M10S_IntegrationManual_UBX-20053088.pdf)
- **CC2592** · TI, *CC2592 2.4-GHz Range Extender*, SWRS159 (2014). [ti.com/lit/ds/symlink/cc2592](https://www.ti.com/lit/ds/symlink/cc2592.pdf)
- **PE4259** · pSemi, *PE4259 UltraCMOS High-power SPDT RF Switch*, DOC-03694-5.01 (07/2026). [psemi.com](https://www.psemi.com/pdf/datasheets/pe4259ds.pdf)
- **AN058** · TI, *Antenna Selection Guide*, SWRA161B. [ti.com/lit/an/swra161b](https://www.ti.com/lit/an/swra161b/swra161b.pdf)
- **SWRU120D** · TI, *2.4-GHz Inverted F Antenna*, SWRU120D (2019). [ti.com/lit/an/swru120d](https://www.ti.com/lit/an/swru120d/swru120d.pdf)
- **SWRA495L** · TI, *Crystal Oscillator and Crystal Selection for the CC13xx, CC26xx, CC23xx, and CC27xx Family of Wireless MCUs*, SWRA495L (April 2025). [ti.com/lit/an/swra495](https://www.ti.com/lit/an/swra495/swra495.pdf)
- **2450AT18A100** · Johanson Technology, *Mini 2.45 GHz Antenna, AEC-Q200 Qualified, P/N 2450AT18A100E-AEC* (detail specification 12/22/2017). A typical 2.4 GHz chip antenna. [johansontechnology.com](https://www.johansontechnology.com/datasheets/2450AT18A100/2450AT18A100.pdf)
- **Wikipedia** · readable overviews: [Impedance matching](https://en.wikipedia.org/wiki/Impedance_matching), [Bias tee](https://en.wikipedia.org/wiki/Bias_tee), [Inverted-F antenna](https://en.wikipedia.org/wiki/Inverted-F_antenna).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`RF-1` RF port without tuning network](rf-1.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RF-2` RF net to connector without PI network](rf-2.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RF-3` Suggest DC block caps between RF parts](rf-3.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RF-4` Suggest an inline RF test connector](rf-4.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RF-5` RF switch, LNA or PA control pins floating](rf-5.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RF-6` Radio crystal or TCXO tolerance looser than the radio requires (BLE, LoRa, Wi-Fi each have their own) ≈ CLK-19](rf-6.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RF-7` Module ANT pin wired to an external antenna while the module's onboard antenna is selected (or both)](rf-7.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RF-8` DC present on an RF port that cannot take it (bias tee without a block, a biased antenna into a DC-coupled input) ≈ RF-3](rf-8.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RF-9` Radio with nothing on its RF port (no antenna, connector or load): transmitting into an open can damage the PA](rf-9.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |

<!-- berc:checks-end -->

# HS checks

The `HS` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **SLLA414** · TI, *High-Speed Layout Guidelines for Signal Conditioners and USB Hubs*, SLLA414A (January 2026). §2.1-2.4 tabulate per interface whether AC caps are required and whether polarity inversion is allowed. [ti.com/lit/an/slla414](https://www.ti.com/lit/an/slla414/slla414.pdf)
- **SPRAAR7** · TI, *High-Speed Interface Layout Guidelines*, SPRAAR7J (February 2023). [ti.com/lit/an/spraar7](https://www.ti.com/lit/an/spraar7/spraar7.pdf)
- **SPRACP4** · TI, *Jacinto7 AM6x, TDA4x, and DRA8x High-Speed Interface Design Guidelines*, SPRACP4A (June 2024). USB, DisplayPort, PCIe and MIPI D-PHY schematics and rules in §3.1-3.4. [ti.com/lit/pdf/spracp4](https://www.ti.com/lit/pdf/spracp4)
- **AN4879** · ST, *Introduction to USB hardware and PCB guidelines using STM32 MCUs*, Rev 12 (June 2026). Fetched through a headless browser, st.com refuses plain HTTP clients. [st.com AN4879](https://www.st.com/resource/en/application_note/an4879-usb-hardware-and-pcb-guidelines-using-stm32-mcus-stmicroelectronics.pdf)
- **RP2350 HW** · Raspberry Pi, *Hardware design with RP2350*, release 3 (August 2026). [datasheets.raspberrypi.com](https://datasheets.raspberrypi.com/rp2350/hardware-design-with-rp2350.pdf)
- **CM4** · Raspberry Pi, *Compute Module 4 Datasheet*, release 4 (June 2026); §2.3 is the PCIe interface. [datasheets.raspberrypi.com](https://datasheets.raspberrypi.com/cm4/cm4-datasheet.pdf)
- **USB251xB** · Microchip, *USB251xB/xBi USB 2.0 Hi-Speed Hub Controller*, DS00001692C; §5.1.29 is the Port Swap register. [microchip.com](https://ww1.microchip.com/downloads/en/DeviceDoc/00001692C.pdf)
- **USB 2.0** · USB-IF, *Universal Serial Bus Specification*, Revision 2.0 (2000).
- **Wikipedia** · readable overviews: [USB hardware](https://en.wikipedia.org/wiki/USB_hardware), [PCI Express](https://en.wikipedia.org/wiki/PCI_Express), [HDMI](https://en.wikipedia.org/wiki/HDMI), [DisplayPort](https://en.wikipedia.org/wiki/DisplayPort), [Camera Serial Interface](https://en.wikipedia.org/wiki/Camera_Serial_Interface).
- **Bogatin** · Eric Bogatin, *Signal and Power Integrity - Simplified*, 3rd ed. (Prentice Hall, 2018), chapter "Differential Pairs and Differential Impedance".
- **Johnson & Graham** · Howard Johnson and Martin Graham, *High-Speed Digital Design: A Handbook of Black Magic* (Prentice Hall, 1993), chapter "Clock Distribution".

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`HS-1` PCIe, DP: correct AC caps present vs connector or onboard IC](hs-1.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`HS-2` Lane swaps, bit swaps: warn to check actual support](hs-2.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`HS-3` Clocked buses where some signals go through dividers or buffers and others don't: delay, setup/hold problems](hs-3.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`HS-4` Differential asymmetry](hs-4.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`HS-5` Series resistors on USB D+/D− that the transceiver does not ask for, or none where it asks for them](hs-5.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`HS-6` External D+ pull-up on a USB device that has it built in (or none on one that has not)](hs-6.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`HS-7` USB D+ and D− swapped (by pin name on the part vs the connector)](hs-7.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`HS-8` Protection device capacitance too high for the data rate (over ~4 pF on USB 2.0 HS, ~1.2 pF on HDMI, ~0.5 pF on USB 3 and PCIe)](hs-8.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`HS-9` Common-mode choke on USB 3 or PCIe lanes: hurts more than it helps at these rates](hs-9.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`HS-10` Differential pair P and N swapped across a connector or between two parts (where the receiver cannot invert polarity)](hs-10.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`HS-11` PCIe sideband missing or unpulled: PERST#, WAKE#, CLKREQ#, REFCLK; PRSNT pins on a card](hs-11.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`HS-12` PCIe, USB 3, SATA TX/RX not crossed between host and device (host TX goes to device RX)](hs-12.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`HS-13` HDMI: +5V not supplied by the source, DDC without level translation and pull-ups, HPD without its pull](hs-13.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`HS-14` DisplayPort: AUX pull-up / pull-down pair missing or on the wrong side, HPD, DP_PWR; DP++ dual-mode pins vs native DP](hs-14.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`HS-15` MIPI DSI / CSI lanes with series parts or protection in line: the lanes go straight to the connector](hs-15.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`HS-16` Reference clock coupling vs receiver type: HCSL needs 50 Ω to ground at the source, LVDS 100 Ω across at the receiver, LVPECL its bias; AC coupling only where the receiver self-biases](hs-16.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |

<!-- berc:checks-end -->

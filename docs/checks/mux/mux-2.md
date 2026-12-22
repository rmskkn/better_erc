# `MUX-2` MCUs with SVD/pin data: check the alternate function actually supports the mode used

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-12, IMP-9 |

**Data it needs:** graph, part classes, rails, pin functions, signal following.

<!-- berc:facts-end -->

**Looks at.** The vendor's pin functions of STM32 and RP2350 MCUs, the alternate function chosen for each pin in the schematic, and the part at the other end of the pin's net: a CAN transceiver, a ULPI or Ethernet PHY, a USB connector or hub, an I2C device.

**What it catches.** A signal routed to a pin that cannot carry it: a CAN transceiver's line on a pin without CAN, TX and RX of one transceiver on two CAN instances, a PHY's data line beside its pin, USB data on plain GPIOs, SCL and SDA on each other's pins, or an alternate function chosen for a pin that does not have it.

**Why it matters.** The schematic symbol of an MCU shows a few names per pin; the full alternate-function table is in the datasheet. A wrong pin is found when the firmware is written, and the fix is a board revision or bit-banging. SVD files describe registers, not pins, so the pin data has to come from the datasheet or a generated database (stm32-data for STM32, the function tables for RP2350).

**Example.** B200A rev A routes the SD card clock to RP2350 GPIO4, which is SPI0 RX, not SCK, and its D0-D3 to GPIO2, 3, 7, 6, which are not consecutive: SPI mode needs PIO or bit-banging, and PIO 4-bit SDIO needs consecutive data pins. Rework 5 and rev B move CK to GPIO2, CMD to GPIO3 and D0-D3 to GPIO4-7 (B200 rev B change list).

**How to check.** better_erc (`erc_checks/src/mux/mux_2.rs`) compares the pin with the vendor's data (`NET-12`) where the wanted function is certain:

- The alternate function chosen in the schematic (`PD5/USART1_TX`) exists on other pins of the part, and not on this one.
- The `TXD` or `RXD` of a CAN transceiver ends on one MCU pin, also through resistors or an isolator, and that pin has no CAN function. Or both lines end on CAN pins, and no CAN instance has both.
- A data or control line of a ULPI PHY, or of an MII or RMII PHY, ends on a pin without that signal, while another line of the same PHY is on its right pin. Clocks, MDC, MDIO and the error lines are not judged.
- D+ and D- of a USB connector or IC both end on pins without USB.
- SCL ends on a pin that can only be SDA, and SDA on a pin of the same instance that can only be SCL.

Not judged, because firmware can drive them from any GPIO: SPI, UART and I2C lines on pins without the function. The same holds for a pin with a programmable IO block (PIO of the RP2350), a USB connector on the TX and RX of one UART, and a net that names a function while nothing at its other end asks for it. An MCU the pin data does not cover is not judged.

**Fix.** Move the signal to a pin with the function; for PIO-style controllers, check the pin-order constraints too.

**References.** stm32-data; CMSIS-SVD; RP2350 datasheet GPIO function table; B200A hardware reference §11.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MUX-2` reports on it.

### `mux-2_pin_lacks_function`

<div class="berc-sheet" markdown>
![The test schematic mux-2_pin_lacks_function](../../assets/schematics/mux-2_pin_lacks_function.svg#only-light){ width="2036" }
![The test schematic mux-2_pin_lacks_function](../../assets/schematics/mux-2_pin_lacks_function-dark.svg#only-dark){ width="2036" }
</div>

```text
  error      MUX-2 #8h9     CAN transceiver pin U3.4 RXD goes to U1.63 PC6, which has no CAN function
                            net /CAN2_RXD, part U1, part U3
                            related: pin U1.63, pin U3.4
                            U1.63 PC6 CAN functions = none (vendor MCU pin data)
                            fix: move the line to a CAN pin of the MCU
  error      MUX-2 #m24     CAN transceiver U4: TX comes from U1.92 PB6 (FDCAN2), RX goes to U1.95 PB8 (FDCAN1), two different CAN instances
                            net /CAN3_RXD, net /CAN3_TXD, part U1, part U4
                            related: pin U1.92, pin U1.95
                            U1.92 PB6 = FDCAN2 (vendor MCU pin data)
                            U1.95 PB8 = FDCAN1 (vendor MCU pin data)
                            fix: take TX and RX from pins of one CAN instance
  error      MUX-2 #z18     Ethernet PHY: U5.5 TXD1 goes to U1.53 PB14, which has no TXD1
                            net /ETH_TXD1, part U1, part U5
                            related: pin U1.53, pin U5.5
                            U1.53 PB14 TXD1 = none (vendor MCU pin data)
                            fix: move the line to the MCU pin that has the signal
  error      MUX-2 #try     I2C crossed at the MCU: SCL of U11 goes to U10.93 PB7, an SDA pin, and SDA to U10.92 PB6, an SCL pin
                            net /I2C1_SCL, net /I2C1_SDA, part U10
                            related: part U11, pin U10.92, pin U10.93
                            U10.93 PB7 = SDA only (vendor MCU pin data)
                            U10.92 PB6 = SCL only (vendor MCU pin data)
                            fix: swap the two lines at the MCU
  error      MUX-2 #x6m     USB D+ and D- of J1 go to U10.67 PA8 and U10.68 PA9, which have no USB function
                            net /USB1_D+, net /USB1_D-, part J1, part U10
                            related: pin U10.67, pin U10.68
                            U10.67 PA8 USB functions = none (vendor MCU pin data)
                            U10.68 PA9 USB functions = none (vendor MCU pin data)
                            fix: move the lines to the MCU's USB data pins
  error      MUX-2 #52t     U10.86 PD5 is set to USART1_TX, which the part has on U10.68 PA9, U10.92 PB6 only
                            pin U10.86
                            related: net /CONSOLE_TX, pin U10.68, pin U10.92
                            USART1_TX pins = U10.68 PA9, U10.92 PB6 (vendor MCU pin data)
                            fix: move the signal to a pin with the function, or choose one this pin has
```

<!-- berc:generated-end -->

# `MUX-7` One peripheral signal on two pins, or two uses of a shared peripheral

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-12, CFG-2 |

**Missing:** shared DMA requests, timers whose channels double as another function.

**Data it needs:** graph, part classes, rails, pin functions, signal following.

<!-- berc:facts-end -->

**Looks at.** The microcontroller pins that surely carry a signal of a peripheral, by the vendor's pin data. That is a pin whose alternate function is chosen in the schematic and whose line reaches an IC or a connector, or a pin on a CAN transceiver's line that belongs to one CAN controller only. For peripherals that exclude each other, also a USB data pair on a connector or a hub, and the groups that the part database lists.

**What it catches.** The same peripheral signal routed to two pins (USART1_TX on PA9 and on PB6), or two peripherals used together that share a resource and cannot run at the same time.

**Why it matters.** A peripheral signal can be mapped to one pin at a time; the second net is dead. Shared resources are worse because they are documented in the reference manual only: on STM32F103 (low- to XL-density) USB and CAN share a dedicated 512-byte SRAM and cannot be used at the same time (RM0008 §23.2). A board with both a USB port and a CAN bus "works" with each alone.

**Example.** A USB-to-CAN adapter designed around an STM32F103C8: USB enumerates, CAN works in a test without USB, and the product cannot do both at once. The fix is an MCU change (F105/F107, G4, or one with FDCAN).

**How to check.** Map each pin to the peripheral signal it carries (`NET-12`). Two pins with one signal of a bus peripheral (USART, SPI, I2C, CAN, USB, Ethernet and similar) are a finding. Pins that resistors join are one line, as in a choice between two pins. Timer channels and clock outputs do not count, because one may be wanted on two pins.

For shared resources, two peripherals in use from one `[[part.exclusive]]` group of the [part database](../../part-database.md) are a finding. DMA requests that two peripherals share, and timers whose channels double as another function, are not checked.

**Fix.** One pin per signal; for shared resources, another instance, another family, or a documented time-sharing in firmware.

**References.** RM0008 §23.2; stm32-data.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MUX-7` reports on it.

### `mux-7_signal_on_two_pins`

<div class="berc-sheet" markdown>
![The test schematic mux-7_signal_on_two_pins](../../assets/schematics/mux-7_signal_on_two_pins.svg#only-light){ width="1518" }
![The test schematic mux-7_signal_on_two_pins](../../assets/schematics/mux-7_signal_on_two_pins-dark.svg#only-dark){ width="1518" }
</div>

```text
  error      MUX-7 #t5h     U3 uses USB (U3.45 PA12) and CAN (U3.61 PB8), which share one 512-byte SRAM and cannot run at the same time
                            net /CAN3_RX, net /USB_D+, part U3
                            related: pin U3.45, pin U3.61
                            USB and CAN share = one 512-byte SRAM (RM0008 section 23.2 p. 622) (partdb builtin:st/stm32f103xc-xe.toml STM32F103xC/xD/xE)
                            fix: an MCU whose peripherals run together, or firmware that never needs both at once
  error      MUX-7 #pv5     USART1_TX goes to 2 lines: U1.29 PA9 on /GPS_RXD and U1.45 PB6 on /MODEM_RXD. One signal of a peripheral serves one line
                            net /GPS_RXD, net /MODEM_RXD, part U1
                            related: pin U1.29, pin U1.45
                            U1.29 PA9 function = USART1_TX (derived alternate function chosen in the schematic)
                            U1.45 PB6 function = USART1_TX (derived alternate function chosen in the schematic)
                            fix: another instance of the peripheral for one of the lines, on pins that have it
  error      MUX-7 #0k0     FDCAN1_RX goes to 2 lines: U2.38 PD0 on /SPARE_RXD and U2.47 PB8 on /MAIN_RXD. One signal of a peripheral serves one line
                            net /MAIN_RXD, net /SPARE_RXD, part U2
                            related: pin U2.38, pin U2.47
                            U2.38 PD0 function = FDCAN1_RX (vendor MCU pin data)
                            U2.47 PB8 function = FDCAN1_RX (vendor MCU pin data)
                            fix: another instance of the peripheral for one of the lines, on pins that have it
  error      MUX-7 #t3n     FDCAN1_TX goes to 2 lines: U2.39 PD1 on /SPARE_TXD and U2.48 PB9 on /MAIN_TXD. One signal of a peripheral serves one line
                            net /MAIN_TXD, net /SPARE_TXD, part U2
                            related: pin U2.39, pin U2.48
                            U2.39 PD1 function = FDCAN1_TX (vendor MCU pin data)
                            U2.48 PB9 function = FDCAN1_TX (vendor MCU pin data)
                            fix: another instance of the peripheral for one of the lines, on pins that have it
```

MUX-7 also fires on the test schematics of other checks: `mux-2_pin_lacks_function`.

<!-- berc:generated-end -->

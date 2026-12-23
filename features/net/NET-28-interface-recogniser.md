---
id: NET-28
title: Interface recogniser
status: wip
summary: "Interfaces such as SPI, UART, CAN and USB recognised from pin functions and the circuit, not only from the names of nets."
code:
  - erc_analysis/src/buses/mod.rs
  - erc_analysis/src/buses/recognise.rs
  - erc_analysis/src/buses/recognise/group.rs
  - erc_analysis/src/buses/recognise/parts.rs
  - erc_analysis/src/buses/recognise/reader.rs
  - erc_analysis/src/buses/recognise/termination.rs
  - erc_analysis/src/buses/recognise/words.rs
related: [VIEW-12, NET-12, NET-22]
---

Finds SPI, QSPI, UART, RS-485, CAN, LIN, 1-Wire, I2S, USB, SWD and JTAG, SD and eMMC, MDIO, RMII and RGMII, MIPI, DDR
and high-speed lanes. I2C has an analysis of its own.

- A net is a line by its name, by a pin on it, by what the part is (`D` of a CAN transceiver), or by what the vendor data
  says of a controller's port at reset (`PA13`). Each line keeps what told it.
- A name that tells of something beside a line, such as its LED, enable or pull-up, makes none, nor does a line of I2C.
- Lines go on through series resistors, ferrites, chokes, fuses, closed jumpers and arrays of protection diodes.
- UART signals are named from the controller's side, also where the net is named from the device's.
- Nets that lack the clock or the other half join the one interface that lacks theirs, across sheets too.
- Each part has a role: controller, device, transceiver, connector or test point; unknown when nothing tells.
- CAN and RS-485 have their termination: a single resistor, a split one, or several in parallel. One behind a switch, an
  open jumper, a transistor or a relay is unknown, with the parts that switch it. So is one inside a transceiver, with
  the pin that switches it, and a full-duplex RS-485 bus whose receiver pair has none.
- Too few lines for an interface make a note with the names of the nets.

Missing: the Buses view on it (`VIEW-12`); the SER and HS checks on it. Lines are not followed through level translators,
isolators, buffers and analog switches. The termination of DDR and of high-speed pairs is not read. LVDS is not recognised.

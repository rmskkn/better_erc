# Changelog

All notable changes to better_erc are recorded here, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). [FEATURES.md](FEATURES.md) holds the current
status of every feature; this file only records what changed. IDs in parentheses (`IMP-4`, `I2C-3`) refer to
FEATURES.md and the check catalogue.

All crates share one version (`[workspace.package]`). Work commits add their entries under `[Unreleased]` and
never touch the version; the landing turns `[Unreleased]` into the new version's section. History up to 0.1.0 is
grouped by month; it was backfilled on 6 Oct 2026 from the git history.

## [Unreleased]

## [0.20.1] - 2026-12-23

### Fixed

- `RPT-9`: The pass-band gain of a filter that weakens nothing is 0 dB, not a rounding remainder.

## [0.20.0] - 2026-12-23

### Added

- `VIEW-43`: An icon shows the type of each part, in the Parts view and the inspector.
- `VIEW-44`: Pages have a panel of groups with counts; a click filters the page.
- `VIEW-45`: The Findings panel lists the findings by severity, check and sheet.
- `VIEW-5`: The Nets panel groups nets by rails, one pin, unnamed and net class.
- `VIEW-46`: The Power panel lists the rails with voltage and state; a click selects one.
- `VIEW-47`: The Boards panel lists the boards with their links; a click shows one board's links.
- `VIEW-48`: The Buses panel lists the I2C buses by name and the other interfaces by kind.
- `VIEW-49`: The MCU pins panel lists the controllers with their conflicts.
- `VIEW-50`: The Compare page lists the nets, parts and BOM lines changed since a commit, file or folder.
- `VIEW-17`: The Review page: approve, reject or comment nets and parts one by one.
- `VIEW-6`: The Signal trace page finds nets and pins by search; a double click starts the trace there.
- `VIEW-52`: Calculations page with figures, tables, curves and inputs.
- `TOOL-29`: `berc calc` shows the figures of a design's circuits as text, JSON or Markdown.
- `APP-10`: The app writes net voltages, power states and links between open projects into the project file.
- `CFG-3`: The app waives a finding with a reason and an optional last day, and removes waivers.
- `NET-8`: Power states of the project file apply to checks, calculations and views.
- `TOOL-29`, `VIEW-52`: Calculations without a known figure are one closed group; `berc calc --all` shows them.
- `NET-28`: Interfaces besides I2C are recognised with their lines, roles, and CAN and RS-485 termination.
- `RPT-6`: Calculation: voltage dividers with tolerances and the highest voltage they take.
- `RPT-9`, `RPT-7`: Calculation: corners, resonance, gain and phase of filters and dividers with a capacitor.
- `RPT-10`: Calculation: mode, gain, bandwidth, offset and ranges of op-amp stages.
- `RPT-11`: Calculation: voltage, power and measured range of current shunts.
- `RPT-8`: Calculation: how far a zener or TVS across a divider shifts its voltage.
- `RPT-19`: Calculation: the voltage of revision resistors, with a proposal for each revision.
- `RPT-3`, `RPT-4`: Calculation: inductor and capacitor currents, ripple and losses of DC-DC converters.
- `RPT-1`: Calculation: capacitance of each rail, derated at its voltage.
- `RPT-5`: Calculation: what stops first as a supply falls.
- `RPT-2`: Calculation: the known current of each supply, with the parts whose current is not known.
- `RPT-12`: Calculation: the resistance between two nets with every parallel way.
- `RPT-26`: Calculation: life, leakage, drift, self-heating and pulses of passive parts.
- `RPT-14`: Calculation: truth tables and formulas of logic gates across several ICs.
- `RPT-29`: A finding that follows from another is shown under it, and the cause takes the highest severity.
- `RPT-29`: JSON and SARIF mark a consequence with `folded_into` and a raised finding with `own_severity`.
- `SER-25`: A termination on the open contact of a non-latching relay is absent without power.

### Changed

- `VIEW-6`: A signal trace shows at once and uses the project's own part data.
- `RPT-28`: Text and Markdown show similar findings as one block that names every one of them.
- `RPT-28`, `RPT-29`: The Findings page shows similar findings as one entry and consequences under their cause.
- `DRAW-13`: One finding per sheet lists all its symbols and pins. Waivers of the old findings must be renewed.
- `DBG-19`: A series resistor of up to 100 Ω in VTref is accepted (`series_resistor_min`).
- `RAIL-9`, `RAIL-12`, `RAIL-25`: The lowest VBUS is 4.75 V for Type-C and 4.40 V for older connectors.
- `TEST-6`: The fix names a solder mask opening on fast and RF lines. A reset button is no test point.
- `GND-1`: The local ground of a single regulator is not reported. No text advises to split a ground without isolation.
- `GND-3`: The local ground of a single regulator, joined at one point, is not reported.
- `SER-13`: A single 60 Ω on a CAN bus is a suggestion where the bus leaves the board, else fine.
- `SER-13`: A fixed 120 Ω is a suggestion while the project does not state `bus_end`. The check needs no project file.
- `SER-3`: The fix is 120 Ω behind a switch, a mechanical relay or a solder jumper, with reasons from data sheets.
- `SER-3`: It covers RS-485 too, and says when the termination is absent until the board has power.
- `SER-9`: On RS-485, a single 60 Ω and a fixed 120 Ω with no stated `bus_end` are suggestions.
- `SER-9`: On RS-485, a fixed 120 Ω with `bus_end = false` is a warning.

## [0.19.0] - 2026-12-23

### Added

- `APP-1`: A `berc.toml`, `.kicad_prl` or `.kicad_dru` opens its design, in the app and in `berc`.

### Changed

- `APP-2`: The left panel lists the views as pages; the open projects are tabs in the top bar.
- `APP-1`: The open dialog and the empty views name the files that open.
- `VIEW-19`: The footprint review is an app of its own, `berc-footprints`.

## [0.18.0] - 2026-12-23

### Added

- `APP-1`: The app shows its views as tiles, opens again what was open, and takes files: `better_erc PATH...`.
- `APP-2`: A panel lists the open projects and their boards; a click narrows the views to one.
- `APP-8`: The inspector shows all details of a part, net, pin or board, and where values come from.
- `APP-9`: The power state picked in the title bar applies to all views.
- `VIEW-1`: Nets view; a part or net selected in one view is selected in all.
- `VIEW-6`: Trace view: follows a net or pin through parts and linked boards to its ends.
- `VIEW-7`: Power view: sources, converters, rails, loads and backfeed paths as a diagram, saved as SVG.
- `VIEW-8`: Buses view: I2C bus trees as a diagram and a table, with addresses, pull-ups, multiplexers and linked boards.
- `VIEW-10`: Boards view: linked boards as a diagram, with the pins that meet at each link.
- `VIEW-11`: The Boards view shows which net lands where when a plug is turned or flipped.
- `VIEW-12`: The Buses view lists SPI, UART, CAN, USB, SWD and other interfaces with their parts and nets.
- `VIEW-14`: A click on a switch in the Power view shows that power state, with what goes off.
- `VIEW-41`: Findings view: groups, filters, the fix, the sources of figures and each check's page.
- `VIEW-42`: MCU pins view: function, reset state, pulls, supply, far end and conflicts of every pin.
- `VIEW-43`: Parts view: findings, value, order code, footprint, sheet and supply of every part.
- `RPT-13`: The MCU pins are copied or saved as Markdown.

### Changed

- The app uses vhrd_egui 0.82.0.

### Removed

- The web build of the app.

### Fixed

- `NET-4`: I2C buses that cross linked boards are found, so the I2C checks see them.

## [0.17.0] - 2026-12-23

### Added

- `BAT-5`: Battery connectors whose positive pole, `connectors.REF.positive_pin`, is not on the battery rail.
- `ETH-2`: RGMII clock delays missing or added twice, from the PHY's straps and `parts.REF.rgmii_delay`.
- `I2C-20`: Devices that stretch the clock on a controller that does not support it.
- `IO-18`: Buttons without a debounce capacitor where `intent.debounce` is `"hardware"`.
- `LAY-24`: Board files without a text giving the impedance stated in `nets.X.impedance`.
- `LEAK-6`: Pull resistors that carry current in sleep, against the level in `nets.X.sleep`.
- `PAS-39`: Iron powder inductors that run hot enough to age within `intent.life_years`.
- `RATE-26`: Electrolytic capacitors that wear out before `intent.life_years` at the hottest ambient.
- `TEST-3`: Harness pins the firmware can neither drive nor read, on connectors with `self_test`.

### Fixed

- `BAT-1`: Cells and their protection are recognised by whole words.
- `BAT-2`: A resistor at the thermistor pin is judged by the charger's temperature window.
- `BAT-4`: Primary cells are recognised by whole words.
- `BKF-2`: Reports pull-ups on push-pull outputs of parts without supply.
- `BKF-11`: Judges OTG and PD ports by their role.
- `BOM-2`: Takes no working voltage for a capacitor between isolated grounds.
- `BOM-13`: Reads DNF, DNM, DNI, NF and NP as not fitted.
- `BOM-15`: Reads "life buy" and the long wording of NRND.
- `BOM-16`: Reads tolerance letters (F, J) and `+/-1%` in a Tolerance field.
- `BOM-19`: Leaves out a tolerance that was chosen for a reference or feedback job.
- `BOM-23`: Reads the lead count of names such as SOIC-8 and QFN-32-EP.
- `BOOT-3`: Resistors in parallel and dividers behind a series resistor give the right level on a boot pin.
- `BOOT-3`: A boot pin that a pull-up holds high and a push button grounds is reported.
- `BOOT-10`: A push button no longer counts as the driver of an FPGA configuration input.
- `CLK-9`, `CLK-10`, `CLK-11`: Pins named XTAL32M or XOSC32M are a 32 MHz oscillator's.
- `CLK-12`: A capacitive divider into a crystal pin is no longer reported; clock outputs of other chips are judged too.
- `CLK-16`: A backup battery on a VBAT that a diode also joins to a rail is judged.
- `CONN-1`: A diode that only leads to another signal no longer counts as protection.
- `CONN-3`: RS-232 pins named TX1OUT and RX1IN count as bus pins.
- `CONN-15`: A 20-pin JTAG header with RTCK, DBGRQ or VTREF nets is recognised, and CONN-18 accepts its 5 V pin.
- `DBG-5`: Overcurrent and error outputs, and names such as `nFLTB`, count as fault outputs.
- `DBG-9`: A load switch that an I/O expander enables needs a bypass too.
- `DBG-13`: A signal's pull-up to the input rail no longer counts as a warning of power loss.
- `DBG-23`: SON and MLF packages count as leadless.
- `DEC-3`: VCAP pins tied to VDD through 0 Ω are reported.
- `DEC-5`: A pin supplied from outside through 0 Ω needs only the datasheet's minimum.
- `DEC-6`: Rated minimums are compared with rated capacitance, effective minimums with derated capacitance.
- `DRAW-10`: A label whose wire bends or meets a pin before the column is no longer reported.
- `DRAW-14`: Parts reached only through another connector no longer count as the connector's circuit.
- `DRAW-23`: DNP, DNF and DNM in a Value are found after any sign, such as `10k-DNP`.
- `DRAW-26`: Notes with dB, giga units, `ohms` or `Vpp` count as a calculation.
- `DRV-4`: Gate resistors are compared with the lowest charge pump current of the datasheet.
- `DRV-16`: Bootstrap pins BST/SW, BOOT/OUT, VBOOT/OUT, and VBOOT/BRIDGE are recognised.
- `ETH-5`: Report Bob Smith resistors that lead to no ground through a capacitor.
- `ETH-14`: Report a DP83867 divider for a strap mode the pin does not have.
- `HS-5`: The STM32F103 needs no series resistors on USB, as ST AN4879 says.
- `HS-16`: Report HCSL lines whose resistor to ground is above `max_termination`.
- `I2C-12`: Timeouts behind a translator or multiplexer are found.
- `I2C-15`: Equal addresses behind nested or sibling multiplexers are found.
- `IO-9`: A series resistor behind the pull-down no longer hides a bootloader output that turns a gate on.
- `LAY-7`: A silk label counts for its nearest test point only.
- `LAY-9`, `LAY-21`, `LAY-22`: See a board outline that is drawn in a footprint.
- `LAY-10`: Quiet on the equal large contacts of connectors and switches.
- `LAY-21`: A voltage such as `VIN24V` is no revision, `10/100/1000` no date.
- `LAY-22`: Quiet on pads beside a cutout of their own footprint.
- `LEAK-4`: Reads more names of contacts that are closed at rest.
- `LEAK-5`: Follows a battery through its reverse protection.
- `LIB-11`: Reads upright and axial diode outlines, without false alarms on them.
- `LIB-18`: Judges mirrored LFCSP, SOT-143, SOT-563, WLP, LGA and more packages.
- `LOGIC-6`: Ports in parallel on one load share its current.
- `LVL-1`, `LVL-10`: A clamp counts only behind its resistor and only when it conducts below the limit.
- `LVL-1`: A pull-up above the supply of a translator's pull-up inside is reported.
- `LVL-12`, `LVL-13`: Pins with the bank digit first (1DIR, 2OE) are recognised.
- `LVL-12`: A direction pin is judged only for the channels it governs.
- `LVL-15`: Both transistors of a dual MOSFET with joined gates are judged.
- `MEM-2`: Controller pins named DDR_D0, DDR_DQSN0, SDQ0 and SA0 are read.
- `MEM-6`: An eMMC reset with only a capacitor, clamp or unfitted pull-up, or tied to ground, is reported.
- `MEM-9`: Resistors to a shared VTT net count as termination.
- `PAS-6`: A bias divider with a bypass capacitor at an op-amp is no filter.
- `PAS-17`: A shunt up to 0.1 Ω does not count as limiting the current.
- `PAS-19`: A capacitor of at least 10 nF on the connector side takes the strike.
- `PAS-23`: Negative buses are judged.
- `PAS-27`: Only array ends that lie side by side are compared.
- `PAS-28`: Several bias resistors are followed, also one across the thermistor.
- `PAS-29`: Diodes, op-amps and measuring ICs do not count as a bypass.
- `PAS-35`: The damping capacitor must be at least as large as the others; DEC-4 there is merged.
- `PAS-36`: The cut-off of a choke's leakage inductance is doubled to its right value.
- `PAS-38`: A capacitor behind one resistor from the output is found.
- `PAS-40`: Without a known budget, a lower grade that matters no more than the precise parts is accepted.
- `PIN-1`: Finds unprotected inputs whose return runs through a shunt or a fuse.
- `PIN-5`: A varistor, an overvoltage controller or a TVS to the connector's own return counts as protection.
- `PIN-8`: Reads TVS part numbers with HE3 and HM3 suffixes, and the breakdown of PESD5V0S1UB.
- `PIN-10`: Derates polyfuses past 85 °C.
- `PIN-14`: A varistor or overvoltage controller counts as a clamp, a series diode does not.
- `RAIL-3`: Reads the output voltage of R-78 modules and no longer takes the current of OKI-78SR for it.
- `RAIL-8`: A small capacitor behind a ferrite no longer counts as series resistance.
- `RAIL-11`: Judges converter outputs without a rail's name.
- `RAIL-24`: Reports enables that are only pulled low and have no pull-up.
- `RAIL-26`: Reports slow rectifiers drawn with a Schottky symbol when part data gives the recovery time.
- `RATE-4`: Low-side MOSFETs of a half-bridge are judged at the rail the high side switches to them.
- `RATE-5`: MOSFETs in parallel to ground are no longer charged with the whole load current each.
- `RATE-10`: An LED over its maximum current is no longer reported by RATE-7 too.
- `RATE-16`: Correct wording for a single capacitor.
- `RF-1`, `RF-2`, `RF-4`, `RF-9`: Si446x, CC13xx and STM32WBA are recognised as radios.
- `RF-1`, `RF-2`, `RF-4`: A diode, capacitor or filter described as for an antenna is no antenna.
- `RF-2`: A capacitor and inductor in series to ground count as a shunt of the network.
- `RF-5`: Control pins named CONTROL1, A and B are judged.
- `RF-8`: A short behind a series resistor of the RF line is found.
- `RF-9`: Port F pins of a PIC are no RF ports.
- `SEQ-3`: Reports card supplies without a switch or limiter.
- `SER-4`, `SER-9`, `SER-10`, `SER-13`: Termination resistors in parallel count together.
- `SER-10`: A termination behind a capacitor does not load the bias.
- `SER-11`: A weak external pull on an enable pin is reported.
- `USB-1`: Accept a UCPD, and a CC controller behind a series resistor or a port protector.
- `USB-2`: Accept a clamp behind a series resistor when more resistors follow it.
- `USB-5`: Count capacitance behind a transistor whose body diode conducts from VBUS.
- `USB-7`: Follow CC through a TCPP01-M12, whose connector side is named CC1c and CC2c.
- `WIRE-5`: Stacked pins such as `[1,2]` are found.
- `WIRE-8`: Open inputs are listed when IO-1 is disabled.

## [0.16.0] - 2026-12-23

### Added

- `ANA-18`: ADC inputs on long cables without a filter capacitor.
- `ANA-23`: Shunt sense lines that include current-carrying copper or parts, or leave at the pad's outer edge.
- `BOM-15`: MPNs that are obsolete, on last orders or not recommended for new designs, from the parts snapshot.
- `BOM-23`: Order codes of one part with different output voltage, gain, zener or stand-off voltage, or lead count.
- `BOOT-6`: ROM bootloaders reachable only through a part that the MCU's own firmware wakes or configures.
- `CONN-7`: Pin headers where a plug turned round shorts a supply or puts it on a signal.
- `CONN-20`: Buttons, encoders and potentiometers whose metal frame has no path to ground.
- `DBG-15`: Assembly variants that differ in a driven IC, with no strap that firmware can read.
- `DRAW-26`: Sheets with calculated parts and no note giving a number or naming one of them.
- `DRAW-31`: Sheets of several different sections without any heading.
- `DRAW-33`: Notes typed as tables with padded columns or one code per line.
- `DRAW-37`: Note boxes about one part, far from it and without a leader.
- `DRAW-38`: Leaders that run through wires, parts, labels or text.
- `DRV-15`: Half bridges switched by one signal and its inverter without dead time.
- `ETH-8`: Ethernet pairs that are split, on wrong contacts or reversed between PHY and jack.
- `ETH-12`: PHY resets released before an MCU starts the PHY's clock.
- `HS-3`: SPI and SD clocks that pass other buffers or translators than their data.
- `HS-16`: HCSL, low-power HCSL and LVPECL clock outputs without their termination or with one too many.
- `IO-9`: Control inputs pulled low on a pin that the ROM bootloader drives high.
- `LAY-16`: Tracks that together carry less than the stated current of their net, by the IPC-2221 formula.
- `LAY-25`: Crystals, references, ADCs and temperature sensors that a linear regulator or series resistor warms.
- `LIB-8`: Chip footprints whose pads are too short, long, narrow, wide, far apart or uneven for their case size.
- `LIB-18`: Footprints whose pads are numbered as the mirror image of their package.
- `LOGIC-4`: LED and resistor currents of an MCU's pins that add up to more than its total limit.
- `LOGIC-5`: Controllers that wait for their own firmware to start, or to reach their debug port.
- `MEM-2`: DDR data on another byte lane than its strobe, crossed strobes, exchanged address lines.
- `MEM-9`: DDR VREF dividers off half the supply and shared address lines without VTT termination.
- `MEM-12`: Memory cards whose supply the host cannot switch off.
- `PAS-31`: Converter inductors whose core loss takes over a third of their loss budget for a 40 K rise.
- `PAS-32`: Unshielded and semi-shielded power inductors near crystals, magnetic sensors, microphones and shunts.
- `PIN-2`: Fast fuses that the inrush into the bulk capacitance behind them can melt.
- `PIN-11`: Fuses rated above the contacts of the connector they protect.
- `RAIL-6`: Current-limit resistors against the datasheet range, the stated load current and the connector contacts.
- `RATE-5`: MOSFETs whose conduction loss heats them above their junction limit.
- `RATE-6`: Linear regulators whose stated load exceeds their rated current.
- `RATE-7`: Indicator LEDs that are far brighter than an indicator needs.
- `RATE-8`: Parts whose temperature range does not cover the board's, or falls short of the parts beside them.
- `RATE-25`: Converter input and output capacitors that carry more ripple current than their rating.
- `RATE-27`: Inrush, discharge and snubber resistors that take more than their pulse or power rating.
- `RATE-28`: Inductors whose stated current heats them above their thermal rating or maximum temperature.
- `RATE-30`: Film snubber capacitors whose dV/dt rating is below the slew of the switching node.
- `SEQ-4`: MOSFET soft starts too fast for their supply or too slow for the MOSFET.
- `SEQ-6`: P-channel switches that turn hard on into capacitors and pull their supply down.
- `SEQ-9`: Switched supplies that keep their charge for a card or a part that needs a full reset.
- `SER-21`: USB-UART bridge RTS/DTR directly on a reset, or open beside a ROM bootloader UART.
- `SER-23`: CAN and RS-485 connectors without the ground of the bus side.
- `USB-12`: USB devices that stay powered without VBUS and cannot see that it is gone.

### Fixed

- `CLK-5`: A reset that a pull-down holds until a controller releases it needs no pull-up.
- `IMP-13`: Pin names and numbers with a space are read as KiCad reads them, with `_`.

## [0.15.0] - 2026-12-23

### Added

- `ANA-2`: High-impedance analog inputs beside a clock pin or ball.
- `ANA-6`: Op-amp inputs outside the common-mode range of the part data.
- `ANA-7`: Op-amp outputs that cannot reach the level their stage or a logic input needs.
- `ANA-19`: DAC outputs with too low a load resistance or too much capacitance.
- `BKF-1`: Outputs that feed a switched-off rail through the clamp diodes of the inputs they drive.
- `BKF-2`: Two-way lines and pull-ups that feed a switched-off rail.
- `BKF-3`: Discrete translators whose body diodes feed the high side's rail while it is off.
- `BKF-4`: Switching converters and discrete switches that carry current back from a live output to an input that is off.
- `BKF-5`: LDOs whose output stays up while their input is off, without reverse protection.
- `BKF-7`: Signal pins tied to a live rail while the part's own supply is off.
- `BKF-8`: I2C devices on a rail that can be off, where no part data covers their bus pins.
- `BKF-9`: Connector pins through which a device with its own supply feeds an unpowered board.
- `BKF-12`: Pull-ups to a rail that can be off on lines that powered parts still use.
- `BOM-2`: One capacitance bought in a second rating or dielectric that no place on the board needs.
- `BOM-13`: DNP flags and fields of design variants that contradict each other or the base design.
- `BOOT-2`: Strap pins on a line that another part's output may drive at reset.
- `BOOT-10`: FPGA configuration pins without the pulls their guide asks for: Efinix T8, Lattice ECP5 and iCE40.
- `CFG-5`: DAC load limits of eleven STM32 entries, op-amp input range and output swing.
- `CFG-5`: Bus short currents of eight transceivers, optocoupler data of ISOM8610 and ISOM8600, current ratings of 28 transistors.
- `CFG-7`: Order codes of common passives give maker, series, technology and ratings, each from the maker's document.
- `CLK-2`: Crystal load capacitors that are not C0G or have a wide tolerance.
- `CLK-9`: Crystals whose critical gain is above the oscillator's, and a missing series resistor its maker asks for.
- `CONN-5`: High-speed pairs and fast lines on a connector without a ground contact beside them.
- `CONN-6`: Spare connector contacts for supply and ground nets close to the contact rating.
- `DBG-20`: I2C devices that no MCU pin can reset or power-cycle after an MCU-only reset.
- `DEC-2`: Rails with less capacitance than the datasheets of their parts ask for.
- `DRV-4`: Several MOSFET gates that a driver's charge pump charges too slowly or cannot hold.
- `DRV-8`: Isolated converters without output feedback whose output lacks a minimum load or a clamp.
- `ERR-1`: Parts used in a circuit that their maker's errata sheet warns about.
- `ETH-1`: Ethernet centre taps that do not suit the PHY's driver type.
- `ETH-10`: PoE powered devices without their detection and classification resistors, or without isolation from USB and HDMI.
- `ETH-11`: PHY outputs without the series resistor that the datasheet recommends.
- `ETH-13`: Ethernet magnetics with too low an isolation voltage or no PoE rating, second sources included.
- `ETH-14`: Multi-level strap dividers outside the datasheet's windows, with the internal pull and tolerances.
- `HS-2`: Lanes that arrive in another order, and crossed pairs that a part may undo.
- `HS-14`: AUX pulls, hot plug detect, DP_PWR and adaptor detect of a DisplayPort source.
- `I2C-11`: I2C devices that clamp the bus while their supply is off, from the part data.
- `I2C-12`: SMBus timeouts on buses without an I2C peripheral, and thin margins to fixed thresholds.
- `I2C-19`: Segments whose pull-ups switch off while a translator still joins them to a live bus.
- `I2C-22`: Several MCUs, SoCs or FPGAs on one I2C bus.
- `IMP-14`: Zone fills are read from the board file; LAY-5, 13, 14, 15 and 18 use them instead of zone outlines.
- `IO-13`: Peripheral resets that a resistor holds in reset and only a controller's port releases.
- `LAY-4`: Signal layers without a ground plane on a neighbouring layer.
- `LAY-5`: Ground pours on two layers with vias too far apart for the board's highest frequency.
- `LAY-6`: A pin-1 or polarity mark hidden by a neighbouring part or clipped at its pad.
- `LAY-11`: Clusters of 0402 and smaller parts too tight for hand assembly.
- `LAY-13`: Tracks that only clip a pad or via and alone hold part of the net.
- `LAY-14`: Pads, tracks and vias across an isolation barrier closer than the project requires.
- `LAY-15`: Mounting holes that are plated on no net, or have other copper under the screw's washer.
- `LAY-17`: Supply pins with no decoupling capacitor within 6 mm on the board.
- `LAY-18`: Copper under an antenna, and signals under or beside a crystal with no ground between.
- `LAY-22`: Copper under 0.5 mm from the board edge and parts under 3 mm from a V-score line.
- `LAY-23`: Silk on pads, silk text under 1 mm and text that reads backwards.
- `LEAK-2`: Lists the pins that must stay low or high-impedance while another domain is off.
- `LEAK-3`: Unconnected pins that stay floating inputs after reset.
- `LIB-2`: Connectors compared with their standard pinout; new built-in pinouts `displayport` and `sata-data`.
- `LIB-9`: Footprints that fit turned and show no pin-1 or polarity mark on silk or fab layer.
- `LIB-21`: Symbols and footprints from libraries outside `libraries.allowed`.
- `LOGIC-2`: Buttons and interrupts that also reset another controller, and shared lines that two controllers can drive.
- `LVL-8`: Logic signals with wrong levels at parts whose ground is not the board's ground.
- `NET-8`: Power states: which rails can be off while others are on, and the part or pin that does it.
- `NET-23`: Passive roles: what each resistor, capacitor, inductor and ferrite bead is for, with the pins it serves.
- `NET-24`: Each passive's technology and ratings with their sources; conflicts between sources stay visible.
- `PAS-1`: A passive of another kind than the datasheet asks for at the pin.
- `PAS-2`: Capacitor leakage on a current-set pin that shifts the output beyond its budget.
- `PAS-3`: Capacitor leakage that stalls or slows a soft-start ramp.
- `PAS-4`: A backup capacitor that leaks as much as the load it holds.
- `PAS-5`: Resistors above 1 MΩ in a precision divider or gain network.
- `PAS-6`: Class 2 ceramics in oscillators, timers, PLL loop filters and active filters.
- `PAS-7`: Class 2 ceramics in audio and precision signal paths.
- `PAS-8`: Piezoelectric ceramics at quiet pins of boards that vibrate.
- `PAS-9`: Ceramics and unshielded inductors of converters that skip pulses at light load.
- `PAS-10`: Dielectric absorption in hold, peak detector and reset integrator capacitors.
- `PAS-11`: Class 3 ceramics where the capacitance counts.
- `PAS-12`: Class 2 ceramics and polyester film in snubbers from 30 V.
- `PAS-13`: Switching regulators without an output capacitor of the kind their loop needs.
- `PAS-14`: Wet aluminium capacitors on a supply that works in the cold.
- `PAS-15`: Polarized capacitors whose voltage can reverse.
- `PAS-16`: Hot-plugged or cable-fed inputs whose bulk capacitors are all ceramic.
- `PAS-17`: Large ceramics straight across a stiff source, with nothing to limit the current when one cracks.
- `PAS-18`: Resistors without sulfur resistance on boards for sulfurous air.
- `PAS-19`: Small resistors ahead of the ESD clamp of a connector line.
- `PAS-20`: Commercial-grade passives on boards for a harsh environment.
- `PAS-21`: Capacitors across mains or an isolation barrier without a safety class.
- `PAS-22`: Precision resistors whose drift over temperature and life exceeds the budget of their place.
- `PAS-23`: Thick-film resistors in a high-voltage measuring divider.
- `PAS-25`: Current-sense shunts whose technology or two terminals limit the accuracy.
- `PAS-26`: Wirewound resistors where their inductance matters.
- `PAS-27`: Resistor arrays with elements at potentials beyond their rating, or power beside precision elements.
- `PAS-28`: NTC thermistors whose bias heats them by more than the measurement's accuracy.
- `PAS-29`: NTC inrush limiters without a bypass.
- `PAS-30`: Ferrite inductors that saturate below the converter's switch current limit.
- `PAS-34`: A ferrite bead in place of a converter's inductor, or behind a value in henries.
- `PAS-35`: A ferrite bead and ceramic capacitors that resonate undamped at the converter's frequency.
- `PAS-36`: Common-mode chokes made for another bus speed.
- `PAS-38`: Inductor DCR current sensing without a thermistor.
- `PAS-40`: Precision and general-grade resistors mixed in one circuit.
- `PAS-41`: Precision resistors in a circuit whose parts do not need them.
- `PIN-7`: Fuses whose hold current is below the stated load, or far above it.
- `RAIL-4`: A fixed regulator whose output differs from the voltage the project file states for its rail.
- `RAIL-13`: Boost converters whose output stays joined to the input while they are disabled.
- `RAIL-21`: Output capacitance under DC bias outside the regulator's range, or too much for its soft start.
- `RATE-3`: Shunts whose I²R at the stated current exceeds their rated power.
- `RATE-11`: Efinix T8: limits of the core and PLL supplies, so a 1.8 V rail on them is reported.
- `RATE-16`: Converter input capacitance left at DC bias, from the maker's curves.
- `RATE-18`: Relay coils and motors that draw more than their transistor or IC pin is rated for.
- `RATE-20`: CAN and RS-485 terminations that a bus short to the connector's supply overloads.
- `RATE-23`: Optocoupler LEDs with too little current for their output, or above their maximum.
- `RATE-29`: 0 Ω jumpers that carry more than their rated current.
- `SEQ-7`: Parts whose supplies come up in another order than their datasheet asks for.
- `SER-22`: Parasitically powered 1-Wire devices that the pull-up cannot feed.
- `TEST-7`: Test points too narrow, too close or under solder mask, for a hand probe or a fixture.
- `USB-14`: USB hubs with open straps, VBUS detect on their own supply, or wrong non-removable ports.

### Fixed

- `NET-7`: Pins named `ADC_IN1`, `ADC1_IN3` or `ADC_CH2` are analog inputs.
- `SHORT-5`: A 1-Wire device with its supply pin on ground is parasitically powered, not shorted.

## [0.14.0] - 2026-12-23

### Added

- `BAT-7`: Fuel gauge's sense resistor in the wrong battery lead, or its sense inputs swapped.
- `BOM-16`: Resistors in feedback, reference, ADC, shunt and gain circuits with no tolerance or one wider than 1 %.
- `BOM-19`: The one resistor or capacitor whose size, mount, dielectric or tolerance differs from its siblings of the same job.
- `BOOT-11`: Boot strap that a capacitor still holds at the wrong level when the reset ends.
- `CFG-5`: Soft-start maximum of the AOZ1375 (`RAIL-16`), reset delays of STM32 parts.
- `CFG-5`: GPIO limits of STM32F0, F1, F3, F4 and L4, stated part classes, merged pin tables, lookup by Value.
- `DBG-6`: Supply inputs and firmware-switched or selected rails that no ADC can measure.
- `DRAW-14`: A connector with its own circuit behind it, or its TVS drawn far away.
- `DRAW-15`: Decoupling capacitors parked far from their rail's supply pins, or on a sheet without one.
- `DRAW-18`: Sheet with too many symbols for its paper and little of it left free.
- `DRV-21`: MOSFET gate that a divider or switch leaves near its threshold.
- `GND-2`: Y capacitor suggested between isolated grounds that a converter bridges.
- `GND-6`: Isolation ratings across a barrier below the project's `isolation_voltage`.
- `LAY-1`: Parts, pad nets, net names and values that differ between schematic and board.
- `LAY-9`: Machine-assembled boards with no free edge strips and no panel rails planned.
- `LAY-12`: Big through-hole pads that join copper planes without thermal relief.
- `LAY-21`: Boards without a readable revision or date code, and optionally without a serial number blank.
- `LIB-17`: Parts out of step with their KiCad library symbol or footprint, with `libraries.read = "yes"`.
- `LIB-22`: Footprint whose 3D model is missing, with `libraries.read = "yes"`.
- `LIB-23`: 3D model off its courtyard, with `libraries.read = "yes"`.
- `LIB-24`: Pads that no lead of the 3D model reaches, with `libraries.read = "yes"`.
- `LIB-26`: 3D model file not written in millimetres, with `libraries.read = "yes"`.
- `LVL-3`: I2C translators whose higher-side parts all read the lower rail as high.
- `NAME-8`: Rail named for a voltage that a PD port, battery, project range or moved feedback does not hold.
- `RAIL-23`: Regulator part numbers or value that set different output voltages or feedback references.
- `RF-3`: RF pins whose datasheet asks for a series capacitor and that conduct DC to another part.
- `RF-4`: Antenna on a transmitting radio with no test connector on the path.
- `RF-8`: DC feeds at RF pins that take none, and rails shorted to ground over an RF line.
- `SHORT-8`: Capacitors and TVS diodes across a battery or stated input ahead of any fuse.
- `TOOL-26`: `berc part --json` states each pin's use and active level.
- `TOOL-27`: `berc parts list`: every part of one or more designs as JSON, with each pin's net, type and use.
- `TOOL-28`: `berc checks compare`: findings of another berc version against this one's over many designs, per check.

### Fixed

- `BKF-11`: A terminal block that supplies VBUS counts as a source.
- `BOM-10`: Shunts below 1 Ω need no E-series value.
- `CFG-2`: `berc check --only` no longer calls waivers of checks that did not run unmatched.
- `DBG-4`: A reference rail (`VREF`, `AREF`) needs no LED.
- `DBG-14`: Fine-pitch, USB, HDMI, RJ45, card, FPC and coaxial connectors are no probe access (also `DBG-18`, `TEST-5`).
- `DEC-7`: Capacitors on the part's own sheet count first; reference and analog-switch pins are no supplies.
- `DRAW-44`: Parts left of their heading join the section they are wired to (also `DRAW-36`, `DRAW-45`).
- `DRV-7`: Filter inductors and CAN chokes make no switching node.
- `DRV-17`: An LED driver on a shared ground or rail no longer excuses other LEDs there.
- `I2C-1`: The message names the resistors when only one line is pulled up or their rails differ.
- `IO-16`: No finding for Rp and Rd on a CC line between two linked boards.
- `LIB-3`: Solid-state relays are a class of their own, no MOSFETs.
- `LVL-7`: No finding on translators whose pin names give their bank.
- `NET-7`: LED driver ICs are no LEDs, and `WC` of a memory is write protect.
- `PIN-3`: The message names only the parts between the supply and the connector.
- `RAIL-22`: Inductances in order codes (`-1R0M`) and the value `0?` read.
- `TOOL-12`: `${KIPRJMOD}` in 3D model paths resolves for a project given by a relative path.
- `TOOL-13`: `berc place-fields` moves the right symbol's fields when symbols share a UUID; `berc fields sync` refuses such a file.

## [0.13.0] - 2026-12-23

### Added

- `BKF-10`: Translators whose internal pull-ups feed a device behind a connector without a supply contact.
- `BOOT-4`: Boot button, jumper or header on an STM32 pin that the delivered option bytes ignore.
- `BOOT-5`: Field-updatable board where nothing can force the ROM bootloader.
- `BOOT-7`: RP2350 whose only flash is on the second chip select, which the ROM does not boot from.
- `BOOT-8`: Parts strapped to wait for a controller's configuration.
- `BOOT-9`: Strap pin that another chip's pull or output works against at reset.
- `CFG-2`: `usb_role` and `usb_uses` state what a USB connector is for.
- `CFG-2`: `bus_nodes` states how many nodes a connector's bus has.
- `CFG-2`: `keeps_time` states that a board keeps time without its main supply.
- `CFG-5`: Pin limits, crystal drive and pulls of more STM32 parts, gate drivers, USB and RF modules, crystals, fuses and diodes.
- `CLK-4`: LEDs and pull-ups that overload a crystal pin used as an IO.
- `CLK-11`: Watch crystal that the low-speed oscillator cannot drive.
- `CLK-12`: Oscillator output on a crystal pin without the coupling the datasheet asks for.
- `CLK-16`: RTC without a 32 kHz crystal or a backup source.
- `CLK-17`: Watchdog wired to the reset with no way to disable it for debugging.
- `CLK-19`: Crystal tolerance looser than USB or CAN needs.
- `CONN-1`: Signal lines from external connectors to an IC without a TVS, ESD array or clamp.
- `CONN-3`: One-way TVS or Zener diodes on CAN, RS-485, RS-232 and other bipolar lines.
- `CONN-9`: Bidirectional TVS diodes in front of logic and supply pins that nothing else holds at ground.
- `CONN-11`: Connector contacts that carry more than their rating, from the currents in the project file.
- `CONN-12`: Connectors rated below the highest voltage of their nets.
- `DBG-5`: Fault flags that nothing reads or shows.
- `DBG-9`: Firmware-controlled power switch of the whole board without a bypass footprint.
- `DBG-13`: Board that writes to a card without an early warning of power failure.
- `DBG-23`: Leadless MCU with free GPIOs and none of them on a pad.
- `DEC-6`: Switching converter outputs with too little derated capacitance for the datasheet or a load step.
- `DEC-9`: Ferrite beads near their rated current, or whose DC resistance drops the rail.
- `DRV-3`: PWM pins too weak for a MOSFET's gate charge.
- `DRV-13`: Loads on a low-side switch whose signals reach ICs on the main ground.
- `DRV-16`: Gate drivers without their bootstrap capacitor or diode.
- `DRV-19`: Gate driver output wired straight to a gate, without a resistor.
- `ETH-9`: Ethernet PHY crystal or oscillator tolerance above the PHY's limit.
- `HS-1`: AC coupling capacitors missing, doubled or on the wrong side of PCIe, USB 3 and DisplayPort lanes.
- `HS-8`: Protection parts with too much line capacitance for high-speed USB, HDMI, USB 3 or PCIe.
- `HS-11`: PCIe reset or clock not connected, WAKE# or CLKREQ# without pull-up, cards without the PRSNT loop.
- `HS-13`: HDMI sources without 5 V, with DDC at the wrong level or unpulled, or HPD without its pull-down.
- `LIB-1`: Pin names that differ between symbols of one part, and MCU symbols without their part number's pinout.
- `LIB-11`: Diodes whose symbol puts the anode at the footprint's cathode bar.
- `LVL-1`: Pull-ups and dividers that put a pin above its maximum, above its output supply or below its threshold.
- `LVL-5`: Auto-direction translators on one-way signals, or with resistors against their weak outputs.
- `LVL-11`: Edge-accelerated translators that drive push-pull signals into a pull-down, a connector or a capacitor.
- `LVL-15`: MOSFET level shifters whose pull-up is too slow for SPI, clock, debug or LED data lines.
- `MEM-5`: SD card-detect inputs that read the same with and without a card.
- `MEM-6`: eMMC VCCQ on another voltage than the host's pins, and an RST_n that nothing pulls or drives.
- `MEM-7`: SD line stated faster than 50 MHz on host pins with a fixed 3.3 V supply.
- `MUX-7`: One peripheral signal on two pins, and peripherals that cannot run together.
- `MUX-8`: Level too high for an MCU pin when a free pin would take it.
- `PIN-10`: Resettable fuses that can trip in normal use, or drop too much after a trip.
- `PIN-13`: Series input diodes above 1 A that a MOSFET would replace.
- `PIN-14`: Cable-fed or hot-plugged inputs whose ringing passes a part's absolute maximum.
- `PIN-16`: Regulators on long cables that stay on below their output voltage.
- `RAIL-20`: Reference inputs without a capacitor or straight on a switching converter's output.
- `RAIL-26`: Switching converters that rectify through a slow diode, a MOSFET's body diode or nothing.
- `RATE-14`: TVS and Zener diodes that let a signal exceed the absolute maximum of the IC pin behind them.
- `RATE-17`: Tantalum and electrolytic capacitors without derating, and tantalums straight on a battery or connector.
- `RATE-19`: Parts rated too low for the VBUS of a USB-C port that can negotiate Power Delivery.
- `RATE-21`: Linear regulators whose stated load heats the junction above its limit in their package.
- `RATE-31`: Supercapacitors and electrolytics in series without a balancing resistor across each.
- `RF-1`: Radio chip to antenna or connector without a tuning network.
- `RF-2`: Radio path to an antenna or connector without a π or T network.
- `RF-5`: Control pins of RF switches and amplifiers that are open or only driven by a port.
- `RF-6`: Radio crystal tolerance looser than the radio allows.
- `RF-7`: Module antenna pin wired to an antenna the module does not use.
- `RF-9`: Radio with nothing on its RF port.
- `SEQ-3`: SD sockets on an IC's rail with no switch or resistor, or no capacitor behind it.
- `SEQ-8`: Resets of multi-rail parts that only resistors and capacitors release.
- `SER-3`: CAN termination switched by a MOSFET, analog switch or solid-state relay.
- `SER-4`: LVDS receiver input without the termination its datasheet asks for.
- `SER-12`: CAN or RS-485 lines swapped against the connector's pinout, stated or CiA's for a 9-pin D-sub.
- `SER-16`: Stated CAN bus speed above the transceiver's data rate.
- `SER-24`: RS-485 unit loads of nodes and bias resistors over 32, from the stated node count.
- `USB-3`: Type-C SBU contacts with less than 950 kΩ to ground outside an alternate mode.
- `USB-15`: SuperSpeed lane on one orientation of a Type-C receptacle, or on both without a mux.
- `USB-17`: Micro/Mini-B ID pin open on an On-The-Go port, or wired on a device-only port.
- `USB-18`: Type-C CC and SBU clamps that conduct below VCONN or VBUS, and too much capacitance on CC.
- `USB-19`: Reduced Type-C receptacle without the contacts that `usb_uses` in the project file needs.

### Fixed

- `CLK-5`: A reset pin that is also the part's power-good output needs no pull-up or capacitor (also `CLK-7`).
- `HS-5`: Pins named `DP` and `DM` on one IC are USB lines.
- `NET-7`: A compute module is a processor, and a part `M` with many pins is no motor.
- `TEST-5`: Lines of a PCIe or Ethernet pair are no UART.
- `USB-7`: CC lines are followed through port protectors with `CC1C` and `CC1S` pins.
- `USB-20`: No finding behind a port protector that shows Rd while unpowered.

## [0.12.0] - 2026-12-23

### Added

- `CFG-5`: Figures for more regulators.
- `CFG-5`: I2C addresses by strap in the part database.
- `NET-12`: Reset, boot and debug roles of STM32 and RP2350 pins.
- `ANA-1`: ADC pins behind a divider with more source resistance than the ADC converts from.
- `ANA-5`: Amplifier reference pins fed from an unbuffered divider.
- `ANA-9`: Amplifier output with more load capacitance than its datasheet allows.
- `ANA-13`: ADC inputs whose highest voltage is above the ADC's full scale.
- `ANA-14`: Current-sense amplifier on a net above its common-mode limit.
- `ANA-15`: Shunt and gain that saturate below the stated current or use little of the ADC range.
- `ANA-17`: Thermistor or potentiometer fed from another supply than the ADC's reference.
- `ANA-20`: Analog inputs above their rating with no clamp.
- `BAT-1`: Rechargeable lithium cells without a protector; `BAT-1.pack` states whether packs protect themselves.
- `BAT-2`: Charger thermistor pin left open, tied to a rail or ground, or with the wrong resistor.
- `BAT-3`: Charger without power path whose battery net also supplies a regulator or MCU.
- `BAT-6`: Regulators that run a lithium battery below its cut-off.
- `BOOT-1`: BOOT0 pin that nothing holds at reset.
- `BOOT-3`: Boot pin whose resistors start the bootloader instead of the flash.
- `DBG-19`: Debug header whose VTref is missing, behind a resistor or on another rail.
- `DBG-21`: JTAG inputs that float by the datasheet and have no pull.
- `DBG-22`: SWDIO and SWCLK without a pull on parts that have none inside.
- `ETH-4`: PHY address straps that nothing sets, equal addresses on one MDIO bus, addresses with a special meaning.
- `ETH-5`: Cable-side centre taps and unused pairs left open or terminated wrongly.
- `ETH-6`: RMII reference clock with two sources, or with none that gives 50 MHz.
- `ETH-7`: LEDs on PHY strap pins that work against the pull.
- `HS-5`: USB series resistors a part does not want, or lacks.
- `HS-6`: USB D+ pull-up doubled or missing.
- `HS-10`: Differential pair crossed between two parts.
- `HS-12`: PCIe and USB 3 TX wired to TX.
- `I2C-5`: Parts that answer at the same address on one I2C bus.
- `I2C-13`: Static-offset I2C buffers that face each other or a part with a lower VIL.
- `I2C-15`: Equal addresses and excess capacitance that an I2C switch can join.
- `I2C-16`: I2C parts strapped to a reserved address.
- `IO-2`: Analog switch select that only a port drives, without a pull.
- `IO-17`: Pull too weak for the pins' leakage or too strong for the output.
- `LEAK-4`: Pull or divider that draws current through a normally closed contact.
- `LIB-4`: Pin whose electrical type does not fit the role the part data or MCU pin table states.
- `LIB-5`: IC symbol whose pin numbers do not match the package, or give one number two functions.
- `LIB-7`: MCU symbol that hides a reset, boot or SWD pin.
- `LIB-10`: Exposed pad left open, on the wrong net, or connected although the datasheet wants it open.
- `LOGIC-6`: Pin loaded above its absolute maximum current by an LED or resistor.
- `MUX-4`: GPIO on a pin that is the reset input or BOOT0 as delivered.
- `MUX-5`: Debug pins that drive LEDs, transistors, control pins or I2C and UART parts.
- `RAIL-7`: Feedback divider outside the datasheet's impedance range.
- `RAIL-8`: LDO output capacitor below the minimum or outside the ESR range.
- `RAIL-12`: Buck below its minimum on-time or above its maximum duty cycle.
- `RAIL-22`: Inductor value outside the datasheet range.
- `RATE-10`: LED whose series resistor lets through more than its maximum forward current.
- `RATE-13`: Diode whose reverse voltage or forward current exceeds its rating.
- `RATE-22`: Zener whose series resistor allows more power than its rating.
- `RATE-24`: LED that can see more reverse voltage than its rating.
- `SER-1`: UART lines that join only TX pins or only RX pins of two ICs, also over series parts.
- `SER-2`: SPI chip selects tied to ground, directly or through a resistor.
- `SER-5`: Buses that lack a line for every device, or have two lines on one net.
- `SER-6`: SPI slaves missing a clock, data or select line that their bus has.
- `SER-8`: UART flow control lines that join RTS to RTS or CTS to CTS.
- `SER-10`: RS-485 buses without, with reversed or with too weak bias on a transceiver that is not fail-safe.
- `SER-20`: RS-232 connectors wired to MCU pins without a transceiver.
- `TEST-6`: Clock, reset, enable and power-good nets without a test point.
- `USB-2`: Type-C CC and SBU contacts that reach an IC pin rated below the port's highest VBUS.
- `USB-5`: USB device ports with more than 10 µF on VBUS and no inrush limiter.
- `USB-7`: Two Rd or two Rp on one Type-C CC line, a controller's own Rd included.
- `USB-13`: VBUS on an IC pin above its absolute maximum, also behind a divider or with the part off.
- `WIRE-9`: No-connect flag on a pin the datasheet requires connected.
- `WIRE-10`: Hidden power pins that join a net by name with nothing drawn on the sheet.
- `WIRE-15`: Four-way wire junctions, and labels on wires that cross without a junction.
- `WIRE-16`: Nets that are no member of their bus, and joined buses whose members differ.
- `WIRE-17`: ERC and DRC rules set to ignore, and exclusions without a comment, in the KiCad project.

### Changed

- Check pages: examples describe the fault in general terms, references name public documents only.

### Fixed

- A jack with LEDs inside is a connector, and its LEDs count as LEDs (NET-7).
- `PIN-3` no longer takes the winding taps of an RJ45 jack for power outputs.
- A four-wire SPI part may call its clock `SCL` (`SER-18`, `SER-19`).

## [0.11.0] - 2026-12-23

### Added

- CFG-5: part database of datasheet figures, pin limits and required networks; a project adds its own in `parts/`.
- CFG-2: net currents and kinds, connector facts and `[intent]` in the project file.
- NET-5: converters with their enables, computed rail voltages with their source, and what each rail feeds.
- NET-7: what each pin is for, how it drives, its supply, thresholds and limits.
- NET-10: signals followed through resistors, FETs, switches, translators, isolators and connectors.
- NET-12: pin functions of STM32 and RP2350 MCUs.
- BAT-4: primary cell that a supply can charge.
- CLK-1: MCU that uses CAN or USB without a crystal where its internal clock is too inaccurate.
- CLK-8: crystal load capacitors that miss the crystal's load capacitance.
- CLK-10: crystal frequency outside the range of the oscillator it connects to.
- CLK-13: floating enable or standby pin of an oscillator or clock buffer.
- DEC-3: STM32 VCAP pin without its capacitor, or with one too small.
- DEC-5: capacitor the datasheet requires at a regulator, charge pump or filter pin missing or off value.
- DEC-13: bias or set resistor missing, off value or of too loose a tolerance.
- DRV-1: gate drive that does not clear the MOSFET's highest threshold.
- DRV-2: high-side MOSFET that never turns off, or whose gate never rises above the rail.
- DRV-10: gate-source voltage above the MOSFET's rating.
- DRV-11: MOSFET whose body diode keeps its load powered when it is off.
- DRV-18: LED whose forward voltage reaches or exceeds its supply.
- DRV-20: MOSFET driven below the gate voltage its on-resistance is specified at.
- GND-1: grounds split on a board without isolation between them.
- GND-4: net used on both sides of an isolation barrier.
- GND-5: part, debug header or mounting hole that bridges an isolation barrier.
- I2C-14: push-pull auto-direction translator on an I2C bus.
- I2C-17: floating I2C address pin.
- IO-3: enable that only a GPIO drives, without a pull for the time before firmware runs.
- IO-12: output enable that nothing holds at its disabled level until firmware runs.
- IO-14: floating strap or mode pin that the datasheet forbids leaving open.
- LVL-2: output or pull-up whose high level stays below the input's threshold.
- LVL-10: output or pull-up above the absolute maximum of the input it drives.
- LVL-12: translator direction pin that floats or points against the signal.
- LVL-13: translator output enable that floats, or is on before both rails are up.
- LVL-14: isolator or transceiver channel wired against its signal.
- MEM-4: floating WP#, HOLD# or RESET# of an SPI flash whose datasheet forbids it.
- MEM-11: memory write-protect pin left open where the datasheet forbids it.
- MUX-2: MCU pin without the CAN, USB, PHY, I2C or alternate function it is wired for.
- MUX-6: analog signal on an MCU pin without an analog input.
- NAME-3: rail with one fixed voltage that its name does not state.
- PIN-1: power input without reverse polarity protection.
- PIN-5: power input without a TVS, clamp or overvoltage switch.
- PIN-9: TVS on a power input that clamps above the absolute maximum of the parts behind it.
- PIN-12: batteries, barrel jacks and terminal blocks joined without ORing.
- PIN-17: PMOS reverse-polarity switch beyond its gate rating or never fully on.
- RAIL-2: regulator output computed from its divider against the net name or the project file.
- RAIL-9: linear regulator whose lowest input leaves less than its dropout.
- RAIL-10: bootstrap capacitor missing, tied to ground or far from the datasheet value.
- RAIL-11: regulator that senses in front of the part its whole load sits behind.
- RAIL-14: power-good line that is read without a pull-up, or pulled up to the rail it enables.
- RAIL-15: regulator enable above its maximum or below its high threshold.
- RAIL-16: soft-start, compensation or timing pin without the part the datasheet requires.
- RAIL-17: open regulator configuration pin where the datasheet forbids it.
- RAIL-24: open regulator enable where the datasheet forbids it.
- RAIL-25: regulator whose input can fall below its minimum supply.
- RATE-4: MOSFET whose drain-source rating is below the voltage it blocks.
- RATE-11: supply pin on a rail outside the part's operating range or above its absolute maximum.
- RATE-12: regulator whose input can exceed its maximum input voltage.
- SEQ-2: converter whose enable only its own output raises.
- SER-7: CAN TX and RX crossed between controller and transceiver.
- SER-9: RS-485 bus end without termination.
- SER-11: RS-485 driver enable without a pull to the receive state.
- SER-13: CAN termination that does not fit the node's place on the bus.
- SER-15: floating standby or mode pin of a CAN transceiver.
- SER-17: transceiver logic supply that does not fit the MCU pins it talks to.
- SER-18: SPI slaves that share a chip select, and logic outputs that never release MISO.
- SER-19: SPI chip select that no resistor holds while the host is in reset.
- SHORT-9: diode or body diode that conducts from a rail to ground or a lower rail.

### Fixed

- NET-19: protection switches, isolators, transformers, two-pin crystals and buzzers get their right part class.
- NET-5: an analog switch contact drawn as a power output no longer makes its rail an output of the board.
- NET-5: a load switch's open-drain flag named like a rail (`PWR_FLT`) is a signal.
- IO-1: soft-start, setting and internal supply pins with their capacitor or resistor no longer count as floating.
- ANA-3: a protection switch that limits its current with a shunt needs no filter.

## [0.10.0] - 2026-12-22

### Added

- ANA-8: op-amp input driven beyond its supply with no series resistance.
- BKF-11: USB VBUS joined to a system rail.
- CONN-15: debug header pinout against the standard it claims.
- CONN-18: power and ground on adjacent pins.
- CONN-19: high voltage and logic on adjacent pins.
- DRAW-1: ground symbol not pointing down (rotated or mirrored).
- DRAW-2: positive supply symbol not pointing up (negative rails pointing down are right).
- DRAW-3: symbol pin, wire end, label anchor or sheet pin off the 1.27 mm connection grid.
- DRAW-4: wire end or pin on another wire without a junction.
- DRAW-5: diagonal wire segment.
- DRAW-6: wire drawn on top of another wire, or of zero length (left over after a drag).
- DRAW-8: reference or value reading vertically: the fields of a rotated part turned with it instead of being placed horizontally.
- DRAW-10: labels stacked next to each other but not aligned (anchors a grid step or two apart).
- DRAW-13: hierarchical sheet symbol with input pins on its right side or output pins on its left.
- DRAW-16: drawing fills too little of the sheet, or runs into the frame or title block.
- DRAW-17: drawing not centred on the sheet.
- DRAW-19: title block without a title, revision or date, or with a text variable that does not resolve.
- DRAW-20: sheets of one project with different revisions in their title blocks.
- DRAW-21: sheets of one project on mixed paper sizes, or a sheet larger than A3.
- DRAW-22: reference designator hidden on a placed part (power symbols, logos and mounting holes aside).
- DRAW-23: value or field says DNP while the part's DNP attribute is not set.
- DRAW-24: text smaller than 1.27 mm (fields, labels, pin names, notes): unreadable on a print of the sheet's paper size.
- DRAW-25: hierarchical sheet without a meaningful name (`Sheet1`, `Untitled`), or two sheets with the same title.
- DRAW-27: colour set by hand on wires, labels or text: it carries meaning a black and white print loses.
- I2C-6: I2C over a coarse connector.
- I2C-8: pull-up too weak for the bus speed.
- I2C-21: bus capacitance over 400 pF.
- LAY-7: test points without their net name on the silk.
- LAY-8: no fiducials on a machine-assembled board.
- LAY-10: large pads with a full paste aperture.
- LAY-20: pin-1 orientation differs between connectors of one type.
- LEAK-5: indicator LED permanently on a battery rail.
- LEAK-7: battery measurement divider always connected.
- LIB-12: footprint without a courtyard.
- LIB-13: units of one part disagree.
- LIB-16: pin without a pad, pad without a pin.
- LIB-20: placed footprint overrides the symbol's own `Footprint`.
- LIB-25: 3D model scaled.
- LIB-27: 3D model turned by an odd angle.
- LIB-28: footprint with no 3D model shown.
- PIN-8: TVS standoff voltage below the input's operating maximum.
- PIN-15: fuse voltage rating below the supply voltage.
- RAIL-3: net name carries a voltage that is wrong.
- SHORT-10: TVS or zener with standoff voltage below the net voltage.
- USB-6: USB host port with less than 120 µF bulk on VBUS.
- USB-8: CC resistors against the port role.
- WIRE-3: label not attached to a wire or pin.
- WIRE-4: hierarchical sheet pin without a matching label.
- WIRE-5: power symbol and a signal label with the same name.
- WIRE-6: global label used on one sheet only.
- WIRE-7: no-connect flag on a pin that also has a wire.
- WIRE-8: unconnected pin without a no-connect flag.
- WIRE-12: same label text in different scopes.
- RPT-6: voltage dividers and their ratios are recognised; the report is still to come.

### Changed

- The feature tracker is one file per feature under `features/`; `FEATURES.md` is the index generated from them.
- `berc check` shows drawing-style findings last, under a `Drawing style` heading; Markdown folds them.
- TEST-1 no longer repeats the pins WIRE-8 reports.

### Fixed

- Footprint review draws solder paste openings on non-square and paste-only pads as KiCad does.
- I2C checks no longer take pull-ups to a rail and an enable net for a tie to another bus.
- DRAW-52 lists the nets its message names.

## [0.9.2] - 2026-12-21

### Fixed

- A sheet name containing `/` no longer breaks the dump round-trip of hierarchical net paths.
- erc_kicad now uses a symbol's library unit name, not just the unit letter, in default net and pad names.
- IMP-13: nets reaching other sheets through buses are now named as KiCad 10 names them.
- IMP-13: a pin's default net name uses its library name, not the alternate chosen, as KiCad does.

## [0.9.1] - 2026-12-21

### Fixed

- `IO-16` no longer flags a divider when a pull-up or pull-down is a thermistor: a temperature sensor, not a strap.

## [0.9.0] - 2026-12-19

### Removed

- **Breaking:** `LIB-30` and `berc fix datasheet-links` dropped: the KiCad fork's datasheet handler passes a symbol's Mpn fields to a program (TOOL-19).

### Fixed

- `IO-1`: a regulator's bootstrap pin with its bootstrap capacitor no longer counts as a floating input.
- `HS-4`: a series chain from one line of a pair to the other (jumper plus termination) counts as symmetric.

## [0.8.5] - 2026-12-18

### Added

- `berc net` and `berc part`: where a net goes through passives, with pin types, dividers and rails (TOOL-26).
- `berc net --sch`: the net drawn top to bottom in the terminal, passives inline, `--ascii` fallback (TOOL-26).
- `berc net`: divider resistors named top and bottom; a resistor from a logic-driven signal is a divider's top (TOOL-26).

## [0.8.4] - 2026-12-18

### Added

- `berc check` on a pipe ends a report with open findings with a note to fix every one, drawing findings too (TOOL-24).
- Python placer prototype: parts clustered around their anchors, grouped beside the board, escape-checked on 1 and 2 layers (TOOL-25).
- Placer prototype keeps parts inside the outline, lines blocks up in same-size rows, puts the inductor at SW first (TOOL-25).

### Fixed

- A net named like a rail that only logic outputs drive, with no power pin on it, is a signal (NET-5).
- A regulator's bootstrap node (`CBOOT`, `BST` pins, `5V0_BST` names) is no rail; RAIL-1 skips bootstrap pins (NET-5).
- The app's top bar is vhrd_egui's current `TopBar`, with File, Window, Theme and Colours in its slots (APP-7).

## [0.8.3] - 2026-12-16

### Changed

- `DRAW-59` is a warning: KiCad showed it as info, so the drawer never saw it.

## [0.8.2] - 2026-12-16

### Added

- `DRAW-12`: a mirrored or turned symbol whose inputs face right and outputs left, against left-to-right flow.
- `DRAW-59`: a bus broken out into labels that each reach one place on the sheet, where wires would do.
- `DRAW-12`: judges a regulator or load switch by its supply path, not its control inputs.

### Fixed

- `DRAW-36`: feedback-loop labels are no ports; rail labels on plain stubs are ports, not supplies.
- `DRAW-34`: a wire of a label's own net passing its text's start or end keeps the text margin.
- `DRAW-36`: sections start at non-bold headings too (also `DRAW-44`, `DRAW-45`); parts passing along one column always pair.

## [0.8.1] - 2026-12-15

### Fixed

- `DEC-7`: regulators count their ceramic input capacitors, a capacitor across two power pins counts, uncounted capacitors are named.
- `DRV-5`: only an inverter whose drain reaches an input is reported, not a FET switching a bleed load.
- `WIRE-13`: an inductor into a rail takes a switch node, and a resistor takes a `REF`-type setting pin.

## [0.8.0] - 2026-12-15

### Added

- A part's field naming a field of its sheet symbol (`${RS}`) reads that field's text, per copy of the sheet.

### Fixed

- KiCad import: a bus member that passes through a sheet from bus to bus without a wire stays one net.
- `berc place-fields` works on a project that places one sheet twice; it stopped with a panic.
- `DRAW-9`, `DRAW-34`: a bus may meet its own label and the sheet pin it ends on, as a wire may.
- `DRAW-39`: nets on a bus named by a bus alias count as bused.
- `berc place-fields`: fields keep off no-connect flags.

## [0.7.0] - 2026-12-14

### Added

- DRAW-32: a Spec note kind for a section's design values, green `rgb(56, 142, 60)` by default (`drawing.note.colour.spec`).
- `draw_check` routes an orthogonal wire on a grid by length, bends and crossings, and scores drawn wires alike (DRAW-56).
- `DRAW-56`: a small part joined by a label where a wire would do, with the route or the move (NET-26).
- `DRAW-11`: a vertical label that fits written horizontally, on its wire or a stub of one bend; IC columns stay quiet.
- `DRAW-40`: signal wires, each branch from a pin weighed against the routed wire; routes keep off part bodies (NET-26).
- `DRAW-57`: the same circuit drawn twice by hand, with its differences, proposes one sheet placed twice (NET-5).
- `berc arrange` proposes a placement that wires a sheet's blocks, with an SVG; DRAW-39 (buses) and DRAW-58 report from it (TOOL-22).
- A drawn sheet's ties carry the sheet pins on them, so drawing checks see sheet symbols wired to parts (TOOL-22).
- `DRAW-40`: a part with few nets whose wires take fewer bends or crossings turned, mirrored or moved.
- `DRAW-40`: a part of up to `pins_max` pins moves with the power symbols and labels hanging on its other pins.
- Agent skills in `.agents/skills` for running berc, drawing sheets, parts and footprints, board tools and developing better_erc; `AGENTS.md` and `.claude/skills` link to them, and `just skills` (run by `just install`) links them into `~/.agents`, `~/.claude` and `~/.hermes`.

### Changed

- DRAW-52 and DRAW-53 are warnings: parts and sheets joined by labels alone are easy to miss as suggestions.
- DRAW-32: the solid grey parameter box is replaced by a Spec note and is reported as the old style.

## [0.6.9] - 2026-12-12

### Added

- New crate `draw_check`: drawing geometry and text boxes from font metrics, for other tools to share (TOOL-21).
- `draw_check` holds the pair sweep, near-miss alignment and line-up that DRAW-7, -9, -34, -36 and -45 run on (TOOL-21).
- The catalogue marks each check done, in progress or planned and counts them per tier against release goals (DIAG-8).
- ANA-26 reports an analog switch or mux channel beyond the switch's supply; analog switches get a part class.
- USB-20 reports STM32 UCPD dead-battery pins left open, crossed, or strapped against the Type-C port role (USB-20).
- `[internals.NAME] project` or `schematic` links another board to a header part, one board per instance (NET-13).
- Linked boards: electrical checks run once on the boards joined, nets joined only through mated pins (NET-13).
- `[parts.REF] map`: a link's pins pair by number, reversed, or by a table (NET-13).
- `[parts.REF] mate = "usb-c"` or `"unkeyed"`: electrical checks also run with the plug flipped or turned round (NET-13).
- `[parts.REF] cable`: a flat cable's type, contact sides and board sides give a link's pin order (CONN-14).
- CONN-13 reports mated pins of linked boards whose supplies clash, in every orientation, and names a clash-free pairing.
- CONN-14 reports a flat cable whose pin order puts a supply on the wrong pin of the far board.
- Test schematics: a mirrored mezzanine header, an unkeyed fan header, a flipped Type-C plug, a same-side FFC (CONN-13, CONN-14).
- `[links.NAME]` places a board on a fixture's needles by position; each needle joins the pad under it (NET-13).
- TEST-8 to TEST-11: needle on no pad, near a pad's edge, sharing a pad, on a pad without a net (NET-13).
- Reports end with a needle table per position link: needle, pad, both nets, margin, state (NET-13).
- docs/part-internals.md explains position links: keys, placement, what the needle checks report (NET-13).
- Test schematics of two and three linked boards: pull-ups across the header, a short only the system has (NET-13).
- Findings on a linked board also point at the host connector or needle linking it, so KiCad marks them (NET-13).
- Part internals: an `Internals` symbol field or `[parts.REF]` gives connector and module pins their roles (CFG-11).
- `[internals.NAME]` in the project file: a pinout of your own (CFG-11).
- RAIL-18 sees an external regulator paralleled with a module's onboard regulator (CFG-11).
- LOGIC-7 reports a fan tach behind a connector with no pull-up, and counts a pull inside the mated part (CFG-11).
- DRV-14 checks inductive loads behind connectors, a fan's power pins, never its PWM input (CFG-11).
- 26 built-in pinouts and modules: fans, servo, USB, debug headers, Qwiic, Pmod, mikroBUS, Blue Pill, Pico, ESP32 DevKitC and more (CFG-11).
- `WIRE-18`: a wire carrying two different net names, such as `+12V` wired straight to `+12V_F1`.
- `DRAW-54`: a part farther than `distance_max` (100 mm) from every other part of its signal nets (NET-26).
- `DRAW-53`: a sheet whose parts reach their nets by labels more than by wires, over `share_max` (NET-26).
- `DRAW-52`: a part, or a few parts wired only to each other, joined to its sheet by labels alone (NET-26).
- `berc check` merges repeats in text and Markdown: three per check and severity, then one line; `--no-merge` shows all (RPT-28).
- LIB-31: a footprint whose SMD or through-hole attribute disagrees with its pads (thermal vias and shell pegs left out).
- `berc check` lists related subjects: a dim `related:` line, the Markdown subjects cell, SARIF `relatedLocations`; `--no-related` turns it off.
- `Finding::related`, `berc::Violation::related`: what a message names beyond the subjects, outside the fingerprint; I2C-4 relates its pull-downs.
- Book check pages generated by `erc_book` (`just book`): explanation, settings, test schematics and findings; I2C-7, DEC-4 and USB-1 so far.
- `Finding::to_text`: one finding as the text report writes it.
- A book built with Zensical from `docs/`: `just docs` serves it, `just docs-build` builds it strict.
- A logo: a check mark drawn as a schematic wire, light, dark and one-colour, from `assets/logo/logo.typ` (`just logo`).
- `grounds.enclosure` (`none`, `metal_ground`, `metal_chassis`): where GND-7 wants connector shields and case bonds.
- DRAW-32 note kind Ref: magenta box, `Ref:` prefix, or text starting `See N4`; the run notes where note colours came from.
- erc_kicad measures text in its face or `ImportOptions::default_font`, outline fonts as KiCad does (HarfBuzz).
- `drawing.font`: the font texts are measured in; unset, KiCad's own default font, live from eeschema through the C++ bridge.
- `drawing.note.colour.<kind>`: a note kind's box stroke colour (DRAW-32); unset, a legend box in the project gives it.
- `erc_checks::STYLE`: the 38 DRAW checks that judge only how the drawing looks; `berc::Violation::style` lets editors group them apart.
- `drawing.align.reach`: DRAW-36 compares nothing farther apart than this share of the page's longer side, half by default.
- Licence: MIT OR Apache-2.0, with LICENSE-MIT and LICENSE-APACHE; every crate inherits it.
- `Project::open_edited`: a design file opened with some files replaced by an editor's unsaved texts, in one import (TOOL-20).
- Crate `better_erc_cxx`: a cxx bridge for C++ hosts, `berc::check` returns the violations of an open schematic (TOOL-20).
- Messages write positions and lengths in mm, mil or in: `[report] units`, `berc check --units` (CFG-10).
- Short finding ids (`#2s5`) in every report, stable while the finding is; `--only '#2s5'` and `berc waive` take them (RPT-27).

### Changed

- `berc check`, `berc place-fields` and `berc fields sync` take the current directory when no project is given.
- DRV-14 and DRV-9 judge only switches on a load's current-carrying pins, not on a fan's PWM or tacho pin.
- IO-16 skips a divider whose pull-ups come from rails above the supply of every part reading the net.
- RAIL-5 and RAIL-1 count a diode from a rail with a voltage as a source of its cathode's net.
- The book's guide pages read top to bottom: an example first, reference tables last; waivers, KiCad tips, the app's footprint review and the importers get pages of their own.
- Book schematic pictures fall from 9.6 MB to 3.3 MB: repeats drawn once through `<use>`, overbars shown.
- BOM-3 takes the mount type from the board's pads: thermal vias and shell pegs no longer make a part THT.
- DRAW-40 leaves a power symbol lined up with a neighbour where it is: wire that lines it up is no detour.
- DRAW-40 skips a power stub's one bend into its symbol, and says bends, extra length and the redraw in words.
- `drawing.pin_lead` defaults to 1.27 mm (50 mil): DRAW-41 passes a 1.27 mm run out of a pin, DRAW-29 a 1.27 mm gap.
- BOM-1 pairs only values of one case size, power, voltage, tolerance and dielectric: parts one part could replace.
- IO-8, IO-15 and DBG-8 count switched pull-ups: fed from a controller pin or switched onto a rail by a transistor.
- GND-7 with `metal_chassis`: a chassis net bonded to signal grounds at more than one point is a finding.
- GND-7 judges shields against `grounds.enclosure`; a series part on a shield is a finding. USB-4 leaves that to GND-7.
- BOM-4 needs 4 resistors, a common array value and case, and parts within `spread_max` (10 mm) on the layout.
- DRAW-32: Information and parameter boxes default to grey rgb(110, 110, 110), which keeps 3:1 on the dark theme; b125's rgb(72, 72, 72) still counts.
- DRAW-34: a power symbol shares one margin with another or with a text, as two texts do.
- DRAW-41 lets a test point's tip touch a wire from any side; DRAW-7 flags a wire through a one-pin symbol's body.
- DRAW-35 checks only capacitors between a rail and ground; resistors, ferrites and diodes tied to power may lie horizontal.
- DRAW-32: a note's kind comes from its box colour or a `Kind:` prefix; Cost is a kind; cost lines and unbolded headings pass.
- `check_path`, `Project::open_with` and `Project::open_edited` take `OpenOptions`; `berc::check` takes settings (C++ bridge).
- `just install` installs better_erc and berc through binkeep (`deploy/binkeep.toml`), the launcher entry linked by binkeep: `tpm install` refuses once `binkeep adopt` took the stack.

### Fixed

- DRAW-47 names the count and limit for a long list item and says to shorten or split it.
- DRAW-36 pairs part bodies only at one rotation, half a turn apart counting as the same.
- DRAW-40 proposes a symbol per pin group only where the new symbols clear each other's text.
- TEST-1 skips pins with a no-connect flag: the flag is the decision the check asks for.
- DRAW-49 skips legend boxes (a box whose whole text is a note kind, `TODO`): they define DRAW-32 colours.
- A merged line counts the parts when its findings name more parts than findings: `3 more of the same (17 parts)`.
- `berc --help` shows the right about text for `fp` and `textconv`; they were swapped.
- 60 checks relate the parts, pins and nets their messages name; a test over the test schematics keeps it so.
- DRAW-40 counts a redraw's bends as it counts the drawing's, and says where the symbol moves.
- PIN-3, PIN-4, SHORT-7 and I2C-4 point at the pins their messages name.
- RAIL-19 points at the analog supply pins it names instead of their parts.
- Pulls count through a series part at most a fifth of the pull: IO-8 sees a pull-up behind a 1 kΩ resistor.
- DBG-8 counts a pull-up behind a small series part, and leaves nets with an I2C pin to I2C-1.
- A free text's box sits where KiCad draws it: 0.25 mm higher, more in an outline font; it was up to 1 mm low.
- Sub- and superscript text is measured at its smaller size.
- KiCad's configuration under `$KICAD_CONFIG_HOME` is read from its version directory (`10.0`), as KiCad does.
- DRAW-34: two texts share one margin, so labels on neighbouring 2.54 mm rows pass.
- Drawing checks see a sheet symbol's shown fields (name, file, own fields).
- DRAW-36: no move through text, symbols or sheets, none off a line already kept; names the side that can move.
- DRAW-34: no margin between a label and a wire of its own net, or around a text box's border.
- DRAW-36: parts of different sizes are compared only when wired to each other by a signal.
- Drawing findings key on item UUIDs, DRAW-36 also on its axis: no shared fingerprints; existing DRAW waivers break.
- DRAW-36 skips neighbouring rows that lining up would join, other label kinds, and rows across a part's side.
- DRAW-36 points at a wire's middle, not its end: KiCad marked the wire around the corner.
- DRAW-36 reports a near miss only when one side can be lined up: not when that would cross or touch another net, make a four-way junction, bend a wire at a label or power symbol, run wire over a pin or drag a wire off a part's pin.
- DRAW-36 gives one finding per item off a line, against all the items on it, not one per pair; it is a suggestion now, not a warning.

## [0.6.8] - 2026-11-27

### Added

- `LIB-30`: an `mx3:` Datasheet link that references an MPN field the symbol lacks, or misses one (LIB-30).
- `berc fix datasheet-links`: rewrites stale `mx3:` links and their lib_symbols copies; refuses while KiCad holds the files (TOOL-19).

## [0.6.7] - 2026-11-26

### Added

- `berc parts refresh` reads `MfgN` beside `MpnN`, asks the source by MPN and maker, records the part chosen (CFG-9).
- `BOM-21`: an MPN with several parts and no maker, or a maker without that part, names the makers (BOM-21).
- `BOM-22`: a maker field without the MPN field it belongs beside (BOM-22).

### Changed

- `BOM-12`, `LIB-6`, `RATE-*` and `BOM-20` read the part of the maker named beside an MPN (CFG-9).

## [0.6.6] - 2026-11-26

### Added

- Footprint review: an `mx3:${Mpn1}` Datasheet field searches the library for the part numbers it names (VIEW-39).
- `berc fp todo` shows an `mx3:` Datasheet link with the symbol's fields filled in (TOOL-17).

## [0.6.5] - 2026-11-26

### Fixed

- `berc probe-access`: access through a net tie counts as direct, marked `tied`, not as series (TOOL-16).

## [0.6.4] - 2026-11-26

### Added

- `berc probe-access` counts passives from 0402 and leads from 0.65 mm pitch as `part_pad` access (TOOL-16).
- `berc probe-access --passive-size-min` and `--part-pitch-min`; pads under a part's body never count (TOOL-16).

### Changed

- Review tab: datasheets by MPN come from mx3's `by_mpn`, each with how it was found (VIEW-26).
- The library catalog and a datasheet's path come from mx3_api_lab's client, not `tpm lib` (TOOL-11).
- `library_fetch`'s default command is `mx3 lib fetch --mpn` (VIEW-26).
- `berc probe-access` lists a net's counted pads first, test points before connectors before part pads (TOOL-16).

## [0.6.3] - 2026-11-26

### Added

- `berc probe-access`: per net and board side, the test point and connector pads a probe reaches, and its vias (TOOL-16).
- `berc probe-access`: USB, HDMI, RJ45, card, FPC and coax connectors never count; others need a 1.27 mm pitch (TOOL-16).

## [0.6.2] - 2026-11-26

### Added

- `berc diff --pnp --exclude-dnp` and `--exclude-from-bom` leave those board footprints out as the PnP file was; counts in summary and JSON (TOOL-15).

## [0.6.1] - 2026-11-26

### Added

- Review tab: right click on the 3D model adds a projection; several at once, placed by drag, saved (VIEW-38).
- `LIB-29` (check): a placed symbol carrying a `ki_` field (`ki_fp_filters`, `ki_keywords`), which breaks KiCad's schematic parity (LIB-29).
- Review tab: a double click brings the footprint's origin to the pointer, a double right click the 3D model's (VIEW-32).
- `erc_model::fphash::differences` names the settings and items two copies of a footprint differ in (TOOL-8).
- Cargo feature `mx3`: `berc parts refresh` and `berc fp accept` use the mx3 part store without `--from` (CFG-9).

### Changed

- Review tab: T, mirror, arrows and the SpaceMouse act on what the pointer is (last) over; Q switch removed (VIEW-37).
- `berc fp` reviews and hashes the library footprint a board names; a differing board copy is its own finding (TOOL-8).
- `berc fp check` and `todo` name each board copy's differing settings and the board setup's margins once (TOOL-8).
- `berc parts refresh` and `berc fp accept` take `--symbols` and `--footprints`; lock pairs hold library hashes (TOOL-9).
- Review tab: a board row shows its library footprint with its own margins, naming board copy overrides (VIEW-19).
- `just install` builds berc and the app with the `mx3` part source.
- `just jobs=N RECIPE` caps build jobs and test threads for that run.
- `DRAW-49`: a note headed `TODO`, `TBD` or `FIXME` with no placeholder in its body is reported once.
- `BOM-12`, `TOOL-14`: `Voltage` and `Power` may round the lowest rating at their written precision.
- `BOM-12`, `TOOL-14`: setting `drawing.fields.rating_rounding_max` (default 1 %) bounds that rounding.
- `TOOL-14`: `fields sync` writes powers below 1 W in whole mW where the limit allows (`63mW`).

### Fixed

- `LOGIC-7`, `IO-8`, `DBG-8`: an MCU open-drain pin reaching no logic input (switched resistor, header) is not reported.
- `I2C-4`: pull-ups to an MCU push-pull GPIO on lines with strap pull-downs are info, not an error.
- A rail fed through a series resistor and held by a zener to ground is sourced (RAIL-5, RAIL-1).
- A divider into an MCU pin whose chosen alternate is an ADC input is a sense divider (IO-16).
- Sense, set-point and discharge nets (`VIO_S`, `VIO_SP`, `VIO_DISCH`) are signals, not rails (SHORT-6); filter pins need no LED (DBG-4).
- `BOM-12`, `RATE-2`: a `Power`, `Preq_min` or `Pworking` field written `1/4W` was read as 1 W.
- `CLK-5`, `DBG-7`: no finding on STM32G0B1 NRST and open USB2514B PRTPWR/BC_EN, which have internal pulls.
- `BOM-9`: a part excluded from the BOM (documentation link, value `~`) needs no value.
- `IO-15`: an open-drain flag pin with a no-connect flag is left open on purpose, not reported.
- `IO-16`: a divider from a higher rail with a clamp diode to a lower rail is a sense divider, not reported.
- `IO-11`: a P-channel gate pulled to a rail at or above every rail its source reaches is off.

- `berc fp todo` text and the review tab list one row per footprint hash, families and MPNs under it (TOOL-8).
- Review tab: a footprint's row shows how its parts differ; Accept ticks the MPNs the datasheet names (TOOL-11).

### Fixed

- Footprint review: a part picked while its datasheet loads keeps its footprint on the page, not off it (VIEW-19).

## [0.6.0] - 2026-11-25

### Added

- Catalogue: `DRAW-48` to `DRAW-51`, block notes, placeholders, note references and block names on a sheet (NET-26).
- `DRAW-48`: a block (parts sharing a `Block` field) with no note on its sheet (NET-26).
- `DRAW-49`: placeholders left in notes, texts and fields; `BOM-5` also reads `TBC` and `FIXME` (NET-26).
- `DRAW-50`: `See N12` references to notes missing from the `drawing.notes` file, a new path setting (NET-26).
- `DRAW-51`: a block named DC-DC holding an LDO and no inductor, or named LDO holding an inductor (NET-26).
- Project file `[drawing] notes` names the notes file `DRAW-50` reads, as `--set drawing.notes` does (CFG-2).

### Fixed

- `berc explain` and `berc checks list` read info lines of the catalogue (`DRAW-12` was missing) (NET-26).

## [0.5.0] - 2026-11-25

### Added

- `berc fields sync`: Voltage, Power, Dielectric, Package of resistors and capacitors written from `parts.lock.toml` as the worst over each part's MPNs (TOOL-14).
- Part sources record footprint reviews (`Source::accept`); a file source judges coverage by MPN and family itself (TOOL-8).
- `parts.lock.toml` reviews keep the page scale and the footprint's placement on it (TOOL-8).
- `RATE-1`, `RATE-2`, `RATE-9`, `RATE-15`: each MPN's rating against derated working stress, or `Vreq_min`, `Preq_min` (CFG-9).
- `BOM-12`, `LIB-6`: each MPN against value, tolerance, footprint; Voltage, Power, Dielectric, Package must equal the worst MPN (CFG-9).
- `berc parts refresh`: writes `parts.lock.toml` from a part source (`--from FILE`); `--check` for CI (CFG-9).
- `BOM-20`: an MPN of a fitted part missing from `parts.lock.toml`; project file `[parts] lock` names the file (CFG-9).
- `berc waive`: appends a `[[waiver]]` for a finding, with its input hash, to the project file (CFG-2).
- Project file `<name>.berc.toml` (fallback `berc.toml`): net voltages and ranges, derating factors, check settings, waivers (CFG-2).
- `berc place-fields`: `drawing.fields.hide_defaults=always` hides every rating at its default, not only those in the way (TOOL-13).
- `berc place-fields`: hides only ratings at the project's `DEFAULT_*` text variables (R package, power; C package, dielectric, voltage) (TOOL-13).
- `DRAW-34`: `drawing.clearance.spacing` tight (default) holds parts packed at grid pitch to a 0.127 mm margin; sparse as before (NET-26).
- `berc place-fields`: horizontal two-pin parts take a centred column above first, test points right; packed needs a body across (TOOL-13).
- `berc place-fields`: one field style from `drawing.fields.*` settings, 2 mm line pitch; off-style columns placed again (TOOL-13).
- `berc place-fields`: columns sit next to the body on 0.25 mm steps; far fields are pulled back (TOOL-13).
- `berc place-fields`: rating fields on a power symbol hidden in place; field text never turned; leftovers named per check (TOOL-13).
- `berc place-fields`: a packed two-pin part gets Reference and Value at its ends, its other fields hidden (TOOL-13).
- `berc place-fields`: moves symbol fields that overlap something into a column beside the body, dry run or `--write` (TOOL-13).

### Changed

- `berc fp check`/`todo`/`accept` and the app's Accept use (footprint hash, MPN) pairs and the part source; `Footprint_Review` removed, not migrated (TOOL-8).
- `DRAW-9`, `DRAW-34`: a text box counts against wires by its text only; its border may cross them (NET-26).
- `DRAW-7`, `DRAW-9`, `DRAW-34`: a wire ending on a sheet's pin is not near or over that sheet's box (NET-26).
- `DRAW-7`, `DRAW-9`, `DRAW-34`: a symbol body counts by its drawn shapes on their stroke centrelines, not one box (NET-26).
- `DRAW-9`, `DRAW-34`: a text box wholly around an item counts by its text; its border only where it crosses.
- Docs name the Portwright repo `portwright` (was `typec_dongle`, renamed).

### Fixed

- `berc place-fields`: a column slid off the middle of its part is centred again where that is clear (TOOL-13).
- `berc place-fields --write` with nothing to move says so instead of "Dry run" (TOOL-13).

## [0.4.62] - 2026-11-14

### Added

- The menu bar starts with the shared brand strip: the app icon, the "Better ERC" wordmark and the version badge, which opens the app menu (about, build, *Reset storage to defaults…*) (APP-7, vhrd_egui THM-19).

## [0.4.61] - 2026-11-14

### Fixed

- Footprint review: the SpaceMouse turns the 3D model the way the puck moves after a calibration. Rocking the puck right turns the model clockwise on the screen and twisting it clockwise spins the model about the screen's vertical, its right side coming towards you; before, these two were swapped. The model now takes vhrd_egui's `ve_view3d::nav_turn`, the same turn as every 3D view (vhrd_egui SPM-9). A `~/.config/spacemouse.toml` calibrated with all six motions before needs a new calibration (*Calibrate…*), or its last two `[[axes]]` blocks swapped.

## [0.4.60] - 2026-11-14

### Added

- Footprint review: the footprint's centre snaps to the drawing's lines while it moves (a drag, the arrows, the SpaceMouse): a line's end, two lines crossing, else onto a line, as near as a ruler end snaps, the target shown as the ruler's. A run of arrow presses or a drag pulls it off again once out of reach. On by default; `.` (`centre_snap` key) and *Centre snap* in the mode bar switch it, `centre_snap` in the settings is how it starts, Alt held frees a move. The centre cross is bigger: thin arms along the footprint's own X and Y, 40 screen points each way (`centre_cross_px`, a setting) (VIEW-35).
- Footprint review: the SpaceMouse carries what a mouse drag holds. While a drag holds the footprint, a silhouette view or the 3D model, the puck (and the wheel) pan and zoom the page under it and the held thing stays under the pointer at the same spot of it, at the page's scale; letting go drops it there. While held the puck pans the page whatever it is switched to (VIEW-34).

### Fixed

- Footprint review: the "3D model · side" name over the page sits just over the model's top left corner on screen, following its place, turn and zoom; it was over the corner of the larger picture the model is drawn in, far from the model in perspective. A silhouette view's name goes over the top left corner of its box on screen too (VIEW-36).

## [0.4.59] - 2026-11-14

### Added

- The app in the desktop's launcher: `just install` puts its `.desktop` file and icon in place and updates the desktop database (`just launcher` alone does only that); the window's app id is `better_erc`, so the launcher and the dock know it (APP-6).
- The app's colours follow the desktop theme (omarchy's accent, background and text), and change when it switches; the menu bar's *Colours* menu picks the desktop theme, the vhrd brand or a fixed accent, saved in the settings file as `colors` (APP-5).

### Changed

- vhrd_egui 0.33.3 (ve_spacemouse, ve_theme, ve_view3d): the SpaceMouse pie shows every name in full and its ring grows when names need the room (SPM-7); ve_theme follows the desktop theme (THM-18).

### Fixed

- Footprint review: the SpaceMouse drives one thing. On the page its slide pans the view and a twist no longer turns the 3D model with it; switched to a thing (`Tab`), it moves what is under the pointer, else what `Q` picks, and turns the 3D model only when that is what it drives; the page stays (VIEW-33).

## [0.4.58] - 2026-11-14

### Fixed

- Footprint review: each datasheet of a symbol keeps its own view. The page, zoom, scale, footprint and model placements, X-ray, perspective, ruler and review note are kept per symbol and datasheet. Opening another datasheet (from the Datasheets by MPN table or by hand) keeps the view left, and opening it again finds it as it was. A datasheet never opened before gets its review line's view, else a fresh fit; before, it took the last datasheet's placement. Work not accepted yet survives switching and is saved with the tab. A review line changed since the view was left (accepted elsewhere, `berc fp accept`) wins over the kept view (`TOOL-11`).
- Footprint review: Accept on one datasheet no longer takes MPNs off another datasheet's review line by itself. An MPN in the PDF's text is ticked only when no other datasheet's line names it; the question says which datasheet has it, and ticking it by hand still moves it (`TOOL-11`).
- `berc fp accept` and the app's Accept: a line for the whole symbol (no MPNs) no longer replaces another datasheet's whole-symbol line; each datasheet keeps its own. A line without a source (a hash given by hand) is still replaced (`TOOL-11`).
- Footprint review: a datasheet the document library's index does not list yet (fetched since the index was read) is identified by what the MPN lookup said of that file, so its review line names it (`pdf=`, `doc=`) and its view is restored (`VIEW-26`).

## [0.4.57] - 2026-11-14

### Added

- Footprint review: the 3D view's camera is orthographic or perspective, with the field of view as a setting (`view_3d_projection`, `fov_deg`). The 3D model section has the switch and the field of view, and the view's own right-click menu changes the same values; changing them keeps the model's size at the middle of the view. Needs vhrd_egui's `ve_view3d` with V3D-5 (`VIEW-32`).
- Footprint review: the 3D model over the page can be seen in perspective, for looking at depth (Perspective in the mode bar and in the Model views section, the field of view shared with the 3D view). The switch and the model's label say that the page's mm scale then holds at the board plane only, and Measure footprint has no model corner to snap to while it is on (`VIEW-32`).

## [0.4.56] - 2026-11-13

### Added

- Footprint review: the model onto the footprint as KiCad places it, by a key (`Home`, a setting) and a button (On footprint, in the mode bar and the Model views section). The model goes to the footprint's origin with the footprint's turn, seen from the footprint's side: from the top, or from below for a footprint in bottom view. The model entry's offset, scale and rotation are already in the model. In Silhouettes that side's view is shown and picked; in 3D the shaded model turns onto that side (`VIEW-32`).
- Footprint review: in Move a press drags what is under it: the footprint, a silhouette view or the 3D model; the empty page pans. Where two overlap, the one the moves switch (`Q`) picks wins, else the topmost. Hovering outlines what a press would pick, and the mode bar names it. The keys, turn, mirror and the SpaceMouse still move what the switch picks. Before, a press anywhere moved what the switch picked (`VIEW-32`).
- Footprint review: a hidden footprint or model is never dragged. While the one the moves switch picks is hidden, the keys, turn, mirror and the puck move the one shown, the switch shows that with the other disabled and why, and the choice comes back when it is shown again. Ctrl+drag turns only a shown 3D model (`VIEW-32`).
- Footprint review: the 3D model and its silhouettes have an opacity of their own, apart from the footprint's. The View section shows Footprint opacity and Model opacity one under the other (the Model views section has the same Model opacity), and `model_opacity` (a setting, 0.7) is where the model starts. Before, the model started at the footprint's opacity and its slider sat only in the Model views section (`VIEW-32`).

### Fixed

- Footprint review: Move no longer only turns the 3D model after the window lost its focus while the SpaceMouse's puck was turned. spacenavd sends to the focused window only, so the hand let go elsewhere and the app kept the last deflection, turning the model on and on. The puck now counts as at rest from a lost focus until it reports again. Ctrl is read once per frame, and while it makes a drag turn the model, a line on the canvas says so (`VIEW-32`).

## [0.4.55] - 2026-11-13

### Added

- Footprint review: files changed on disk are read again. Before, the tab kept what it had read: an edited footprint, symbol, board, 3D model or datasheet stayed old until the app restarted. The tab now watches every file it shows (the board and its schematics, the library tables, the symbol libraries, the footprint files, the STEP models, the datasheet). A change is read again by itself once the file stays quiet for 300 ms, and picking a symbol looks at the files first. The view stays as it was (page, scale, placement, the 3D camera, the list's filter), and the review status follows the file (a changed footprint shows its review stale). What Accept writes itself reloads nothing (`VIEW-31`).
- Footprint review: a Reload button and key (`F5`, a setting) read everything again from disk, and a line beside it says what was read again and when (`VIEW-31`).
- `berc fp todo` and `berc fp check --lib` name the files their list was made from (`files` in the JSON): the project's own files, the library tables looked at (the project's and the global one, there or not, and nested ones), the symbol libraries and the footprint files read or looked for in vain. When one of them changes the list is out of date. The footprint review watches them (`VIEW-31`).
- `berc fp todo` names the footprint a board places in place of the symbol's own on the row itself (`placed`), with its library file and review hash now (`placed_file`, `placed_hash`), or why its library has none (`placed_note`). Before, only the `overridden` list held it, under the symbol's own `footprint` (`VIEW-31`).

### Changed

- better_erc_app depends on `notify` 8 (default features off: inotify on Linux, no C library; `inotify-sys` only declares the kernel's calls) to watch the review's files, and on `jiff` (already in the tree through env_logger) with `tz-system` for the local time of the reload line (`VIEW-31`).

### Fixed

- Footprint review: a footprint the board places in place of the symbol's own (an override) is reviewed from its library file, the review hash being the library footprint's. Before, the tab read the board's copy, so a footprint edited in the footprint editor stayed old until KiCad's Update PCB from Library, even after a restart. A board copy that differs from the library is named in the note ("update the board from the library"); the board's copy is reviewed only where no library table has the footprint (`VIEW-31`).

## [0.4.54] - 2026-11-13

### Added

- Footprint review: the overlays hidden for a moment to see the drawing. `H` hides or shows the footprint, `J` the model over the page, and holding `Space` shows the page alone until it is let go (all three keys are settings). Their places are kept; the mode bar shows each switch with its key and the help line names them (`VIEW-28`).
- Footprint review: Measure across (`Y`), a ruler from the footprint to the drawing. Each end snaps to the nearer of the footprint's features (pad centres and side middles, model corners) and the drawing's lines; Ctrl takes the other when both are near. Each end shows what it snapped to, and the note names both (`M1 = 1.118 mm (pad centre to line end)`) (`VIEW-29`).
- Footprint review: X-ray (`U`) shows the 3D model see-through, in the 3D view and over the page: the faces fade and the model's own edges behind them are drawn too, thin or dashed (a setting). It sits in the mode bar, the Model views section and the 3D view's right-click menu (`VIEW-30`).

### Changed

- better_erc_app builds on vhrd_egui 0.33.1 (ve_view3d's X-ray, V3D-4) (`VIEW-30`).
- Footprint review: the mode bar keeps the room of its "back to Move" hint in every mode, so the canvas no longer jumps when switching modes makes the bar wrap (`VIEW-29`).
- Footprint review: a measurement goes into the review note only on request. A `+ note` button beside the measuring ruler's label on the canvas, beside the 3D view's measurement, and in the Measure section adds it as `M1 = … mm`; nothing is added by itself any more, and the numbers follow what was added. Moving a ruler's end after adding it makes a new measurement instead of changing the old one in the note (`VIEW-21`).

## [0.4.53] - 2026-11-13

### Added

- Footprint review: the shaded 3D model over the datasheet page at the drawing's scale (`VIEW-27`). A switch picks Silhouettes (the six views) or 3D (`L`), another what moves, the footprint or the model (`Q`); both sit in the mode bar and the Model views section, with pie slots. In 3D the SpaceMouse's tilt, roll and twist or Ctrl+drag turn the model, and letting go lands it on the nearest of the 24 sides, eased (the `model_snap` setting; Alt keeps the free angle); `K` turns it to the next side. It mixes into the page in every blend mode, and Measure footprint snaps to its outline's corners while it sits on a side.

### Changed

- Footprint review: `K` no longer cycles the footprint and then each view; it picks the next view (Silhouettes) or turns the 3D model to the next side, and `Q` switches between moving the footprint and the model (`VIEW-27`). The mode bar wraps when it is wider than the window.
- better_erc_app builds on vhrd_egui 0.33.0 (ve_view3d's snap to a side and offscreen render, ve_spacemouse's save buttons) (`VIEW-27`).
- Footprint review: the SpaceMouse panel saves with *Save to ~/.config* or *Save locally*, shows what is not saved and asks before the window closes with a changed mapping; the calibrate step asks for all six motions (ve_spacemouse SPM-6, `VIEW-27`).

## [0.4.52] - 2026-11-13

### Added

- `VIEW-26`: the footprint review's Datasheet section has a table, Datasheets by MPN: each `Mpn` field of the symbol, the library document that covers it, and its review state from the review lines (reviewed, reviewed elsewhere, stale, not yet). A click opens the document with its review line's view, else the page search runs. An MPN without a document says why, with a Fetch button. New settings: `library_mpn` (default `tpm lib mpn --json`, the MPNs appended; it prints `{"mpn", "path", "hash", "doc", "rev", "why"}` per document) and `library_fetch` (default `tpm lib fetch --mpn`). tpm has no `lib mpn` yet (ops#13nov-1420): until it does, the table says the command failed. Usage signals `app fp-review mpn datasheet` and `app fp-review mpn fetch`.

## [0.4.51] - 2026-11-13

### Added

- `VIEW-24`: the footprint review draws the 3D model's top, bottom, front, back, left and right views over the
  datasheet page at the drawing's scale: each the model's silhouette filled, outlined and with the edges seen from
  that side, to hold against the package drawing. The model view key (`K`) cycles what moves, the footprint or one
  of the views; the mouse in Move, the arrows, turn, mirror, blink, the puck and the Placement section act on it, and
  each view keeps its own place. A Model views section in the side panel shows and hides them and sets their blend
  mode, opacity and blink; Measure footprint (`G`) snaps to their corners. New settings: `keys.model_view`,
  `colors.model`, `colors.model_edges`. New dependency `i_overlay` (pure Rust, 4 small crates) for the silhouettes.

## [0.4.50] - 2026-11-13

### Added

- `VIEW-23`: the footprint review shows the footprint's 3D model. The 3D key (`3`) swaps the canvas between the page
  and the model, placed as KiCad places it on a board with the pads' copper; it is read on a worker thread, and the
  view says in words what is missing or failed. A new mode, Measure model (`O`), measures between two picked faces
  or edges on the STEP file's exact surfaces and curves: plane to plane, angle, pin pitch (axis to axis), height of
  an axis or a point over a plane, diameter, edge length. Each measurement goes into the review note as `M3 = 1.270
  mm (pitch, axis to axis)`. The side panel has a 3D model section; the pie has slots for both keys.
  `better_erc::fp::model` gains `project_dir`, `front_pad_copper` and `for_view`.

## [0.4.49] - 2026-11-13

### Changed

- `VIEW-25`: the footprint review's side panel is rebuilt on vhrd_egui's property-panel widgets. Accept and Next to
  review sit in a bar that stays in sight; the controls are in sections that fold and say on their header what they
  hold: Symbol and footprint, Datasheet and page, View, Ruler and scale, Measure, Placement, Review, Notes,
  SpaceMouse, Settings. New on the way: the footprint's position in mm as X and Y fields, a Measure section that
  starts a measuring ruler and shows its length and dX, dY, a Notes section with the notes file and the last note.
  Accept's button now reads just "Accept" (its tooltip says the rest), Next's "Next to review".
- `APP-4`: the whole app takes the vhrd look (IBM Plex fonts, the brand's dark and light styles); the tab list keeps
  each name on one line, and a loaded design's Close button comes before its path, so a long path no longer hides it.

## [0.4.48] - 2026-11-13

### Fixed

- erc_kicad: a footprint stating the same property twice (b153a_typec_serial U701 has `ki_fp_filters` twice) is one field with both facts, so the dump reads back equal to the model.

## [0.4.47] - 2026-11-13

### Fixed

- The writer's extended-set tests pass on kicad-library again. The round trip no longer demands every `ki_` property after the own ones in a hand-edited symbol (`ki_keywords` before `Mpn1`): KiCad 10 itself writes them last, the writer inserts after the last own property, and an existing earlier `ki_` stays. The KiCad oracle skips symdir files with a derived (`extends`) symbol, which KiCad cannot load without its parent.

## [0.4.46] - 2026-11-13

### Added

- `TOOL-12`: `berc fp model PROJECT|LIBRARY|FILE [NAME...]` reads each footprint's 3D models and measures them
  against the footprint: the file found as KiCad finds it, its unit, parts and faces, the extents and the height
  above the board in KiCad's 3D frame of the footprint, the model's middle against the pads', how far it reaches out
  of the courtyard, and whether its leads land on the pads. Findings are the new catalogue checks `LIB-22` to `LIB-28`;
  `--details`, `--format json`, `--project DIR`. The library side is `better_erc::fp::model` (`placement` and
  `board_placement` are KiCad's model transform, tested against `kicad-cli pcb export step`), and `better_erc::step`
  re-exports `erc_step`, so berc now builds the truck tree too.
- `erc_step::write::cuboids`: a STEP file of boxes, for tests and fixtures that may not hold a vendor model.

### Changed

- The footprint review tab's outline module (pad copper, mask and paste, graphics) moved into the library as
  `better_erc::fp::outline`, with `pad_copper` for one pad's copper polygons; the app uses it from there.

### Fixed

- `IMP-20`: an assembly written with `MAPPED_ITEM`s and no `NEXT_ASSEMBLY_USAGE_OCCURRENCE` (Würth's inductor
  models) had every part twice, once where the assembly maps it and once as a product of its own; a product whose
  shape is only mapped into another is no root now. A freeform face meshed more than ten times its edges' box
  outside them (a vertex 1000 mm off on a spline extrusion) is dropped with a warning, as a plane, cylinder or cone
  face already was past its edges; the warning names the distance allowed.

## [0.4.45] - 2026-11-13

### Added

- `IMP-20`: new crate `erc_step`, a STEP reader. `read_file`, `read_bytes` (on a worker thread with a time limit)
  and `read_str` give a `Model`: the length unit, the parts (a solid placed by the assembly tree, once per use, with
  its name, transform and colour), their faces (triangles in mm, the exact `SurfaceKind`, the colour) and edges
  (polyline, `CurveKind`, the faces they join), and `Warning`s with the STEP entity of every face, edge or entity
  not read as it should be. `measure` has the measurements on planes, axes, circles and edges. Built on truck from
  the vhrdtech fork, whose truck-geotrait caps the parameter division that never ends on some real files; pure
  Rust, no C build step. `cargo run -p erc_step --example step_info FILE...` prints what a file reads as.

## [0.4.44] - 2026-11-13

### Changed

- Footprint review: the SpaceMouse's mapping is the one every app on ve_spacemouse shares, `spacemouse.toml`
  (`.config/spacemouse.toml` in the folder the app started in and its parents, then `~/.config/spacemouse.toml`,
  the nearest file winning per key), shown and saved by ve_spacemouse's settings panel: Calibrate…, the file each
  value comes from, Save to every folder or to this project. `[spacemouse]` in `config.toml` moves into
  `~/.config/spacemouse.toml` at the tab's first start, once, keeping the calibration; keys that file already has
  keep their values (`VIEW-20`). Needs vhrd_egui with SPM-5 (`cargo update -p ve_spacemouse`).

## [0.4.43] - 2026-11-13

### Added

- `IMP-21`: a footprint's `(model ...)` entries read in full (path, `offset`, `scale`, `rotate`, `hide`,
  `opacity`), in `.kicad_mod` and `.kicad_pcb` · `erc_model::layout::ModelEntry`. The path resolved against the
  same `${VAR}` chain as a library table (`IMP-18`'s `KicadVars`), a missing `.wrl` trying `.step` and `.stp`
  beside it, each result saying which variables resolved it or why it did not · `erc_kicad::model3d::resolve`.

## [0.4.42] - 2026-11-13

### Changed

- `ve_spacemouse` (better_erc_app) and `exact_units` (erc_levels) no longer pin a tag or a rev: both are plain
  `git = "..."` dependencies, so `cargo update` picks up the default branch's latest commit. `exact_units` moved
  forward to a commit where `Fixed::new` and `Point::from_raw` no longer accept a float (they now only compile for
  an integer storage, to keep a NaN out of a checked value); `erc_levels` now builds `Volts`/`Amperes`/`Farads`/
  `Ohms`/`DegC` with `try_new`/`try_from_raw` and propagates a NaN as an error, as it already did for other bad
  input.

## [0.4.41] - 2026-11-13

### Added

- `TOOL-11`: a footprint review records where it was made, in the symbol: one review line per datasheet, in
  `Footprint_Review`, `Footprint_Review2`, ..., the hash first, then the MPNs it covers, the document number and
  revision, the PDF by the document library's blake3, the page, scale and placement, who and when. `berc fp check`
  (board and `--lib`) and `berc fp todo` check every line's hash and that every `Mpn`/`MpnN` of the symbol is on a
  line: a new status `partial` names the MPNs not reviewed yet, `changed` names the stale lines, `--details` prints
  every line, the JSON has `reviews`. A value with the hash alone stays valid. `berc fp accept --mpn --doc --pdf
  --page --by` writes a datasheet's line among the others; the app's Accept asks which MPNs the datasheet covers
  (those in its text ticked), records the view, and opening a reviewed symbol opens the recorded PDF from the
  document library with that page, scale and placement, saying when a line is stale or its PDF is not found. New
  app settings `library_docs` (`tpm lib docs --json --all`) and `reviewer`.
- `IMP-19`: `erc_kicad::symlib::remove_property` and `property_names`.

### Changed

- `berc fp accept` and the app's Accept write the review line merged with the symbol's other lines rather than
  overwriting `Footprint_Review` with the hash: `AcceptRun` lists each property written with its new value
  (`Written::new`, `None` for one removed) and the symbol's lines (`Accepted::lines`). `fp::accept` and
  `fp::accept_library` take the review line's source (`fp::record::ReviewLine`).

## [0.4.40] - 2026-11-13

### Added

- `TOOL-10`: placed footprint overrides, shown rather than resolved silently. `berc fp check` and `berc fp todo`
  name a board footprint placed under a different `Lib:Name` than its symbol's own `Footprint` field (a library
  migration half done, or a deliberate per-instance override); a footprint placed with no library nickname at all
  is not an override. The app's Footprint review tab follows the board: it reviews the footprint actually placed
  when it differs, noted above the canvas. `berc fp accept --footprint LIB:NAME`, and the app's Accept
  confirmation (a checkbox offering the placed one), also set the library symbol's own `Footprint` to it, through
  `IMP-19`'s writer; refused for references of more than one symbol at once. A new catalogue check, `LIB-20`.
- `TOOL-10`: a setting lists the library nicknames a symbol and its footprint may be in, an exact name or a `*`
  prefix (`berc fp check --lib`/`berc fp todo --allow NICKNAME`, repeatable; the app's `[footprint_review]
  allowed_libraries`), default none (no rule); any other library named is reported. A new catalogue check,
  `LIB-21`.

## [0.4.39] - 2026-11-13

### Fixed

- Footprint review: the once-reviewed line (the `Footprint_Review` field, old value and new) was a row of the
  footprint's own grid, so its first appearance (and the full hash it carries) changed that grid's layout, taking
  the UI a few frames to settle instead of one; moved it below the grid, as a line of its own, so the grid's rows
  never change. Fixes a deterministic GUI test failure (`review_a_symbol_from_its_library`'s `run()` after Accept's
  Write exceeded `max_steps`).

## [0.4.38] - 2026-11-13

### Added

- `VIEW-22`: Footprint review, select the drawing and save it as DXF. Select (V) is the fifth mode, on the mode bar,
  in the help line and in the left pie ring: a click picks a piece the PDF draws (a line, polyline, arc or curve, or
  closed shape, kept with its curves; inside a filled shape counts) and again drops it, a drag selects what is wholly
  inside its box, Shift adds; the selection is drawn in cyan. Save DXF (W, the button under the mode bar, the
  pie's both-buttons ring) writes it beside the notes file as `<symbol>-p<page>-<n>.dxf`, in the footprint's mm
  through the scale and the footprint's placement, so KiCad's footprint editor imports it at 0, 0 over the pads, and
  appends ``DXF `name` `` to the note. The DXF is R12 ASCII written by the app (LINE, ARC, CIRCLE, POLYLINE, comment
  lines on where it came from); Béziers that follow a circle become arcs and circles, others polylines within
  `dxf_tolerance_mm` (0.005 by default). Save is disabled with the reason until something is selected, the scale is
  set on the page and a footprint is shown. New keys `select` and `save_dxf` in `[footprint_review.keys]`.

## [0.4.37] - 2026-11-12

### Added

- `VIEW-21`: Footprint review notes without leaving the tab. A note field sits above the canvas; Enter over the canvas
  (`[footprint_review.keys] note`) or the pie's Write a note gives it the keyboard. Enter in it, or Add, appends the
  note to a Markdown file, by default `footprint-review-notes.md` beside the project or library (`notes_file`). Each
  note has the symbol, the footprint, the datasheet and its page, the time and the text. The datasheet is named as the
  document library names it, by its document number and revision where known (`tpm d DS13560 rev6`, which survives a
  rename or a move), through a command (`library_name`, `tpm lib open --json` by default); without it, the file.
  Measurements from the measuring rulers go into the note as `M1 = 1.234 mm`.
- `VIEW-19`: Footprint review, four modes on a bar above the canvas: Move (`M`), Scale (`R`, the ruler that sets the
  scale, as before), Measure PDF (`E`) and Measure footprint (`G`). The mode on is highlighted on the bar and named
  first in the help line, and each mode is in the pie menu. Measure PDF lays the ruler on the drawing's lines. Measure
  footprint snaps its ends to the pads' centres and to the middles of the sides of rect and roundrect pads. A
  measurement goes into the review note as `M1 = 1.234 mm`; moving an end changes that value, a new ruler is `M2`. The
  measuring ruler shows dx and dy; the scale's ruler waits while measuring and is back in Move.

### Changed

- `VIEW-19`: Footprint review, the bottom view's key is `X`; `M` is Move now. A settings file saved with `mirror =
  "M"` takes `X` for it when read.

### Fixed

- better_erc_app tests: the footprint review's kittests no longer fail now and then under load with `Harness::run
  exceeded max_steps`. The PDF reader and the library search sent their reply, then woke the UI from their own thread;
  the frame could take the reply in before that wake landed, so the wake fell into a later frame and how many frames a
  step took hung on the thread's timing (2 of 10 suite runs on 0.4.36 under load,
  `library_search_opens_the_first_hit`). In the tests the threads now wake nothing and the UI asks for the next frame
  itself when it takes a reply in; the app keeps the threads' wakes.
- `VIEW-19`: Footprint review, the ruler could not be left: Esc ended the ruler step but kept the ruler tool, so the
  mouse no longer moved the footprint. Esc, `M` and a mode's own key again now go back to Move.
- `VIEW-19`: Footprint review, the S length box took no typing and kept the app busy while it was open
  (0.4.33-0.4.36). It asked for the keyboard on every frame, and in egui each such request interrupts the input
  method: on Wayland egui-winit switched the input method off and on every frame, which lost what was typed and woke
  the next frame. The box now takes the keyboard once. The kittest of 0.4.33 typed through plain text events, which no
  input method touches; the new test types through input method events and fails when a frame interrupts them.

## [0.4.36] - 2026-11-12

### Changed

- `berc textconv` (`TOOL-3`): a `.kicad_sch`'s `lib_symbols` now print each library symbol's fields (`Datasheet`,
  `Footprint`, `Footprint_Review`, ...) as readable `Name=value` lines instead of folding them into the symbol's
  opaque hash, which now covers only its pins, graphics and sub-symbols. Accepting a footprint review (`berc fp
  accept`, `TOOL-9`) writes `Footprint_Review` into the schematic's copy of the library symbol, so this is the
  change that turns that accept into a one-line, readable diff instead of a changed hash taken on faith.

## [0.4.35] - 2026-11-12

### Added

- `VIEW-20`: Footprint review on a SpaceMouse, through spacenavd (vhrd_egui's `ve_spacemouse`, pure Rust): the puck
  pans the page in screen points (the same speed at every zoom) and its push and pull zoom the view about the
  pointer; P (`[footprint_review.keys] puck`) switches it to move the footprint instead. A tap of the left button
  lays the ruler at the pointer, of the right one switches what the puck moves. Held, each button opens a pie menu
  of the canvas' actions (left: page and ruler, right: footprint, both: Accept and Next to review); every slot
  names its action and key, a disabled one says why; while Accept's question is open the taps write or cancel.
  The canvas' keys and the slots are one set of actions. New keys A (Accept) and N (Next to review). Calibrate…
  in the tab's SpaceMouse section measures the mapping; it is the app's, `[spacemouse]` in the settings file.

### Fixed

- Footprint review tests: the test tab ends each frame with the PDF reader done with what the frame asked. Its
  replies came in on the reader's thread, each a repaint, so under load a `Harness::run` after a zoom or a page
  change saw them arrive over more than its 4 steps (`ruler_snaps_to_the_drawing`, `library_search_opens_the_first_hit`,
  `review_a_symbol_from_its_library` failed about one run in four at 32 test threads).

## [0.4.34] - 2026-11-12

### Added

- `VIEW-19`: Footprint review tab, the ruler's ends snap to the drawing's own lines, read from the PDF's vector
  paths (stroked lines' centre lines and widths, thin filled rectangles as lines, other filled shapes' edges): a
  line's end or two lines crossing within `[footprint_review] line_snap_px` (10 screen pixels; 0: never), else onto
  the nearest line. On a level ruler each coordinate snaps on its own, so on a horizontal ruler an end takes the X
  of the extension line beside it. The target shows at the pointer before the end is placed; Alt held leaves the
  end free. The number the dimension prints between the ruler's ends, read from the page's glyphs (a number shown
  in pieces read as one word), is outlined and offered as a chip beside the ruler's length; D
  (`[footprint_review.keys] dimension`) or a click on it sets the scale, and S still asks for another number. Both
  named in the help line.

## [0.4.33] - 2026-11-12

### Added

- `VIEW-19`: Footprint review tab, the ruler snaps level: horizontal or vertical by the larger of its dx and dy (a
  new ruler from its first end), an end dragged goes where it is dragged and the other end follows on that axis.
  Shift held, or `[footprint_review] ruler_snap = false`, lets it go at any angle. Named in the help line.

### Changed

- `VIEW-19`: Footprint review tab, S (and Z a third time) asks the ruler's length in a box in the middle of the
  canvas, the number typed shown large in mm; Enter sets the scale, Esc leaves it. Before, the keyboard went to the
  side panel's length field.

### Removed

- `VIEW-19`: Footprint review tab, the colour presets and pickers; every colour is a setting
  (`[footprint_review.colors]`), whose `pads`, `back_pads` and `vias` are gone (copper, mask and paste colour
  both sides).

### Fixed

- `VIEW-19`: Footprint review tab, Accept's warning that KiCad may overwrite the change is per file, naming the
  lock file and its owner: only a held KiCad lock beside that file (`~NAME.EXT.lck`). A lock from this computer
  counts while a KiCad runs here (or while its `pid` lives, should a lock carry one); an empty lock is stale. A
  KiCad running with the file closed no longer warns.
- `VIEW-19`: Footprint review tab, the copper, mask and paste views show only what the board makes on that layer,
  each filled in its one colour: Copper the pads' copper, copper graphics and vias (red), Mask the mask openings
  only (pink), Paste the paste apertures only (gray). Before, the pads were drawn in every view and the mask and
  paste shapes were outlines over them. Holes and pad numbers stay over every view. Back pads follow the same
  views behind their checkbox; the Pads and Vias checkboxes are gone.

## [0.4.32] - 2026-11-12

### Added

- `VIEW-19`: Footprint review tab, the page can be shown inverted (white-ish on black), `I` to toggle (setting
  `keys.invert`); the default is a setting too (`[footprint_review] invert`).

### Changed

- `VIEW-19`: Footprint review tab, copper graphics, mask and paste are shown one at a time (a radio choice, `C`
  cycles through them), not independent toggles that stack; each keeps a fixed colour (copper red, mask pink,
  paste gray) in `[footprint_review.colors]`, with no picker in the tab (a datasheet page is white, so the
  colour says what is shown).

## [0.4.31] - 2026-11-12

### Added

- `VIEW-19`: `S` on the Footprint review canvas (setting `keys.scale`) goes back from a ruler end to the view, empties
  the ruler's length field, scrolls it into sight and gives it the keyboard; Enter sets the scale and the footprint
  is the one to move again. The ruler step by keys is F, R, R, Z, Z, S, the length, Enter.

### Changed

- `VIEW-19`: Accept in the Footprint review tab asks before it writes into the library symbol and the schematic's
  copies: a dialog shows its dry run, each file with the field and its old and new value; Enter writes, Esc writes
  nothing. It warns when KiCad may overwrite the change on its next save: a file with KiCad's lock file beside it
  (`~rev.kicad_sch.lck`), or a KiCad process running.

### Fixed

- `VIEW-19`: the Footprint review tab shows the mask openings and paste apertures it was asked to: they were drawn
  before the pads, and an opening the size of its pad (no margin) or inside it (an exposed pad's mask and paste
  windows) vanished under the pad's fill, as on U401 of b153a (TI RUK0020B). They are drawn over the pads now, at
  least 2 px wide, and take the open board's `pad_to_mask_clearance`, `pad_to_paste_clearance` and its ratio
  where neither the pad nor its footprint sets a margin. The test checks the rendered pixels on a land pattern of that shape, written by the test,
  opaque, where a line under its pad does not show; the old one only checked the list of shapes. A long footprint
  name no longer widens the side panel past its edge, which hid the Mask checkbox.

## [0.4.30] - 2026-11-12

### Added

- `VIEW-19`: keys for each step of the Footprint review canvas, each a setting (`[footprint_review.keys]`, egui
  key names) and named in a help line under the canvas and in the tooltips: `F` shows the page at the view's full
  width; `R` puts one ruler end at the pointer and `R` again the other (the coarse ruler); `Z` zooms in on the
  first end, where a click or a drag places it exactly, `Z` again on the other end, `Z` again back to the view
  with the length field taking the typed length; `Esc` ends the ruler step. Buttons for the same: Full width,
  Whole page, Zoom on an end. `ruler_zoom` sets how far `Z` zooms in (8× the view).
- `VIEW-19`: the Footprint review tab draws a package's vias as vias: a ring and its hole, of their own layer group
  (Vias, its own colour `colors.vias`), without the number they share with the exposed pad. KiCad has no vias in
  footprints; a package's vias are round plated pads with no number, a heatsink mark or the number of a surface
  pad, and are in the review hash as pads, as they always were: hashes already written stay valid, pinned by tests
  (`fp1` of the test footprints, and of a footprint without vias, byte for byte).

### Changed

- `VIEW-19`: the datasheets the library search finds sit in a panel of their own, each a coloured button (the open
  one marked), and for a part just picked the first one opens by itself; the page search then finds its land
  pattern page.
- `VIEW-19`: once the scale is set (Set scale, Enter in the length field, or the page's scale note), the tool is
  Move footprint again by itself. Turning the footprint by 90° is `T` now (it was `R`, which is the ruler's).

### Fixed

- `VIEW-19`: the Footprint review tab's Mask and Paste layers show each pad's mask opening and paste aperture (by
  the pad's margins, else the footprint's); before, they drew only mask and paste graphics, which most footprints
  have none of, so ticking them changed nothing.
- `VIEW-19`: picking another part while a datasheet is open opens the new part's datasheet, or closes the old one
  when the part has none (the library search may still find it); before, the last part's PDF stayed open.

## [0.4.29] - 2026-11-12

### Added

- `TOOL-9`: `better_erc::fp::accept_library` writes a review hash into a library symbol without a project, for a
  symbol picked from a library; `fp::SymbolEntry` (`berc fp check --lib`'s JSON) carries the symbol's `datasheet`,
  and `SymbolStatus::needs_review` is shared with `fp::todo`.

### Changed

- `VIEW-19`: the Footprint review tab starts from a library symbol, the thing a schematic places and that holds
  the hash. A board or project lists the library symbols its board uses (`fp::todo`, those to review first); a
  symbol library (`.kicad_sym`, `.kicad_symdir`, or a nickname from the `sym-lib-table`s) lists its symbols; each
  row with its status. A picked symbol brings its footprint (the library footprint its `Footprint` field names)
  and its datasheet (its `Datasheet` field); one without a footprint, or not found, is refused with the reason.
  Accept writes the hash into that symbol: the library symbol, and for a project's symbol the schematic's copies.
  Next to review steps through the symbols that need one. A `.kicad_mod` opened alone or a footprint from the
  board's footprint list is a preview with Accept disabled and the reason (no symbol to put the hash on). Every
  control stays: colours, blend modes, ruler, page search, layers. Kittest tests drive a symbol from a library the
  test writes to Accept writing the hash, a project's symbol to the library and schematic copies, and the preview.

## [0.4.28] - 2026-11-12

### Added

- `VIEW-19`: the Footprint review tab's Accept writes the review hash into the symbols when the footprint was picked
  from a board: the `Footprint_Review` field of the library symbol of every footprint placed with it, and of the
  schematic's copies (`better_erc::fp::accept`, `AcceptWhat::Reviewed`: the reviewed library footprint's hash, the
  board copies may still differ). The tab lists the files written, a library that was not found, or why nothing
  was written (a symbol placed with other footprints too); the hash is still copied. A kittest test picks a board's
  footprint, accepts it and runs `fp::check` on the result.
- `TOOL-9`: `berc fp accept PROJECT REF...` writes each board footprint's review hash into the `Footprint_Review`
  field of its schematic symbol's library symbol: the `.kicad_sym` (or the symbol's file in a `.kicad_symdir`)
  found through the project's or the global `sym-lib-table`, and every schematic sheet's `lib_symbols` copy, so
  `berc fp check` finds them ok. `--symbol LIB:NAME --hash HASH` writes a hash given by hand; `--dry-run` writes
  nothing; `--format json`. A symbol placed with more than one footprint (one hash can't hold for them all),
  footprints of one symbol that differ, a symbol that sets no footprint, a footprint without a symbol or a
  malformed hash are refused, and nothing is written when anything fails; each file is replaced through a
  temporary file beside it. Library side: `better_erc::fp::accept`,
  `erc_kicad::libtable::SymbolLibraries::symbol_file`, `erc_model::fphash::is_hash`.
- `IMP-19`: the first slice of the KiCad writer, formatting-preserving: `erc_kicad::edit` parses a file into a tree
  that knows where each expression is and writes only the byte ranges that change, so a file read and written
  unchanged is the same bytes and a change is one diff hunk. `erc_kicad::symlib::set_property` sets a symbol's
  property in a `.kicad_sym` (a whole library or one file of a `.kicad_symdir`) or in a schematic's `lib_symbols`
  copy: only the value token when the property is there, else a new hidden property after the symbol's own ones
  (before `ki_keywords` and `ki_fp_filters`) in the layout KiCad gives the file's version (KiCad 10's `show_name`,
  `do_not_autoplace` and `hide` on the property; KiCad 8 and 9's `hide` in the effects), indent and line breaks as
  the file has them. Files older than KiCad 8 are refused. Tested on synthetic files of each layout, with KiCad as
  the oracle where kicad-cli is installed (KiCad saving then our edit is our edit then KiCad saving;
  `BERC_WRITE_KICAD=8,9,10` adds versions through podman), and on every file of `~/git/kicad-library` and `~/git/hw`
  where they are there (`BERC_KICAD_LIBRARY_DIR`, `BERC_HW_DIR`; every symbol with `BERC_HW_FULL`).

## [0.4.27] - 2026-11-12

### Added

- `TOOL-8`: `berc fp todo [PROJECT]` lists the library symbols a board's footprints come from, once each with the
  references that use them, checked against their library footprint as `fp check --lib` checks a library: those to
  review first in review order (changed, other version, malformed, unreviewed; by symbol), then those that can't be
  reviewed until fixed (missing, refused), then ok and no footprint (counted, `--all` lists them). Text and JSON (every
  symbol with its footprint file, the hash to write and the `Datasheet` field), exit 1 when anything is left. In the
  library: `better_erc::fp::todo` returning `FpTodo`, whose `to_review()` is the review tab's steps.
- `TOOL-8`: `berc fp check` compares each board copy with its library footprint (the board's `Lib:Name`, else its
  symbol's `Footprint` field, through `--footprints` and the `fp-lib-table`) and reports a copy that differs, both
  hashes shown: the board was not updated from the library. It fails the run like a stale schematic copy; footprints
  that could not be compared are summed up once per reason. New JSON fields `library_footprint`,
  `library_footprint_hash`, `board_differs`, `footprint_note`.
- `berc fp check` and `fp todo` take `--symbols DIR` (symbol libraries searched before the `sym-lib-table`) and
  `--footprints DIR`, which no longer needs `--lib`; `fp todo` and `--symbols` are usage signals.

### Changed

- `better_erc::fp::check` takes a `LibrarySearch` (KiCad's configuration directory and libraries by path) instead of a
  closure making `SymbolLibraries`; `LibCheckOptions` holds one in place of `config` and `footprints`. New
  `erc_kicad::libtable::SymbolLibraries::add_first`.

## [0.4.26] - 2026-11-12

### Added

- `TOOL-8`: `berc fp check --lib LIB` checks every symbol of a symbol library against the review hash of the library
  footprint its `Footprint` field names, before any board uses it: ok, changed, unreviewed, missing (the footprint is
  not found, with the reason), refused (a hash on a symbol without a footprint), other version, malformed, and no
  footprint (listed last, not a failure). `LIB` is a `.kicad_sym`, a `.kicad_symdir`, a folder of them or a
  `sym-lib-table` nickname, repeatable; `--footprints DIR` adds `.pretty` libraries searched before the
  `fp-lib-table`. Text and JSON, exit 1 on anything but ok and no footprint; `--lib` completes the table's nicknames
  and paths, and `fp check --lib` and `--footprints` are usage signals. In the library:
  `better_erc::fp::check_libraries`, and `erc_kicad::libtable::SymbolLibrary` (one `.kicad_sym` or `.kicad_symdir`:
  its symbol names, a symbol's fields, also where a directory library's file is not named after its symbol),
  `SymbolLibraries::library`, `FootprintLibraries::add_first` and `erc_kicad::symlib::symbol_names`.

## [0.4.25] - 2026-11-12

### Added

- `TOOL-8`: `better_erc::fp::FootprintSource`, one way to get a footprint to review: a `.kicad_mod` file, a board
  copy (`BOARD.kicad_pcb` and a reference), or a library id (`Lib:Name`) through the project's and the global
  `fp-lib-table` (`erc_kicad::libtable`). `read` gives the footprint in its own frame, its review hash and its fields;
  `hash_file` (`berc fp hash`) goes through it. The usage record moved into `better_erc::usage`, so the app writes
  its steps into the same file as berc; `berc usage` counts them in an `app` column.
- `VIEW-19`: the app's Footprint review tab, no longer a placeholder: a library footprint drawn over its datasheet
  drawing. Open a `.kicad_mod`, or a board to pick a footprint from (reviewed from its library file through
  `fp-lib-table`, the board copy compared; else the board copy). The datasheet from the `Datasheet` field's file, a
  local library search command, or Open PDF; PDFs are read and drawn by hayro (pure Rust, no default features) on a
  thread of their own, and a page search goes to the land pattern page. The drawing's scale is set with a ruler
  along a dimension (or the page's `SCALE: 20X`); the footprint is moved, turned, mirrored, half see-through or
  blinking, layers shown or hidden. Accept copies the footprint's review hash for the symbol's `Footprint_Review`
  field and keeps the review; it says why while it can't be used. The app's settings file
  (`~/.config/better_erc/config.toml`, `[footprint_review]`): blink rate, opacity at first, page search words,
  finest drawing scale, font folders, library search command. A kittest test drives the review on a PDF it writes.
- `VIEW-19`: the footprint's colour (presets for the pads, a picker per layer group) and blend mode: normal,
  multiply, screen and difference, where white pads over white paper go black so an exact match goes dark. The
  modes are a wgpu pass (an egui paint callback) whose shader reads the page's pixel under the footprint; without
  the wgpu renderer they are disabled and say why. Defaults in `[footprint_review]`: `blend` and `colors`
  (`#rrggbb` per layer group). A kittest test reads the rendered pixels for each mode.

## [0.4.24] - 2026-11-12

### Added

- `IMP-18`: `erc_kicad::libtable`, the one reader of KiCad's library tables. Footprint libraries come in beside symbol libraries: `FootprintLibraries::footprint("Lib:Name")` reads `Name.kicad_mod` from the library's `.pretty` directory into a `LocalFootprint` (`IMP-17`), `names(nick)` lists a library, `tables().libraries()` lists the libraries KiCad would load. Both kinds read the project's table, then the global one, follow nested tables, skip disabled libraries, and fill `${KICAD9_FOOTPRINT_DIR}` and the like from an installed KiCad when nothing else sets them.

### Changed

- `TOOL-8`: `SymbolLibraries` moved from `better_erc::fp` to `erc_kicad::libtable` (still re-exported from `better_erc::fp`), and `SymbolLibraries::kicad_config_dir()` is now `libtable::kicad_config_dir()`. `fields` returns `Result<_, LibError>` instead of `LibraryLookup`; `berc fp check` reports the same notes. `erc_kicad::symlib` keeps only the reading of symbol fields; `read_lib_table` and `expand` moved to `libtable`.

## [0.4.23] - 2026-11-12

### Fixed

- `TOOL-8`: `berc fp check` reads KiCad 9+ directory symbol libraries (`sym-lib-table` entries whose `uri` is a
  `.kicad_symdir`, one `.kicad_sym` per symbol, named after it): a derived symbol's `extends` chain now follows
  into the directory's other files for its parent's fields. Before, every such library read as "can't read" and
  the check fell back to the schematic's copy.

## [0.4.22] - 2026-11-12

### Added

- `TOOL-8`: `berc fp check [PROJECT]` checks every footprint of a KiCad board against the review hash in the
  `Footprint_Review` field of its library symbol, read from the `.kicad_sym` through the project's or the global
  `sym-lib-table` (`erc_kicad::symlib`), else from the schematic's copy. Each footprint is ok, changed, unreviewed
  (with the hash to put there), refused (the symbol sets no footprint), no symbol, other version, malformed or
  board-only (no symbol and marked board-only in KiCad: listed last under its own heading, not a failure); a
  schematic copy whose hash differs from the library's is reported too. Text and JSON, exit 1 on anything but ok and
  board-only.
  README section "Footprint review".
- `berc usage`: every `berc` run appends its command and its feature flags to a local usage file
  (`$BERC_USAGE_FILE`, else `$XDG_STATE_HOME/berc/usage.tsv`); `berc usage` sums it per command, unused ones at 0.
  `BERC_USAGE=off` records nothing. Nothing is sent anywhere.
- `TOOL-8`: the footprint review hash (`erc_model::fphash`): `fp1:` and 16 hex digits over a canonical text of what a
  footprint review checks (pads, copper, mask, paste, courtyard and board-edge graphics, zones and keepouts,
  clearance and mask settings), the same for a library file and every board copy of it, unchanged by silk, texts,
  re-saves, reordering and placement. `berc fp hash FILE.kicad_mod` or `berc fp hash BOARD.kicad_pcb REF` prints it;
  `--canonical` adds the text, `--format json`; board references complete in the shell. `fphash::compare` tells a
  stored hash the same, changed, made by another version or malformed.
- `IMP-17`: `erc_kicad::footprint::read` reads a library footprint (`.kicad_mod`) into the footprint and pad types
  the board reader fills, in the footprint's own frame (`erc_model::LocalFootprint`). `Layout::local_footprint`
  brings a board footprint back to that frame: position and rotation undone, a footprint on the back flipped to the
  front with its layers, pad angles, chamfered corners, trapezoid deltas, drill offsets and custom pad primitives.
  Test: a board KiCad 10 saved with two test footprints placed twelve ways (`just footprint-fixture`); every copy
  equals its library file.
- The board reader keeps more of each footprint: its zones and keepouts (`Footprint::zones`), its clearance, mask,
  paste and thermal settings (`Footprint::settings`), and per pad the roundrect and chamfer ratios, chamfered corners,
  trapezoid delta, drill offset, custom pad anchor and clearance shape, clearance and thermal settings and a KiCad 9
  padstack (`Pad::details`). Before, footprint zones and these settings were skipped. The canonical dump carries them
  (`fp ... zone` lines, settings on the `fp` line, details on the `pad` line); the board golden dumps gain them.

## [0.4.21] - 2026-11-12

### Added

- `VIEW-19` Footprint review tab, empty for now: a place for the schematic-vs-layout footprint review this and
  the `fp-check` session's companion work in `erc_kicad`/`erc_model`/`berc` will fill in.

### Changed

- `better_erc_app` onto the vhrd_egui stack: `egui`/`eframe` 0.31 → 0.36 (wgpu renderer instead of glow),
  `egui_tiles` 0.12 → 0.17, `egui-phosphor` 0.9 → 0.14 (`APP-1`). `eframe::App::update` became `App::ui`
  (the given `Ui` has no panel/background, so the body wraps its panels in it instead of a `Context`);
  `egui::SidePanel`/`TopBottomPanel` merged into `egui::Panel::{left,top,...}`; `egui::menu::bar` became
  `egui::MenuBar::new().ui(...)`; `ui.close_menu()` became `ui.close()`;
  `egui_tiles::SimplificationOptions` gained `flatten_tabs_in_tabs`. The existing tabs (`VIEW-1..4`,
  `PcbDataImport`) needed no changes beyond that; none had to be dropped.

## [0.4.20] - 2026-11-07

### Added

- `LIB-19` (check): a hidden symbol pin that is not grouped with a visible pin of the same meaning. A pin hidden on the
  net of visible pins with other names (an N.C. pin under GND) or with no visible pin of its part on its net (a supply
  pin joined by name) is a warning; grounds and the pad grouped under one GND pin pass. The `strict` setting
  (`checks.LIB-19.strict = 1`) also reports grouped and hidden no-connect pins, as suggestions. Test schematic
  `lib-19_hidden_pins`.

### Changed

- `just netlists` keeps its picture markers (`test_schematics/generated_pictures_cache`) in git: a test picture is
  drawn again only when its schematic changes, not on a fresh clone or another PC, so a newer kicad-cli no longer
  rewrites every SVG.
- docs: internal references removed

### Fixed

- `erc_kicad::pcb::read` fills each footprint's `pads` with the ids of its own pads, in file order. It left the
  list empty, so a layout read on its own (without a schematic to link it to) had pads that named their footprint
  but footprints that listed no pads; the linked board was not affected (`IMP-14`).
- The differential test's golden dump of the `lib-19_hidden_pins` test schematic is committed: the `LIB-19` work
  added the schematic without it, so `just test` failed on a clean checkout.

## [0.4.19] - 2026-11-04

### Added

- `erc_levels`, the signal-level database (`NET-27`): `data/signal_levels.toml` with one table per logic family,
  bus or differential standard and supply variant, 134 of them from 74 documents (supply range, input and output levels with their test
  currents, input currents, hysteresis, differential levels, termination), each value with the document it was
  read from (in the technical library, by section, table and page) and `verified = true` only when read there;
  a typed loader (`Database::builtin`, limits as numbers or expressions of a supply like `0.7*VDD`), a validator
  run by the tests (known sources, min <= typ <= max at the supply corners, VIL < VIH, VOL < VOH, units per
  parameter), and `cargo run -p erc_levels --example validate -- FILE` to check a file before merging it.
  Values come out as `exact_units` types (`Volts`, `Amperes`, `MilliAmperes`, `Ohms`, `Farads`, `DegC`; `Dim`
  for a unit's dimension); `exact_units` is a git dependency (electrical and thermal units only, no further
  dependencies).
  Using it in the level checks is `DIAG-7`.

## [0.4.18] - 2026-11-04

### Changed

- README "Readable git diffs": no longer recommends `diff.kicad.cachetextconv`. `berc textconv` is fast enough
  (0.12 s on a 17 MB `.kicad_pcb`, 8 ms on the largest `.kicad_sch` of a real hardware repository) that caching it
  isn't worth the staleness: git's cache is per blob and per textconv command, and a `berc` upgrade keeps the same
  command, so old blobs keep showing their old cached text until the command changes or the notes ref is cleared.
  Kept a short note for anyone who turns `cachetextconv` on anyway: clear `refs/notes/textconv/kicad` after every
  upgrade that changes the output (`TOOL-3`).

## [0.4.17] - 2026-11-04

### Fixed

- `berc textconv` on a `.kicad_pro`: the fold-count comment (`# N settings at KiCad's default or empty, folded:
  ...`) no longer carries a number, so a newer KiCad writing a few more settings at their default doesn't show as
  a change by itself; `schematic.used_designators` (and other comma-joined settings KiCad rebuilds from a set,
  not a sequence) is sorted naturally before printing, so a plain re-save that only reordered it no longer shows
  as a change either (`TOOL-3`).

## [0.4.16] - 2026-11-03

### Fixed

- `erc_kicad`'s differential test (`test_schematics_equal_kicad`) golden dumps for the `DRAW-40`
  `power_text_clash` and `wire_through_label` test schematics, missing since they were added in d7033e3.

## [0.4.15] - 2026-10-31

### Changed

- `DRAW-12` (library orientation) softened to a hint: mirroring, or an upside-down IC, is fine when it reads
  better, such as a level shifter facing its line side at the connector; never a warning.

### Fixed

- `DRAW-40` candidates (a straight drop's new symbol, a direct path's wire) that would run through, or fall short
  of their margin to, anything else already drawn (`DRAW-7`, `DRAW-9`, `DRAW-34`), or place a new symbol as a near
  miss of another (`DRAW-36`), are dropped; a tie with no cheaper, clean candidate left reports nothing. Two test
  schematics (`draw-40_power_text_clash`, `draw-40_wire_through_label`) cover the real-board cases that found
  it.
- `NAME-13` accepts an adjustable rail named `+<name>_ADJ` (`+VIO_ADJ`) in place of a voltage it doesn't have.

## [0.4.14] - 2026-10-31

### Added

- Drawing geometry (`NET-26`): `Board::geometry` holds per sheet file the paper, title block, placed symbols with body box, pins (direction, length, name and number boxes) and fields, labels, wires, buses, junctions, free text, text boxes, tables, groups and graphics. Text boxes use KiCad's stroke font metrics and are compared with `kicad-cli sch export svg`. The dump does not carry the geometry (`Design::without_geometry`).
- Drawing style checks on the sheet geometry (`NET-26`): a per-sheet scene of boxes and wire ties (`erc_analysis::scene`), and the checks `DRAW-7`, `DRAW-9` (bare overlaps), `DRAW-34` (clearance margins), `DRAW-36` (near-miss alignment), `DRAW-28` (label on its stub), `DRAW-29` (pin on pin), `DRAW-30` (symbols per pin group), `DRAW-32` (free text and note kinds), `DRAW-35` (small parts vertical), `DRAW-40` (routing cost), `DRAW-41` (pin lead), `DRAW-43` (sentence capitals) and `NAME-13` (power net form). Findings name the pair of objects with their sheet positions. Thresholds and weights are settings; those shared by several checks are named `drawing.*`.
- `berc check --set NAME=VALUE` sets a threshold for a run (`drawing.clearance.part=2`, `DRAW-30.max_symbols_per_rail=2`); an unknown name is refused.
- Sections on a sheet, from their headings: `DRAW-44` (two sections closer than `drawing.section_gap`), `DRAW-45` (section headings just off a shared row or column), and `DRAW-36` now also names a section's ground symbols, supplies, input and output ports that form a ladder off their row or column. `DRAW-40` weighs bends and detours by net class (`drawing.route.k_power`, `.k_ground`, `.k_signal`) and looks at any bent power or ground tie, its candidates keep the pin lead and the symbol's row, stay off other nets' wires, and leave `PWR_FLAG` stubs out of the tie; `DRAW-41` also counts a tee right at the pin tip.
- `DRAW-46` (a leader into a small part: 45 degree last segment, aimed at the body centre, tip clear of the outline along its line) and `DRAW-47` (run-on sentences in note boxes), with test schematics.
- `DRAW-42` (touching items too close in colour, CIEDE2000 on each theme) with `berc check --theme THEME.json`, repeatable: KiCad colour themes come in by path, a new need `colour-theme` reports the check as not run without one. A label in its wire's net class colour is left out, since KiCad draws it that way. `DrawnSymbol::colour` holds the library stroke colour.

### Changed

- The sidecars of the test schematics compare `DRAW` findings on the `draw-*` schematics only: the others were written for their circuit, not drawn for style.

## [0.4.13] - 2026-10-31

### Changed

- Drawing guide round 2 (Roman, 31 Oct 2026): the obvious rules shortened to the rule, a one-line reason and their check, in `docs/drawing-guide.md` and `docs/checks/draw.md`; the longer treatment kept for the rules that are not obvious. New rules: power net names `+<voltage>_<source or group>` (`NAME-13`); labels lying on their wire, left side left-justified and right side right-justified (KiCad 10 takes the side from justify) (`DRAW-28`); no pin on pin (`DRAW-29`); one power symbol per rail per part (`DRAW-30`); sections with a bold heading and a parameter box (`DRAW-31`); notes only in boxes of six kinds (TODO, Information, Caution, Debug, Critical, Layout) with exact colours on the VHRD theme, fonts and sizes (`DRAW-32`); a leader from a note to its part (`DRAW-37`, `DRAW-38`); KiCad tables instead of text lumps (`DRAW-33`); clearance margins as named settings `drawing.clearance.part`, `.power`, `.text` (`DRAW-34`); small parts to a rail or ground vertical (`DRAW-35`); power symbols and parts aligned (`DRAW-36`); simulation-only parts drawn apart. From the 30 Oct tidy feedback: label columns clustered by x (`DRAW-10`), fill and centring measured without the note boxes (`DRAW-16`, `DRAW-17`), the box-based overlap measure (`DRAW-9`), field angles relative to the symbol (`DRAW-8`). `DRAW-27` (hand-set colour) is off by default. Then: the `vhrd_power` symbols (`GND`, the KiCad 10 local `PWR_LOCAL`) and the rail colours by net class (Ground green, Power orange for `+*`); simulation-only parts as `vhrd_sim:AMMETER`, out of the BOM but kept on the board for the XML netlist; SPICE directives as text boxes grouped by meaning with their explanation beside them; group headings at 1.905 mm; a bus for a group of related nets going to three or more places, with the hint `DRAW-39` and its settings `drawing.bus_hint.places` and `.members`; routing as a weighed compromise, a cost per grid step, bend, crossing (more near a pin or junction), extra symbol and detour with named weights `drawing.route.*`, scored by `DRAW-40`, and one power symbol per pin group rather than per part (`DRAW-30`); a straight lead of one major grid step out of a pin and into a power symbol (`DRAW-41`, `drawing.pin_lead`); alignment as a near-miss rule, exact within a neighbourhood or clearly apart (`DRAW-36`, now a warning, `drawing.align.window` and `.snap`); touching items told apart by colour, a CIEDE2000 minimum on both themes, with our pin, ground and power colours (`DRAW-42`, `drawing.colour.pair_min`); sentences start with a capital letter (`DRAW-43`). Docs only.
- Drawing guide round 3 (Roman's review, 31 Oct 2026): ladders per section (one ground row, one supply row, inputs left, outputs right; `DRAW-36` compares them per section); sections apart with their headings in one row (`DRAW-44`, `DRAW-45`); power and ground ties weigh more than signals, so supplies go straight up and grounds straight down (`drawing.route.k_power`, `.k_ground`, `.k_signal`, `.min_saving`, `.step`, `DRAW-40`); the pin end decides `DRAW-41`, a tee is no bend; the ammeter symbol shows an arrow from + to -; the simulated fault cases in one generated table on the first page. The scope of `DRAW-7`, `-28`, `-29`, `-30`, `-32`, `-35`, `-43` as implemented, and their settings (`drawing.label.stub_extra`, `drawing.heading_size`, `drawing.group_heading_size`, `drawing.note.colour_slack`). Docs only.
- `DRAW-40` text: candidates keep the pin lead, end on the tie's own row, stay off other nets' wires, and `PWR_FLAG` stubs are not part of the tie; a rail wire with one symbol and a symbol per part are both fine, the routing cost picks (Roman's call).
- Drawing guide: the VHRD drawing sheet and its title block fields (comment 1 Drawn, 2 Checked, 4 Status, `VHRD_STAMP` passed by the render recipe) (Roman, 31 Oct 2026).
- Drawing guide round 4 (Roman's review, 31 Oct 2026): note boxes are lists and tables (`DRAW-47`), leaders end on a 45° diagonal aimed at a small part's centre and stop short of its outline (`DRAW-46`), IBM Plex Sans as the default font (a user setting in KiCad 10), mixed paper sizes, gold pins.
- Drawing guide: wires `rgb(90, 90, 90)` and `rgb(154, 154, 154)` apart from label text, `PWR_FLAG` from `vhrd_power` in the supply orange (Roman, 31 Oct 2026, `DRAW-42`).

## [0.4.12] - 2026-10-30

### Added

- `docs/drawing-guide.md`: a schematic drawing guide for sheets that read at a glance (sheet size and splitting, fill and centring, title block, sheet names, design-intent notes, the 1.27 mm grid and KiCad 10's Align commands, signal flow, connectors at the edge with their protection, symbol orientation, ground down and supplies up, decoupling at its pin, wires and junctions, hop-overs, labels and their scopes, sheet pins, buses, field placement, text size, overlaps, no-connect flags, DNP, colour, print and PDF), each rule with its reason, a bad/good sketch and its source (standard, house style or new), a KiCad 10 settings and shortcut table from its source, what other tools automate, and our house style measured over a private set of 157 production sheets; linked from the README and the review checklist. Check catalogue: a new category `DRAW` (drawing style, `DRAW-1..27`) with the detail page `docs/checks/draw.md`, listed in FEATURES.md as planned with `NET-26` (drawing geometry) and `TOOL-7` (the house style measurement as a `berc` command). Docs only.

## [0.4.11] - 2026-10-23

### Added

- Check catalogue: a new category `PAS` (passive selection, `PAS-1..41`) for a capacitor, resistor, inductor, bead or choke whose technology is wrong for where it sits (leakage on SET, REF and soft-start pins, class 2 ceramics in timing, signal and low-noise roles, piezo and singing parts, output capacitor technology vs compensation, flex cracking, sulfur, pulse and safety class, precision resistor drift and voltage coefficient, shunt technology, saturation type, core loss, shielding, SRF, beads and chokes), and `RATE-25..31` (ripple current, electrolytic life, resistor pulse energy, inductor RMS current, jumper current, film dV/dt, series balancing), with the detail page `docs/checks/pas.md`, the RATE sections and the review checklist. The data they need is planned as `NET-23` (passive roles), `NET-24` (passive technology), `CFG-6` (selection constraints in the part database), `CFG-7` (series table) and `RPT-26` (passive calculators). Intent (vibration, audio, automotive, precision, industrial, environment, ambient, life) is per board with no defaults: checks that need it report not run without it; accuracy budgets come from the parts: each passive may add a quarter (`passive_share`) of the error of the part it serves (250 nA of SET leakage on an LT3045), `PAS-40` flags a precision circuit mixing grades and `PAS-41` precision parts where none is needed; PAS-9 and PAS-20 rise to warnings on audio and automotive boards. `BOM-19` reports the odd one out within a circuit block (case size, mount type, series, dielectric, tolerance among siblings of one role), building on `BOM-3`'s board-wide mixes; `ANA-24` (weakest link along a signal, reference, power or clock chain wastes a precise part) and `ANA-25` (over-specified part the chain cannot use) judge whole chains with figures from part data combined by a class figure table, planned as `NET-25` (chains) and `CFG-8` (class figures); the block checks stay separate (≈). Docs only, from the passive-selection design note.

## [0.4.10] - 2026-10-23

### Added

- Stage 1 easy checks, batch checks-bus: `USB-1`, `USB-4`, `USB-9`, `USB-10`, `USB-11`, `USB-16`, `CONN-2`, `CONN-4`, `CONN-8`, `CONN-10`, `CONN-16`, `CONN-17`, `HS-4`, `HS-7`, `HS-9`, `HS-15`, `MEM-1`, `MEM-3`, `MEM-8`, `MEM-10`, `ETH-3`, `SER-14`, each with its test schematic and sidecar; `erc_analysis::connector` (shell and mounting pins, Type-C contacts by number or name, plugs) and `erc_analysis::interface` (USB data, MDIO, CAN, SD/eMMC, DDR, MIPI and multi-gigabit lane names; `usb_data` and `can_line` read through `names::interface_signals`, which now takes `OTG` as a USB word and `UD+`/`UD-`).
- Stage 1 easy checks, batch checks-bom: BOM-1, BOM-3, BOM-4, BOM-8, BOM-11, BOM-14, BOM-17, LIB-14, LIB-15, MUX-1, LOGIC-3, LOGIC-7, LOGIC-8 with a test schematic each; erc_analysis::package and names::signals (polarity by word sense, interface signals); LOGIC-8 page example corrected.

## [0.4.9] - 2026-10-22

### Added

- `just test --changed` runs only the workspace crates changed against main and their dependents (nextest's `rdeps()`); plain `just test` runs everything, as `just test-all` does.

## [0.4.8] - 2026-10-22

### Changed

- `just install` builds with `--profile deploy` and installs `better_erc` and `berc` through our release tool when it is there (each once on PATH, kept releases locally), else through `cargo install`; `better_erc --version` shows version, git sha and commit time (as berc does); `just deploy` checks both `--version`s against main's short sha. The README names `cargo install` for users without that tool.

### Fixed

- `just test` no longer rewrites the committed pictures in `test_schematics/generated_pictures`: the tests export only the netlists, and `just netlists` is the one way the pictures change (which are current is kept in the gitignored `generated_pictures_cache`). It had left about 30 modified tracked SVGs in the tree after every test run.

## [0.4.7] - 2026-10-22

### Added

- Power checks with test schematics (`<id>_<slug>`): RAIL-1, RAIL-5, RAIL-18, RAIL-19; PIN-3, PIN-4, PIN-6; DRV-5,
  DRV-6, DRV-7, DRV-9, DRV-12, DRV-14, DRV-17; GND-3, GND-7; SEQ-5; LEAK-1; LVL-4, LVL-7, LVL-9; I2C-4, I2C-18 (folds
  I2C-1 in on segments behind a translator; isolators now split a bus in `erc_analysis::i2c`). `erc_analysis::feed`:
  the source pins of each net and the two-terminal links that carry power (`Ctx::feeds`). A finding can carry its own
  severity (`FindingBuilder::severity`, PIN-3's fused outputs one level lower); the project's override still wins.
  Part classes `Motor` and `Solenoid` (inductive loads, DRV-14).

### Fixed

- The power name grammar reads KiCad's auto net names (`Net-(U1-GND)`, `unconnected-(J3-Shield-Pad6)`) as nothing,
  a ground pin alone on an unconnected net is neither a ground nor a rail, and shield, chassis or earth pins no
  longer make their net a ground (`erc_analysis::power::is_auto_name`, `ground_pin_word`).

## [0.4.6] - 2026-10-22

### Added

- Stage 1 easy checks, batch checks-io: `IO-1`, `IO-6`, `IO-7`, `IO-8`, `IO-10`, `IO-11`, `IO-15`, `IO-16`, `CLK-3`, `CLK-5`, `CLK-6`, `CLK-7`, `CLK-14`, `CLK-15`, `CLK-18`, `ANA-3`, `ANA-4`, `ANA-10`, `ANA-11`, `ANA-12`, `ANA-16`, `ANA-21`, `ANA-22`, each with its test schematic and sidecar; `erc_analysis::{pull, analog}`, `FindingBuilder::pins`, `pin_name` reads `RUN`, `CHIP_PU`, `MCO`, `CLKOUT` and says which names are active low; the catalogue marks `IO-6` ≈ `IO-1` and `IO-10` ≈ `IO-6`.

## [0.4.5] - 2026-10-22

### Added

- Stage 1 easy checks, batch checks-bom: `BOM-1` (values a step apart), `BOM-3` (assembly mixes), `BOM-4` (resistor
  array candidates), `BOM-8` (LED turned round), `BOM-11` (one value in two packages), `BOM-14` (fitted part without an
  MPN), `BOM-17` (one MPN, different values), `LIB-14` (unit not placed), `LIB-15` (symbol without power pins), `MUX-1`
  (interface signal on the wrong pin), `LOGIC-3` (high fan-out), `LOGIC-7` (open drain without pull-up), `LOGIC-8`
  (polarity mismatch by name), each with its test schematic. `erc_analysis::names` grows `polarity` and `mismatch`
  (the marker with the sense of the function word) and the interface signals of pin and net names
  (`names/signals.rs`); `erc_analysis::package` (case size, SMD or THT, board side from the footprint);
  `ESeries::steps`. `BOM-5` takes `calc` as a placeholder word, as its page says. The berc and project tests that count
  findings on `i2c-1` run the I2C checks only, and the berc snapshot writes the planned count as `N`, so new checks do
  not move their numbers.
- `erc_analysis::names`: the name grammar beyond power, for the NAME, WIRE and SHORT checks: active-low markers with
  their style (`~{X}`, `~X`, `X_N`, `X_n`, `nX`/`NRST`, `X#`, `Xn`), differential halves (`_P`/`_N`, `+`/`-`,
  `DP`/`DM`, `_H`/`_L`, glued `XP`/`XN` where both exist) and `pair_halves`, numbered families (`IO4`), the GPIO a pin
  name gives (`PA5`, `GPIO17`, `P0.12`), UART TX/RX pins and net-name words, and `normalised` names (WIRE-2).
- 24 checks on the analyses as they are, each with a test schematic of failing and correct cases (`<id>_<slug>`):
  SHORT-1, SHORT-2, SHORT-3, SHORT-4, SHORT-5, SHORT-6, SHORT-7, SHORT-11, SHORT-12; WIRE-1, WIRE-2, WIRE-11, WIRE-13,
  WIRE-14; NAME-1, NAME-2, NAME-4, NAME-5, NAME-6, NAME-7, NAME-9, NAME-10, NAME-11, NAME-12.
  `erc_analysis::graph::series_paths` (two-terminal parts in series from a net) for the SHORT chains.
- `erc_model::Sheet::rev`: the title block revision, read by the schematic and netlist importers and kept in the
  canonical dump (`rev A`).

## [0.4.4] - 2026-10-22

### Added

- Stage 1 easy checks, batch checks-dec: `DEC-1`, `DEC-4`, `DEC-7`, `DEC-8`, `DEC-10`, `DEC-11`, `DEC-12`, `DBG-1`, `DBG-2`, `DBG-3`, `DBG-4`, `DBG-7`, `DBG-8`, `DBG-10`, `DBG-11`, `DBG-14`, `DBG-16`, `DBG-17`, `DBG-18`, `TEST-1`, `TEST-2`, `TEST-4`, `TEST-5`, each with its test schematic and sidecar; `erc_analysis::{pin_name, access, supply}` (`NET-22`), `PartClass::is_programmable`.

### Changed

- Test schematic sidecars: findings compared exactly, `[[not_run]]` entries are hand-written assertions compared as a subset; `BLESS=1` writes findings only and keeps the not-run blocks; the generated not-run blocks are gone from all sidecars (`DIAG-6`).

## [0.4.3] - 2026-10-22

### Added

- The schematic PDF importer (`IMP-16`, stage 1), cargo feature `pdf` of `erc_import`: an Altium Smart PDF read into
  a board (tool `altium-pdf`) from its bookmarks: sheets, parts with their units, pins, nets, net labels and ports,
  nets joined across sheets by power names and same-named ports (Altium names nets per sheet), part properties
  from the popup scripts bound to their part by the hidden search words inside the link. Parsed with `hayro-syntax`
  (pure Rust, no unsafe of its own); every walk bounded (file size, bookmarks, nesting, links, action chains,
  script length, content operations, form drawings, words), scripts read as text, never run; owner-password files
  read, a user password is an error. `berc check board.pdf` works; tests on a synthetic Smart PDF from our own
  generator, its encrypted copies, hostile files, and the internal set of Altium PDFs when present (the Xyloni
  against its hand-made netlist).
- `erc_model`: `Provenance::Pdf { file, confidence }` with `PdfConfidence::{Bookmarks, Position, Geometry}`,
  `Rank::RECONSTRUCTED` (750), `Provenance::is_estimate`, `SourceInfo::connectivity`.
- `berc diff --nets A B` (`RPT-16`, first piece): the nets of two designs as pin sets, renamed, removed and added
  nets and net class changes, text or JSON, exit 1 on a difference; `better_erc::diff::nets`. The differential
  between a Smart PDF and an Altium export of the same board.

### Changed

- Checks read the part's value (`Part::value`), not the `Value` field by name: Altium's `Comment` counts where there is
  no `Value` (BOM-5, BOM-6, BOM-9, BOM-10, the I2C pull-up checks, the `Values` need), and findings name the field
  (`Value (from Comment)`); `erc_analysis::value::value_text` replaces `value_field`, `PartValue::field`.
- A finding resting on a fact reconstructed from a PDF by position or geometry, or on a board whose nets were traced
  from a drawing, is an estimate. Not-run hints for a PDF board say what a PDF cannot give (layout, wires,
  no-connect flags), and its findings point at the PDF and the page (`symbol U1 on page 3 (MCU.SchDoc)`).
- `Label::at` is optional (a PDF does not always say where a label is); the dump leaves `at` out then.
- The workspace needs Rust 1.92 (`rust-version`), for `hayro-syntax`.

## [0.4.2] - 2026-10-22

### Added

- `erc_model::class::PartClass`: the part class enum of architecture §1.3 with kinds (diode kind, BJT polarity, MOSFET
  channel, connector, switch, regulator, translator, memory, transceiver, logic family, fuse), `value_unit` for the
  unit a Value field is read in. `erc_analysis::class` resolves it as a fact: a `ClassSource` hook (the part database
  by MPN, later), the library symbol, description and keywords, net-tie pad groups, the designator prefix as Assumed;
  `PartClasses::coverage` for `Need::PartClasses` (`NET-19`).
- `erc_model::value`: `Value::read` reads the whole Value field (`Reading`: tolerance, ratings like `50V` and `1/4W`,
  dielectric, a ferrite's `@100MHz`, signs, RKM with a unit), `ValueWarning::SeparateUnit` (`4k7 Ohm`); `ESeries` E3 to
  E192 with membership and the nearest value. `erc_analysis::value::Values`: each fitted part's value in the unit of
  its class, per variant (`IMP-6`).
- `erc_model::View` (`Board::view(variant)`): a board as a variant mounts it, DNP and field overrides applied;
  `Need::Variant` (`NET-20`).
- `erc_analysis::power` rewritten on the power name grammar (§1.4): voltage tokens (`+3V3`, `VDD_1V8`, `+5V`, `3.3V`,
  `3P3V`, `-5V`, `VCC3V3`), power words with rail kinds (USB, battery, analog, reference), ground words with ground
  kinds, signal words that are no rail (`SCL_3V3`, `PWR_EN`); power symbols and power pins as signals, a `NetSource`
  hook for the project file; the voltage a `Facts<f64>` derived from the name; `GroundGroup`s joined at DC through net
  ties, jumpers, 0 Ω, ferrites and inductors, and `GroundLink`s between them (`NET-5` first layer, `NET-6`).
- `erc_analysis::drawing::Drawing`: labels with their scope, sheet pins matched to hierarchical labels, no-connect
  flags, dangling labels, flags on connected pins; `Need::Drawing` (`NET-21`). `LabelKind::LocalPower` for KiCad 10
  local power symbols (`erc_kicad` reads them as such).
- `erc_analysis::i2c`: `I2cBuses::on(view, classes)` on the fitted parts; ferrite, net-tie and jumper ties; discrete
  translators (a BSS138 pair) with their gate nets; `pull_ups(segment)`, `direct_segment`, `segments_of_logical_bus`
  (`NET-4`). Test schematic `i2c-18_discrete_translator`.
- `erc_checks::Ctx` builds the analyses lazily (`view`, `classes`, `values`, `power`, `i2c`, `drawing`), and
  availability comes from them (`Availability::of`, `Ctx::availability`): part class coverage, rails, rail voltages
  with their coverage, variant, drawing (`DIAG-2`).
- `test_schematics/analyses`: power, parts (with a KiCad 10 variant) and drawing schematics with `.expect.toml`
  sidecars, checked by `erc_analysis/tests/analyses.rs` (`BLESS=1` rewrites them).

### Changed

- `BOM-10` checks capacitors and inductors too and reports a value in no E series with the nearest E24 and E96
  values; the unit comes from the part class, not the letter.
- The power name parser reads the whole grammar by default: `+5V` and `+3.3V` now have a voltage; the old `+xVy`-only
  reading is `PowerOptions::strict`. `5V0_NEG` reads −5 V (the sign from its marker, said in the fact's note), `VEE`
  is a negative rail and no longer a ground, `ISO_5V` is no ground.
- The I2C recogniser and the checks on it see only the parts the variant fits: a DNP pull-up no longer counts.

## [0.4.1] - 2026-10-22

### Added

- `erc_kicad`: footprints link to schematic parts by the footprint's schematic UUID path, KiCad's own link
  (`Footprint::schematic_path`, read from `(path ...)`, in the canonical dump as `path`), so a part re-annotated in
  the schematic but not yet on the board still finds its footprint; the designator is the fallback when there is no
  path or it names no symbol. Where they disagree the import gives a new `NoteKind::Conflict` note (`IMP-14`).
- `just test-full`: `just test` with every hw board in the differential (`BERC_HW_FULL=1`).

### Changed

- `just test` compares a sample of six hw boards in the differential test instead of all ~41 (30-50 s); the full set
  runs with `just test-full`, for CI and before landing.

## [0.4.0] - 2026-10-22

### Added

- `erc_analysis::power` (`NET-5`, first layer): rails (by a voltage in the name, `+V`/`VDD`/`VCC`, or a power pin on
  the net, each a fact with its rule and the voltage from the name), grounds and switching nodes, ported from
  `erc_core`'s `power.rs`; the I2C lines and switching nodes are not rails. `name_voltage` reads `+1V25` as 1.25 V
  (the old parser read 2.25 V). `erc_analysis::graph::input_pins`: the input pins on a net (the IO-1 stub's list).
- `berc diff --pnp A B` (`TOOL-1`): the PnP compare of the old `ecad_compare` tool on `erc_model::placecmp`, each side
  any design `berc check` opens (PnP files, a `.kicad_pcb`, a KiCad project with its board); `--origin page|aux` for a
  board compared with a PnP file (brought into the PnP frame: from the origin, y up, without footprints excluded
  from position files, as kicad-cli's `pcb export pos` writes it), `--tolerance MM`, `--rotation-tolerance DEG`,
  `--format text|json`; exit 0 same, 1 different, 2 error. The text names each side's footprint and test point
  count, as the old example did. `placecmp::{Origin, to_placement_frame, aux_origin, is_board_file}`; the diff types
  serialise.
- The library facade (`TOOL-6`), crate `better_erc` (lib): `model`, `kicad`, `import`, `analysis`, `checks`
  re-exported, the run entry (`Project`, `check_path`, `CheckOptions`, `CheckRun`, `Verdict`) and the report types at
  the top, and `better_erc::diff::pnp`. berc and the app depend on it alone.
- `Project::open_files(main, others)`: a design whose files were picked one by one from anywhere (an Altium EDIF and
  its WireList, the OrCAD trio), read as if beside each other; the app's import tab uses it.
- `erc_analysis::power::PowerOptions { strict }`: the old non-strict mode (`VDD_1V8` without the `+`) kept;
  `erc_analysis::graph::part_chains`, `PcbAssembly::find_part_chains` on the board model.
- The old readers' tests as acceptance tests on the new core: `ecad_file_format::kicad_netlist`'s asserts in
  `erc_kicad/tests/netlist.rs`, the passive value table in `erc_model::value`.

### Changed

- **Breaking:** the app crate is `better_erc_app` (directory `better_erc_app/`, binary still `better_erc`, so
  `just install`, `just run` and `just deploy` work as before); the crate name `better_erc` is the library facade.
- The app runs on the new core (`IMP-7`): the import tab opens any design through the importer registry (a file or
  a directory), keeps the KiCad schematic, Altium (EDIF + WireList) and OrCAD (three files) pickers, which now all
  load, and shows each design's report: findings with their check id, severity, subjects, facts and the catalogue's
  explanation, the checks that did not run and why, the import notes; a design loaded again replaces itself, Close
  removes it. The context holds the designs with their check run and per board the part classes, I2C buses and power
  structure. Nets (`VIEW-1`: rails with their voltage, grounds, switching nodes, nets with node count), I2C
  (`VIEW-2`: the I2C findings and the buses with designators and net names), Style (`VIEW-3`: BOM and LIB findings)
  and Inputs (`VIEW-4`) read them.
- The KiCad netlist fixtures move from `ecad_file_format/test_input` to `erc_kicad/tests/fixtures/netlist`;
  `just netlist-fixtures` exports them there.

### Changed

- `VIEW-19`: Footprint review tab, S (and Z a third time) asks the ruler's length in a box in the middle of the
  canvas, the number typed shown large in mm; Enter sets the scale, Esc leaves it. Before, the keyboard went to the
  side panel's length field.

### Removed

- **Breaking:** the old crates `ecad_file_format` (netlist model and readers), `erc_core` (`PcbAssembly`, its checks
  and analyses) and `ecad_compare` (PnP compare), and with them `lexpr` and `serde-lexpr` (`NET-16`). Everything they
  did runs on the new core: the readers in `erc_kicad` and `erc_import`, values in `erc_model::value`, the
  analyses in `erc_analysis` (classes, graph, I2C, power), the eleven checks in `erc_checks`, the PnP compare as
  `berc diff --pnp`; their tests are acceptance tests there.

### Fixed

- The KiCad netlist importer keeps KiCad 10's unit names (`A`, `B`) and unit count on the symbol, as the old reader
  did (`IMP-12`).

## [0.3.9] - 2026-10-22

### Added

- `berc check PROJECT` for CI (`RPT-20`): a directory with one design (its `.kicad_pro`) or any design file the
  importer registry reads, `--variant`, `--only CAT,ID`, `--format text|json|sarif|md`, `--baseline report.json`,
  `--fail-on error|warning|suggestion`, `--require NEED`; exit codes 0 clean, 1 findings at or above `--fail-on`,
  2 usage or import error, 3 a required need unavailable. `--state` is reserved for power states and refused.
- `erc_checks::project`, the library entry under it, for the MCP server and the GUI too: `Project::open` through the
  importer registry, `Project::check` / `check_path` with `CheckOptions { run, require, fail_on, baseline }`,
  `CheckRun` with the report and the `Verdict` (exit code as data), typed `CheckError`s, `read_baseline`, progress
  stages. Cargo feature `import`, on by default.
- Baselines (`RPT-23`): `Report::compare` marks each finding new or unchanged by board and fingerprint and keeps the
  fixed ones; with a baseline only new findings fail.
- SARIF 2.1.0 (`RPT-24`) for GitHub code scanning, with rule ids from the catalogue and findings at the schematic
  file and the line of their symbol; Markdown (`RPT-25`) for a PR comment; coloured text on a terminal.
- `berc explain ID` and `berc checks list [--tier] [--status] [--project]` (`TOOL-5`), `erc_checks::list_for`,
  `Explanation::to_text` / `to_markdown`; completion of check ids, categories, needs and variants of the design in
  the current directory; a spinner for runs over two seconds.
- `erc_kicad::sexpr::Lines`: the line of any parsed expression; `UnitPlacement::line` (in the canonical dump as
  `line N`) and `Location::line` carry a symbol's line into findings. `Need::slug` / `from_slug`.
- README "Checks in CI" with a GitHub Actions example uploading SARIF to code scanning; `just check` runs berc check on
  the test schematics against `test_schematics/berc-baseline.json`, `just check-baseline` rewrites it;
  docs/engine.md describes the library entry, the formats and the command line.

## [0.3.8] - 2026-10-22

### Added

- `erc_import`, every importer behind one registry (`IMP-15`): the importer for a file is picked by its name and
  contents, KiCad's through `erc_kicad::importers()`; one cargo feature per importer so a KiCad-only or wasm build
  leaves the rest out.
- Altium (EDIF plus WireList), OrCAD (pstxnet, pstxprt, pstchip) and pick-and-place CSV files read into the board
  model (`IMP-3`, `IMP-4`, `IMP-5`), their pest grammars moved along and taught to read past unknown elements: every
  attribute a fact with the file it came from, notes for everything not kept, no panic on broken input (a test feeds
  truncated and garbled fixtures to every importer), a golden dump per fixture, and the old readers' test assertions
  as acceptance tests.
- `erc_model::placecmp`, the PnP compare on two layouts (two PnP files, two boards, or a board and its PnP file),
  rotations modulo 360 and tolerances, for `berc diff --pnp` (`TOOL-1`).
- `erc_model`: `Provenance::Placement` for facts from a PnP file, `SymbolDef::unit_names` (OrCAD section letters).

### Changed

- The Altium, OrCAD and PnP fixtures moved from `ecad_file_format/test_input` to `erc_import/tests/fixtures`; the old
  readers' tests read them there.

## [0.3.7] - 2026-10-22

### Added

- `erc_checks`, the check engine (`DIAG-1` to `DIAG-6`, `RPT-22`): one file per catalogue check with its id,
  severity, tier, scope, declared data needs, overlaps and thresholds, registered statically; per board the engine
  works out which needs are available, runs the checks that can run in parallel over one context whose analyses are
  built on first use, and reports the others as not run with why and what would enable them. One `Finding` for every
  check (severity with a project override, confidence, subjects with names, variant, facts with their sources,
  fingerprint, detail page link, fix, locations); a finding of an overlapping check folds the other in (`also
  BOM-5`). The `Report` (summary, every catalogue check ran / not run / planned, findings worst first by category,
  candidates, notes, timing) as JSON with a versioned schema and as text. The catalogue and its detail pages are
  embedded: `list()`, `explain(id)` and the not-run hints work offline. Described in [docs/engine.md](docs/engine.md).
- The eleven shipped checks run on the new core: `I2C-1`, `I2C-2`, `I2C-3`, `I2C-7`, `I2C-9`, `I2C-10`, `BOM-5`,
  `BOM-6`, `BOM-9`, `BOM-10`, `LIB-3`, each with its unit test. `I2C-9` and `I2C-10` are findings of their own now,
  `BOM-5` is an error as the catalogue says, `I2C-9`'s window is inclusive as the catalogue says (2.2 kΩ and 10 kΩ
  no longer fire; `erc_core` reported the ends with the lumped `I2C-1`), `BOM-6` reports a placeholder on a fitted part (in the variant checked)
  apart from `BOM-5`, and `BOM-5` also catches `TBD` and `TODO`.
- `erc_analysis` (`NET-4`, `NET-19`): part classes from the library symbol, the description, or the designator prefix
  as an assumption (a finding resting on it is an estimate); values read in their class's unit per variant; graph
  queries; the I2C bus recogniser ported from `erc_core` (buses, pull-up pairs and redundant pull-ups, ties, discrete
  and IC translators, segments; parts in no known role become notes).
- Test schematics as the spec: every `test_schematics/sources/<id>_<slug>.kicad_sch` has an `.expect.toml` of the
  findings and not-run checks the engine must report on it, and one test compares them (`BLESS=1` rewrites them); a
  test holds every registered check to its catalogue line.
- `erc_model`: `Board::fitted` and `Board::field` per variant, `Board::is_component`; the value parser warns about more
  than one space before the multiplier, a small `r` and an `R` after a multiplier.

### Changed

- The test schematics are named after their check (`i2c_segments` is `i2c-7_segments`, `style_values` is
  `bom-10_values`); the MOSFETs moved to `lib-3_mosfet_pin_names`, and `bom-10_values` gained a placeholder on a DNP
  part and a `TBD`.
- The catalogue lines and detail pages of the ported checks say what the code checks now, without "runs today:
  `style.rs`".

## [0.3.6] - 2026-10-22

### Added

- `erc_model`, the board model of the rewrite (`NET-17`): an arena-indexed design of boards, sheets, symbols, parts,
  pin instances, nets, labels, variants, net classes, project settings and the board layout; every attribute a fact
  with its source, rank, time and note, resolved to the highest rank (newest on a tie) with disagreements listed; typed
  values; one `Importer` trait for every tool; a canonical text dump, one sorted fact per line, that reads back to the
  same design and is the golden format of the importer tests. Described in [docs/model.md](docs/model.md).
- `erc_kicad`, KiCad 8, 9 and 10 read by better_erc itself (`IMP-13`, `IMP-14`, `NET-18`): the schematic hierarchy
  with KiCad's connectivity rules (label scopes, power symbols, sheet pins, vector and group buses, bus entries and
  aliases, hidden power pins, junctions, the version differences between KiCad 8 and 9/10), the project file (net
  classes, text variables, variants, ERC and DRC settings, design rules), each net's effective net class, and the board
  (footprints, pads, tracks, vias, zones, graphics, stackup). The KiCad netlist importer moved onto the same trait.
- The differential test: our nets against kicad-cli's netlist as pin sets, names and net classes, on fixtures with
  KiCad 8, 9 and 10 netlists, the test schematics, and every board under `~/git/hw` when it is there (41 boards equal
  KiCad 10's netlists, 94 comparisons over KiCad 8, 9 and 10). `just kicad-fixtures` exports the fixture netlists.

### Changed

- The s-expression reader moved from `berc` to `erc_kicad::sexpr`; `berc` re-exports it and `berc textconv` is
  unchanged (`NET-16`).

## [0.3.5] - 2026-10-22

### Added

- Detail pages for every check, one file per category under `docs/checks/` (34 pages, 513 sections): what the check
  catches, why the board fails without it, a concrete example (our own boards' misses where there is one), how
  better_erc can detect it and what data that needs, the fix, and references that were fetched and checked before
  being cited (vendor app notes and datasheets, specs, Wikipedia, books by edition and chapter). Each section has an
  `Impl.` line: how hard the check is to implement in pure Rust with no LLM (`easy` 139 · `mid` 291 · `hard` 64 ·
  `judgement` 19) and the FEATURES.md ids it depends on. The index `docs/checks.md` carries the tier and a 📖 link on
  every line, and explains the tiers in its header; FEATURES.md has the per-category tier table.

### Changed

- Catalogue fixes found while writing the pages: `ETH-1` had current- and voltage-mode PHY centre-tap termination the
  wrong way round; `BOM-12`'s example attributed B200A's 13k3-for-13k7 to B153A (whose R219/R222 were 13k3 for 3k3);
  `NAME-9`'s example pins (IO4 = GPIO17, IO5 = GPIO16); `I2C-12` SMBus 3.0 thresholds are 0.8 / 1.35 V; `I2C-14`
  names the push-pull TXB class as the problem on I2C, not the open-drain TXS class.

## [0.3.4] - 2026-10-21

### Changed

- Check catalogue (`docs/checks.md`) grown from 166 to 513 checks. New categories: `BAT` (batteries and chargers),
  `WIRE` (connectivity hygiene: one-pin nets, near-duplicate net names, no-connect misuse), `BOOT` (boot modes and
  strapping pins), `ETH` (Ethernet PHY, magnetics, RGMII/RMII), `ERR` (known errata by MPN). Every category got
  new entries; the real misses of the B125, B135, B153, B156 and B200 assemblies and bring-ups became checks
  (`RAIL-4` fixed regulator voltage vs net, `RAIL-5` rail without a source, `MUX-4` GPIO on an NRST pin, `IO-12`
  output enables without a pull, `IO-13` peripheral reset held by a resetting controller, `BOM-12` value vs MPN,
  `LIB-6` footprint vs MPN package, `LVL-11` TXS-class shifters on push-pull lines, `SEQ-6` hard turn-on into a
  capacitive load, `USB-7`/`USB-8` CC resistor sources and roles, among others), and the I2C-in-the-wild
  notes became `I2C-11`..`I2C-22`. New rule "one check, one concern": 22 lumped entries were split, the old ID
  keeping its first concern and the rest taking new numbers (`PIN-1` → `PIN-4`..`PIN-6`, `I2C-1` → `I2C-9`,
  `I2C-10`, `SER-1` → `SER-7`, `SER-8`, ...), each marked with a `split` comment. The review checklist follows
  the catalogue. FEATURES.md: `I2C-1`'s code also covers `I2C-9` and `I2C-10` as one finding for now.

## [0.3.3] - 2026-10-21

### Changed

- Crate docs for `ecad_file_format`, `erc_core` and `ecad_compare`; an empty test module in erc_core removed.
- `Cargo.lock` is committed (it was gitignored), so `cargo install --locked` and `just install` build every
  clone with the same dependency versions.
- Building erc_core no longer runs kicad-cli: its build script exported the test schematics on every build, also
  when building or installing the app, and wrote into the source tree. The tests now export them on their first
  `get_netlist_path` (once per test process), `generate_netlists` is a dev-dependency only, and `just netlists`
  exports on its own. A missing netlist names the likely cause (no schematic, no kicad-cli).
- README: what better_erc is and who it is for, what works today (berc textconv, the importers, the checks that
  run, the app and how far its import goes), install, a quick start for diffs and for running the checks from
  Rust, development recipes, and links to the check catalogue, the review checklist and FEATURES.md. The Rust
  example is also a doc test on `PcbAssembly`, so it keeps compiling. FEATURES.md `IMP-7` now says only Altium
  loads in the app's import tab.
- `berc` (TOOL-4): help is coloured and `berc: error: ...` has a red `error:`, both only on a terminal and never
  with `NO_COLOR` (`textconv` output stays plain); `--help` says how to turn on shell completion. Tests for the
  binary itself: the `--version` line, a plain error on a pipe, completion scripts for bash, zsh and fish.
- `justfile`: new `fmt`, `run` (the app), `netlists` (export the test schematics with kicad-cli, through a new
  `generate_netlists` binary; before, only erc_core's build script could) and `netlist-fixtures`; each recipe has
  a one-line description for `just --list`.
- The `general` and `style` tests (IMP-12) read new test schematics instead of OrCAD and Altium project files
  that only existed on one PC, and now assert what they find instead of printing it: `style_values` has one
  part per style finding (BOM-5/6, BOM-9, BOM-10 with each value warning, LIB-3, a fine value and a DNP), and
  `io_inputs` an input driven and one floating for the IO-1 stub. A second test takes the in-repo OrCAD fixture
  through `PcbAssembly`, the path the old `general` test covered. `input_without_driving_source` gets its
  input list from a new `inputs()`, which the test reads; it still prints the same list.

### Fixed

- KiCad 9 and 10 netlists load again (IMP-12): the KiCad netlist reader knows the elements those versions add,
  per KiCad's own netlist exporter source: net classes (kept as the net's `class` property), component classes,
  and in KiCad 10 the unit list (now the component's `sections`), per-component variants, jumper pins and
  groups. Fixtures exported by kicad-cli 8.0.9, 9.0.9 and 10.0.7 from one small schematic
  (`ecad_file_format/test_input/kicad_versions`, `just netlist-fixtures` regenerates them from KiCad's container
  images) must read to the same netlist; a load error now names the file. The five I2C tests are green again.
- `BOM-9` (part without a value) fires on KiCad designs: KiCad writes an empty value as `~` in the netlist, which
  the reader took for a value, so the check never saw an empty one; `~` now reads as empty. Found by the new
  `style_values` test schematic.
- The `find_net_chains` doc example compiles (a missing `;`); it was never run while the erc_core tests failed
  first.
- Regenerating the test schematic pictures (`test_schematics/generated_pictures`, on every fresh clone or
  schematic change) no longer shows all of them as changed: `generate_netlists` drops the export time KiCad
  writes into each SVG's `<title>`.

## [0.3.2] - 2026-10-21

### Added

- `docs/checks.md`: the check catalogue (IDs like `PIN-1`, `I2C-3`, severity, overlaps), moved here from our
  internal notes so it ships with the public code. `docs/review-checklist.md`: the condensed schematic review
  checklist, each ID linking back to its catalogue entry. README, FEATURES.md and CLAUDE.md now point here
  instead of our internal notes; wording scrubbed of internal project names, board names and tools (the IO-9 and
  LOGIC-5 examples, an I2C-8 bench note, and two other asides) for a public repo.

## [0.3.1] - 2026-10-17

### Added

- `berc textconv` reads `.kicad_pro` too: every project setting as a dotted path
  (`board.design_settings.defaults.zones.min_clearance = 0.3`), net classes and other named lists keyed by name,
  and settings that match KiCad 10.0.6's own default (`pro_defaults`, a table transcribed from the KiCad
  source - zones, the DRC/ERC rule severities, the ERC pin conflict matrix, `reuse_designators`) or JSON's
  "nothing here" value (`false`/`0`/`""`/`[]`/`{}`) folded into one summary line per section, so opening a
  project in a newer KiCad and saving it - which can add dozens of such settings - shows as a small diff instead
  of a wall of JSON (cannify_micro.kicad_pro, real fixture: 72 raw diff lines to 13). `--all` shows the folded
  settings too (TOOL-3).

### Changed

- `justfile install` also installs `berc` (`cargo install --locked --path berc`), and `deploy` checks
  `berc --version` instead of only `better_erc` being on PATH.
- `berc --version` labels its timestamp `commit` instead of `built`, and that timestamp is now the commit's own
  time instead of the build clock's, the way another of our CLIs already does it in its `build.rs` - so it doesn't
  change between rebuilds of the same commit, and a worktree build no longer looks stale to cargo.

### Fixed

- `just lint` is green again: mechanical clippy fixes across `ecad_file_format`, `erc_core`, `ecad_compare`,
  `better_erc` and `generate_netlists` (needless borrows, `.iter().count()` to `.len()`, `for_kv_map`,
  collapsible ifs, an unnecessary `let` binding, `len_without_is_empty`, a missing `Default` impl, a couple of
  unused imports), no behaviour change. Pre-existing drift, unrelated to the `.kicad_pro` work above.

## [0.3.0] - 2026-10-09

### Changed

- `justfile` gets a `default` recipe (`@just --list`), so a bare `just` only lists the recipes instead of
  running tests, builds or deploying.

## [0.2.1] - 2026-10-07

### Changed

- `lexpr` and `serde-lexpr` come from upstream git, pinned to `09a61d3`, instead of a `../../lexpr-rs` checkout,
  so the workspace builds on any PC. Dropping them completely is planned (NET-16).

### Fixed

- The workspace builds on Linux: `generate_netlists` uses `kicad-cli` from PATH outside macOS, and creates the
  gitignored `generated_netlists` folder on a fresh clone. Seven `erc_core` tests still fail there (IMP-12).

## [0.2.0] - 2026-10-07

### Added

- `berc` crate with `berc textconv FILE`: a `.kicad_sch` or `.kicad_pcb` as sorted, line-oriented text for git's
  textconv, so `git diff` and `git log -p` show what a person changed (symbols, fields, variant overrides, text,
  labels, footprints and their pad nets, design rules), not UUIDs, coordinates and reordering; `--with-geometry`
  adds positions; `berc --version` shows the git SHA and build time. Setup in README "Readable git diffs" (TOOL-3)
- `FEATURES.md` tracker with stable area IDs (IMP, NET, DIAG, CFG, RPT, VIEW, APP, TOOL, GEN, BIZ); `CLAUDE.md`
  points at it and at the check catalogue
- This changelog
- `justfile` with the standard recipes `test`, `lint`, `install` and `deploy` (pull --ff-only, refuses on local
  changes, install); documented in CLAUDE.md

## [0.1.0] - 2025-04-24

### April 2025

- egui app (`better_erc` crate) with tiles and tabs, shown and hidden from the side panel, new icon (APP-1)
- Netlist view and first tabs: nets, style, inputs, import (VIEW-1, VIEW-3, VIEW-4, IMP-7, in progress)
- `pnp_compare` tool: compare two PnP files (TOOL-1)

### March 2025

- Common `Netlist` model with typed `Designator`, `NetName`, `PinName`, `PinId`; nodes kept in a `HashSet`
  (NET-1)
- Graph queries: `find_chains`, `find_connected_parts`, `is_connected`, `are_parts_connected`, `connected_net`
  (NET-2)
- `PcbAssembly` collects the analysis results, with `find_part_chains` (NET-3)
- Power structure from net names (`derive_power_structure`, NET-5, in progress)
- OrCAD netlist: nets, components and library parts (IMP-3)
- Altium netlist: EDIF parser combined with the WireList for pin types (IMP-4)
- KiCad: pin types and library parts parsed (IMP-1)
- KiCad schematics turned into netlists through kicad-cli, cached per file and regenerated when they change
  (IMP-2)
- Passive value parser: Ω with milli and micro, k, M, printed with human-repr (IMP-6)
- I2C bus finder: direct and common segments, connected parts, voltage translators (NET-4)
- I2C checks: missing pull-ups, non-standard or unequal SCL/SDA pull-ups, redundant pull-ups, pull-ups through
  series resistors to nowhere, series tie resistor too high (I2C-1, I2C-2, I2C-3, I2C-7)
- Style checks: "calculate later" values, parts without a value, values that don't parse or aren't standard,
  MOSFETs without named pins (BOM-5, BOM-6, BOM-9, BOM-10, LIB-3)
- Thresholds moved from hardcoded values into `erc_core/src/config.rs` (CFG-1)
- PnP file comparator in `ecad_compare`
- Test schematics re-annotated with page X100 designators; SVG pictures generated for them

### February 2025

- pest grammars for the OrCAD netlist, part list and library parts, and for the Altium WireList
- KiCad netlist export format and reader (IMP-1)
- PnP CSV reader for KiCad, Altium and Allegro (IMP-5)

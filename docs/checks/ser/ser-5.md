# `SER-5` Not the whole bus is present

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-12 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following. **Folds in:** [`SER-6`](ser-6.md).

<!-- berc:facts-end -->

**Looks at.** The clock, data and chip-select pins of SPI slaves, the TX and RX pins of UART chips and transceivers, what each line reaches (also through series parts, switches and translators), and controller pins or labels named as quad data lines.

**What it catches.** A bus with one of its lines missing for every device, or two of its lines on one net: an SPI bus whose MISO reaches no controller, a UART bridge with only TXD connected, a clock and a data line with the same label, a quad flash whose IO2 and IO3 are not on the controller's lines.

**Why it matters.** A missing line is often a deleted wire or a mismatched label (`SPI_MISO` vs `SPI1_MISO`) that leaves both halves as one-pin nets; a merged pair is a duplicated label. Either way the interface cannot work, and the netlist looks tidy because every pin is still connected to something.

**Example.** A flash on QSPI where the IO2/IO3 labels were renamed `WP`/`HOLD` on the memory sheet: the controller's `QSPI_IO2`/`QSPI_IO3` end on one-pin nets and quad reads return garbage; single-SPI mode works, so the mistake survives the first bring-up.

**How to check.** SPI slaves that share a clock or data net form a bus. When none of the slaves in it has a clock, data input or data output that reaches another part, and at least one leaves the pin open, the bus lacks that line: one finding names all the open pins. When another slave does have the line, `SER-6` reports the device instead. A UART chip or CAN transceiver is reported when one of TX and RX is connected and the other open. A quad flash is reported when the controller has an open pin named or labelled as line 2 or 3 of a quad port (`QSPI_IO2`), and the flash's IO2 or IO3 is open or only on a resistor or a rail. A net with two lines of one device is a short; data in and data out on one net is a three-wire bus and is reported only when two pins of one controller are there too. Not reported: pins with a no-connect flag, inputs held by a resistor, the data output of a daisy chain, and slaves whose chip select nothing drives. A missing line is an estimate, as the pin may be left open on purpose. CANH and CANL are not looked at here; both on one net is `SHORT-12`.

**Fix.** Rename the label, add the missing wire; if a line is really unused (write-only SPI display), mark the pin no-connect so the intent is visible.

**References.** Wikipedia, Serial Peripheral Interface "Operation".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-5` reports on it.

### `ser-5_incomplete_buses`

<div class="berc-sheet" markdown>
![The test schematic ser-5_incomplete_buses](../../assets/schematics/ser-5_incomplete_buses.svg#only-light){ width="2542" }
![The test schematic ser-5_incomplete_buses](../../assets/schematics/ser-5_incomplete_buses-dark.svg#only-dark){ width="2542" }
</div>

```text
  error      SER-5 #9gn     /SPI2_DATA joins the data input and data output of one bus: U4.3 (SDI) and U4.4 (SDO) meet U1.28 (PB4) and U1.29 (PB5) of the controller
                            net /SPI2_DATA, pin U4.3, pin U4.4
                            related: pin U1.28, pin U1.29
                            fix: give each line a net of its own: one label was copied without changing its name
  error      SER-5 #j8m     U5.3 (~{WP}/IO_{2}) and U5.7 (~{HOLD}/~{RESET}/IO_{3}) and U1.17 (PB2) and U1.18 (PA8) do not meet: the quad data lines of the controller end without the flash, so only single-bit reads work (estimate)
                            pin U1.17, pin U1.18, pin U5.3, pin U5.7
                            U1.17 (PB2) and U1.18 (PA8) = meant to be used (assumed a bus pin without a no-connect flag is in use)
                            fix: give both ends of each line one label
  error      SER-5 #hd0     the SPI bus of U2 and U3 has no data line to the controller (MISO): U2.4 (SDO) and U3.4 (SDO) meets no pin of the controller (estimate)
                            pin U2.4, pin U3.4
                            related: part U2, part U3
                            U2.4 (SDO) and U3.4 (SDO) = meant to be used (assumed a bus pin without a no-connect flag is in use)
                            fix: connect the line, or look for a label with another name; a no-connect flag says that it is not used
  error      SER-5 #418     U6.3 (RXD) reaches no other part, while U6.2 (TXD) is connected: the serial link works one way only (estimate)
                            pin U6.3
                            related: pin U6.2
                            U6.3 (RXD) = meant to be used (assumed a bus pin without a no-connect flag is in use)
                            fix: connect the pin, or put a no-connect flag on it if the link is one-way on purpose
```

SER-5 also fires on the test schematics of other checks: `bkf-1_switched_domain`, `boot-9_loaded_straps`, `drv-13_switched_ground`, `leak-2_pins_into_other_domains`, `lvl-11_loaded_shifters`, `lvl-5_one_way_signals`, `mux-4_reset_pin_as_gpio`.

<!-- berc:generated-end -->

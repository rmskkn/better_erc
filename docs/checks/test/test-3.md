# `TEST-3` All harness connector pins self-testable

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on `NET-10`, `NET-12`, `CFG-2` |

<!-- berc:facts-end -->

**Looks at.** Harness connectors (project), what each pin reaches (`NET-10`), MCU pin functions (`NET-12`).

**What it catches.** Pins of a harness or field connector that the board itself cannot drive or read: no path from the pin to an MCU GPIO, ADC input or transceiver, so a loopback plug cannot test it.

**Why it matters.** Connector pins are where boards fail: bent contacts, cracked solder joints, ESD-damaged protection. If every pin reaches something the firmware can drive or read, a passive loopback plug turns production test into a firmware run, and field units can self-test. A pin the board cannot see needs a fixture with instruments, or is never tested.

**Example.** A production test uses a loopback harness on the field connector: TX to RX, RTS to CTS, MOSI to MISO, one IO to another, each pair driven at every level and read back by the partner. Pins that only feed a passive divider or a connector-to-connector pass-through fall out of that test.

**How to check.** Mark harness connectors in the project (`CFG-2`), then follow each pin through series resistors, protection, translators and buffers (`NET-10`) to a pin the MCU can use as input or output (`NET-12`); report pins with no such path.

**Fix.** Route an observing path (a GPIO through a resistor, an ADC divider) to pins that lack one, or pair them in the pinout so a loopback plug joins an output to an input.

**References.** XJTAG DFT "Extend 1149.x testing through connectors" (loopbacks for signals the tester cannot reach).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

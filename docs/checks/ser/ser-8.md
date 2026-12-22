# `SER-8` UART flow control mis-paired

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-12 |

**Data it needs:** graph, part classes, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The RTS and CTS pins at both ends of a UART link, from the vendor's pin data or the pin names and electrical types, over series resistors, jumpers, switches and translators.

**What it catches.** A flow control line between two ICs with only RTS pins on it, or only CTS pins, also through a series resistor or a level shifter.

**Why it matters.** Hardware flow control is crossed like TX/RX: RTS is an output saying "I can receive", CTS an input that gates the transmitter. CTS-to-CTS leaves both inputs undriven; depending on the pull, a side never transmits (CTS seen high, "not clear") or transmits into a full FIFO and drops bytes, which looks like a firmware bug at high baud rates only.

**Example.** An nRF52840 talking HCI to a CP2102N with hardware flow control: the CP2102N's `RTS` is an active-low output that rises when its RX FIFO reaches 448 bytes. Wired to the nRF's `RTS` instead of `CTS`, the nRF ignores it, overruns the bridge at 1 Mbaud and loses bytes during long transfers only.

**How to check.** better_erc (`erc_checks/src/ser/ser_8.rs`) follows the lines as `SER-1` does. An MCU's pin counts by the RTS or CTS of the UART that its TX and RX lines to the same part can use (`NET-12`); the CTS pin of another UART is a plain output there. Modems often name RTS and CTS from the host's side, where RTS goes to RTS. The pin of an IC other than an MCU therefore counts only when its electrical type agrees with its name: RTS an output, CTS an input. A line with a connector or another possible driver on two CTS pins is not judged, nor is a CTS left open.

**Fix.** Cross RTS and CTS; pull unused CTS inputs to their active level if flow control is off.

**References.** CP2102N §4.3.7 (Hardware Handshaking); Wikipedia, RS-232 "RTS, CTS, and RTR"; Wikipedia, UART.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-8` reports on it.

### `ser-8_flow_control_not_crossed`

<div class="berc-sheet" markdown>
![The test schematic ser-8_flow_control_not_crossed](../../assets/schematics/ser-8_flow_control_not_crossed.svg#only-light){ width="3924" }
![The test schematic ser-8_flow_control_not_crossed](../../assets/schematics/ser-8_flow_control_not_crossed-dark.svg#only-dark){ width="3924" }
</div>

```text
  error      SER-8 #2yj     UART CTS meets CTS: U1.11 (PA0) and U2.6 (~{CTS}) both listen, and no RTS drives the line
                            net /LINK1_C, part U1, part U2
                            related: pin U1.11, pin U2.6
                            U1.11 (PA0) = CTS (vendor MCU pin data)
                            U2.6 (~{CTS}) = CTS (sch ser-8_flow_control_not_crossed.kicad_sch)
                            fix: cross the flow control: RTS of one part to CTS of the other
  error      SER-8 #atm     UART RTS meets RTS: U1.12 (PA1) and U2.5 (~{RTS}) both drive the line, and no CTS listens
                            net /LINK1_R, part U1, part U2
                            related: pin U1.12, pin U2.5
                            U1.12 (PA1) = RTS (vendor MCU pin data)
                            U2.5 (~{RTS}) = RTS (sch ser-8_flow_control_not_crossed.kicad_sch)
                            fix: cross the flow control: RTS of one part to CTS of the other
  error      SER-8 #9mx     UART RTS meets RTS: U7.5 (UART1_RTS) and U8.5 (~{RTS}) both drive the line, and no CTS listens
                            net /LINK5_R, net /LINK5_R_MCU, part U7, part U8
                            related: pin U7.5, pin U8.5
                            U7.5 (UART1_RTS) = RTS (derived the function in the pin's name)
                            U8.5 (~{RTS}) = RTS (sch ser-8_flow_control_not_crossed.kicad_sch)
                            fix: cross the flow control: RTS of one part to CTS of the other
```

<!-- berc:generated-end -->

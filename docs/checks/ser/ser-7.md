# `SER-7` CAN TX and RX crossed between MCU and transceiver

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-12 |

**Data it needs:** graph, part classes, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The `TXD` and `RXD` pins of CAN transceivers, and the CAN functions of the controller pins they reach, from the vendor's pin data or the pin names.

**What it catches.** An MCU's `CAN_TX` wired to the transceiver's `RXD` (and `CAN_RX` to `TXD`), crossed as if it were a UART.

**Why it matters.** Unlike UART, the controller and the transceiver are not peers: the transceiver's `TXD` is an input that takes the controller's TX, its `RXD` an output to the controller's RX. Crossed, the MCU drives the transceiver's output and listens to nothing; with `TXD` floating the transceiver sits recessive (its internal pull-up) and the node is silent. Designers used to UART cross them out of habit.

**Example.** An STM32G0B1 `FDCAN1_TX` (PB9) to a TCAN1042 `RXD` pin: two outputs fight on one net, the controller never sees its own frames back and goes bus-off. B153A's SBU modes show how easy this is to get wrong on paper: the mode table on the MCU sheet (SBU1 = FDCAN1_RX, SBU2 = FDCAN1_TX) had to be corrected at the 5 Oct 2026 review.

**How to check.** better_erc (`erc_checks/src/ser/ser_7.rs`) takes each IC with `CANH` and `CANL` pins as a transceiver and follows its `TXD` and `RXD` through series resistors, jumpers and isolators to the controller. The controller's pin has the CAN functions of the vendor's data (`NET-12`); for a part without data, its names decide (`CAN1_TX`, `TXCAN`). A `TXD` on a pin that can only be CAN RX, or an `RXD` on a pin that can only be CAN TX, is a finding. A line that reaches several controller pins, and a pin with both functions or none, are not judged; a pin without any CAN function is `MUX-2`'s.

**Fix.** Uncross them. Label the transceiver side `CAN_TXD`/`CAN_RXD` with the same names as the controller.

**References.** TCAN1042H §9.3.5 (floating terminals, TXD pull-up), §9.3.7 (digital inputs and outputs); SLOA101 §5 (Figure 6, node structure).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-7` reports on it.

### `ser-7_can_lines_crossed`

<div class="berc-sheet" markdown>
![The test schematic ser-7_can_lines_crossed](../../assets/schematics/ser-7_can_lines_crossed.svg#only-light){ width="1085" }
![The test schematic ser-7_can_lines_crossed](../../assets/schematics/ser-7_can_lines_crossed-dark.svg#only-dark){ width="1085" }
</div>

```text
  error      SER-7 #977     CAN lines crossed: U3.1 TXD goes to U1.19 PB0, which is CAN RX; U3.4 RXD goes to U1.20 PB1, which is CAN TX
                            net /CAN2_RXD, net /CAN2_TXD, part U1, part U3
                            related: pin U1.19, pin U1.20, pin U3.1, pin U3.4
                            fix: connect TX to TXD and RX to RXD: a CAN transceiver's TXD is an input
  error      SER-7 #vxr     CAN lines crossed: U6.1 TXD goes to U5.4 CAN_RX, which is CAN RX; U6.4 RXD goes to U5.3 CAN_TX, which is CAN TX
                            net /CAN3_A, net /CAN3_B, part U5, part U6
                            related: pin U5.3, pin U5.4, pin U6.1, pin U6.4
                            fix: connect TX to TXD and RX to RXD: a CAN transceiver's TXD is an input
```

SER-7 also fires on the test schematics of other checks: `lvl-14_channel_directions`.

<!-- berc:generated-end -->

# `SER-20` RS-232 levels straight into MCU pins

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-10 |

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** Connectors that say RS-232 in their value, symbol or footprint, 9-pin D-subs (DE-9, DB-9), and the MCU pins their contacts reach over resistors, ferrites, fuses and ties.

**What it catches.** An RS-232 connector whose contacts reach pins of an MCU, SoC or FPGA through nothing but resistors, ferrites, fuses or ties, with no RS-232 transceiver.

**Why it matters.** RS-232 uses inverted levels of ±5 V to ±15 V (receivers must take ±25 V). Into an MCU pin the negative half forward-biases its ESD diode to ground and the positive half to the rail, latch-up and damaged pins follow, and the logic is inverted anyway: a TTL UART reads RS-232 idle (negative) as a continuous break.

**Example.** A "debug UART on the DE-9" of an industrial board, wired to the STM32's USART2 with a 1 kΩ in series: it works with a 3.3 V USB-TTL cable and burns PA3 the day someone plugs in a real PC serial port. A MAX3232 (3 to 5.5 V, two drivers and receivers, receiver input resistance specified over ±3 V to ±25 V) is the usual cure.

**How to check.** better_erc (`erc_checks/src/ser/ser_20.rs`) follows each contact of a connector marked RS-232 to MCU pins (`NET-10`). A 9-pin D-sub without that mark may carry CAN or something else. It counts only when its pins 2 and 3 reach pins of one MCU that can be the TX and RX of one UART, and the finding is then an estimate. Not judged: a connector that says TTL or CMOS, a line with a series resistance of 10 kΩ or more, and a line with a series resistor and a diode or Zener clamp to a rail or ground, as in a receiver built without a transceiver. The 10 kΩ is a chosen value: it keeps the current from 15 V near 1 mA.

**Fix.** An RS-232 transceiver (MAX3232 class) between connector and MCU; or mark the connector as TTL and use a type that a PC serial cable does not fit.

**References.** MAX3232 §6.6 (driver output), §6.7 (receiver input resistance, ±25 V); TIA-232-F; Wikipedia, RS-232 "Voltage levels".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SER-20"]`, or for one run with `--set SER-20.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SER-20.protecting_resistor` | 10000 ohm | the least series resistance that counts as protection of the MCU's pin, as in a receiver without a transceiver |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-20` reports on it.

### `ser-20_rs232_into_mcu`

<div class="berc-sheet" markdown>
![The test schematic ser-20_rs232_into_mcu](../../assets/schematics/ser-20_rs232_into_mcu.svg#only-light){ width="3900" }
![The test schematic ser-20_rs232_into_mcu](../../assets/schematics/ser-20_rs232_into_mcu-dark.svg#only-dark){ width="3900" }
</div>

```text
  error      SER-20 #re3    RS-232 port J1: J1.2 and J1.3 go to U1.13 (PA2) and U1.14 (PA3) without a transceiver; its levels go below ground and above the supply of the pins, and are inverted (estimate)
                            part J1, part U1
                            related: net /MCU1_A, net /MCU1_B, net /PORT1_A, net /PORT1_B, part R1, part R2, pin J1.2, pin J1.3, pin U1.13, pin U1.14
                            J1 port = a DE-9 with a UART on pins 2 and 3 (assumed a DE-9 with a UART is an RS-232 port)
                            fix: an RS-232 transceiver between the connector and the MCU, or a connector no serial cable fits, marked as TTL
  error      SER-20 #w8d    RS-232 port J3: J3.1 (Pin_1) and J3.2 (Pin_2) go to U1.29 (PA9) and U1.32 (PA10) without a transceiver; its levels go below ground and above the supply of the pins, and are inverted
                            part J3, part U1
                            related: net /PORT3_A, net /PORT3_B, pin J3.1, pin J3.2, pin U1.29, pin U1.32
                            J3 port = RS-232 (derived the connector's value or symbol says RS-232)
                            fix: an RS-232 transceiver between the connector and the MCU, or a connector no serial cable fits, marked as TTL
```

<!-- berc:generated-end -->

# `SER-11` RS-485 DE / ~RE without a pull to the receive state

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-9 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The DE and ~RE pins of RS-485 transceivers, the pulls on their nets and inside the transceiver, what else drives the net, and the reset state of the controller's pin where the part data give it.

**What it catches.** A DE or ~RE net that only an MCU, SoC or FPGA pin sets, with no resistor to ground or one that is too weak, or with a pull-up instead. A net with only ~RE on it is a warning: the receiver goes deaf, but the bus stays free. A pull-down on the board or in the transceiver counts when it is `max_inner_pull` or stronger, and so does one of no stated strength. The default of 100 kΩ is a chosen value: ten times the 10 kΩ that the THVD1450 datasheet recommends at most.

**Why it matters.** During reset, boot and firmware updates the MCU pin is an input; a floating DE can turn the driver on and a half-duplex node then holds the whole bus, so every other node on the line stops talking while one board reboots. Internal pulls are too weak to rely on (THVD1450: 2 MΩ). The pin may also be driven by something other than the application: a ROM bootloader sets up its own UART pins while scanning for a host.

**Example.** The ST ROM bootloader of the STM32G0B1 drives PA9 (its USART1_TX) while it runs. A DE on that pin keys the RS-485 driver for the whole firmware update. A THVD1450 with DE on a plain GPIO and no resistor shows the simple case: its 2 MΩ internal pull-down loses against a few pF of coupling from the adjacent TX trace.

**How to check.** For each net with such a pin (`NET-7`): no DC path of up to `max_inner_pull` to a ground, a controller's pin on it, and nothing else that may set it (a gate, a transistor, a switch, a connector). The pin's reset state comes from the part data (`NET-9`); without data it is taken for an input without a pull, and the finding is an estimate. Whether a ROM bootloader drives the pin is not checked.

**Fix.** A 1-10 kΩ pull-down on DE (and on ~RE, which tied with DE gives receive at low); keep DE off pins the ROM bootloader uses (AN2606 lists them per part).

**References.** THVD1450 pin functions (DE 2-MΩ internal pull-down), §12.1 item 6 (1-10 kΩ pulls on enable lines); AN2606 §50.1 Table 111 (STM32G0B1: PA9 USART1_TX).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SER-11"]`, or for one run with `--set SER-11.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SER-11.max_inner_pull` | 100000 ohm | the largest pull-down that holds the pin, on the board or inside the transceiver |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-11` reports on it.

### `ser-11_rs485_enable_pulls`

<div class="berc-sheet" markdown>
![The test schematic ser-11_rs485_enable_pulls](../../assets/schematics/ser-11_rs485_enable_pulls.svg#only-light){ width="3786" }
![The test schematic ser-11_rs485_enable_pulls](../../assets/schematics/ser-11_rs485_enable_pulls-dark.svg#only-dark){ width="3786" }
</div>

```text
  error      SER-11 #2p8    RS-485 U1.2 (~{RE}) and U1.3 (DE) on /DE1 is set by U10.3 (PA0) only, without a pull-down: the driver may turn on and hold the bus while the controller is in reset (estimate)
                            net /DE1, part U1
                            related: pin U1.2, pin U1.3, pin U10.3
                            U10.3 (PA0) in reset = an input without a pull (assumed a controller's pin floats from reset until firmware sets it)
                            U1.3 (DE) internal pull = down, 2 MΩ (partdb builtin:ti/thvd1450.toml THVD1450)
                            U1.2 (~{RE}) internal pull = up, 2 MΩ (partdb builtin:ti/thvd1450.toml THVD1450)
                            fix: 1-10 kΩ from /DE1 to the ground of U1, so it receives until firmware takes over
  error      SER-11 #645    RS-485 U3.3 (DE) on /DE3 is set by U10.5 (PA2) only, and is pulled up: the driver holds the bus while the controller is in reset (estimate)
                            net /DE3, part U3
                            related: pin U3.3, pin U10.5
                            U10.5 (PA2) in reset = an input without a pull (assumed a controller's pin floats from reset until firmware sets it)
                            U3.3 (DE) internal pull = down, 2 MΩ (partdb builtin:ti/thvd1450.toml THVD1450)
                            fix: 1-10 kΩ from /DE3 to the ground of U3, so it receives until firmware takes over
  error      SER-11 #bnn    RS-485 U7.3 (DE) on /DE7 is set by U11.3 (PA0) only, with a pull-down of only 1 MΩ: the driver may turn on and hold the bus while the controller is in reset (estimate)
                            net /DE7, part U7
                            related: pin U7.3, pin U11.3
                            U11.3 (PA0) in reset = an input without a pull (assumed a controller's pin floats from reset until firmware sets it)
                            U7.3 (DE) internal pull = down, 2 MΩ (partdb builtin:ti/thvd1450.toml THVD1450)
                            fix: 1-10 kΩ from /DE7 to the ground of U7, so it receives until firmware takes over
  warning    SER-11 #gcn    RS-485 U5.2 (~{RE}) on /RE5 is set by U10.6 (PA3) only, without a pull-down: the receiver may be off while the controller is in reset (estimate)
                            net /RE5, part U5
                            related: pin U5.2, pin U10.6
                            U10.6 (PA3) in reset = an input without a pull (assumed a controller's pin floats from reset until firmware sets it)
                            U5.2 (~{RE}) internal pull = up, 2 MΩ (partdb builtin:ti/thvd1450.toml THVD1450)
                            fix: 1-10 kΩ from /RE5 to the ground of U5, so it receives until firmware takes over
```

SER-11 also fires on the test schematics of other checks: `ser-23_bus_ground`.

<!-- berc:generated-end -->

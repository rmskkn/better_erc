# `SHORT-6` Inputs shorted to ground or power without a resistor

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | easy, depends on netlist (NET-7 to tell configurable pins |

**Missing:** inputs of parts with configurable IO (`NET-7`).

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Pin types, which pins can become outputs.

**What it catches.** An input or IO pin tied straight to a rail or ground with no resistor in between.

**Why it matters.** For a fixed-function CMOS input, a hard tie is fine. For a pin that can be an output (an MCU GPIO, an FPGA user IO, a boundary-scan pin, a configuration pin that is driven during boot), a hard tie becomes a short the moment the pin drives the opposite level: firmware sets it as output, the boot ROM toggles it, a JTAG EXTEST drives it. The pin's driver then sources 30-100 mA into the rail until it fails.

**Example.** An unused STM32 GPIO tied to GND "so it does not float". A later firmware maps an LED to that pin and drives it high: the pin sinks its short-circuit current, the port's IO current budget is gone, and the pin is degraded.

**How to check.** Pins of IO or bidirectional type, or input pins of parts with configurable IO (`NET-7`), whose net is a rail or ground with no series resistor (`NET-10`). A sense, set-point or discharge net named after its rail (`VIO_S`, `VIO_SP`, `VIO_DISCH`) is no rail: an ADC input on a divider or a DAC output there is the design. Such a name makes a rail again with a power pin, power symbol or regulator on the net. A net named like a rail that logic outputs alone drive is a signal (`SW_5V` from a GPIO, `USB_VBUS` from a hub's `PRTPWR`), unless a power pin is on it or a regulator drives it.

**Fix.** Tie through 1-10 kΩ, or leave the GPIO unconnected and configure it as analog or output-low in firmware (`LEAK-3`).

**References.** Toshiba unused inputs (pins that can become outputs go through a resistor, never directly); TI SN74ACT17 datasheet SCASE32 §8.2.1.2 "Input Considerations" ([ti.com](https://www.ti.com/document-viewer/lit/html/SCASE32/GUID-A567F4CC-73D6-49DC-9BFF-14FD2C01A872)); SDYA009 §3 "Unused Inputs"; SCBA004 §5.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SHORT-6` reports on it.

### `short-6_io_tied_to_rail`

<div class="berc-sheet" markdown>
![The test schematic short-6_io_tied_to_rail](../../assets/schematics/short-6_io_tied_to_rail.svg#only-light){ width="1180" }
![The test schematic short-6_io_tied_to_rail](../../assets/schematics/short-6_io_tied_to_rail-dark.svg#only-dark){ width="1180" }
</div>

```text
  error      SHORT-6 #8kk   U1.3 (PA0, bidirectional) is tied straight to the ground GND: a short when it drives the other level
                            net GND, part U1, pin U1.3
                            fix: tie through 1-10 kΩ, or leave it open and set it to analog or output-low in firmware (LEAK-3)
```

### `short-6_logic_driven_names`

<div class="berc-sheet" markdown>
![The test schematic short-6_logic_driven_names](../../assets/schematics/short-6_logic_driven_names.svg#only-light){ width="723" }
![The test schematic short-6_logic_driven_names](../../assets/schematics/short-6_logic_driven_names-dark.svg#only-dark){ width="723" }
</div>

```text
  error      SHORT-6 #ex9   U1.4 (PA1, bidirectional) is tied straight to the rail /+5V0_X: a short when it drives the other level
                            net /+5V0_X, part U1, pin U1.4
                            fix: tie through 1-10 kΩ, or leave it open and set it to analog or output-low in firmware (LEAK-3)
```

### `short-6_sense_nets`

<div class="berc-sheet" markdown>
![The test schematic short-6_sense_nets](../../assets/schematics/short-6_sense_nets.svg#only-light){ width="718" }
![The test schematic short-6_sense_nets](../../assets/schematics/short-6_sense_nets-dark.svg#only-dark){ width="718" }
</div>

```text
  error      SHORT-6 #7v2   U1.6 (PA3, bidirectional) is tied straight to the rail +3V3: a short when it drives the other level
                            net +3V3, part U1, pin U1.6
                            fix: tie through 1-10 kΩ, or leave it open and set it to analog or output-low in firmware (LEAK-3)
  error      SHORT-6 #5rk   U2.3 (PA0, bidirectional) is tied straight to the rail /+5V_S: a short when it drives the other level
                            net /+5V_S, part U2, pin U2.3
                            fix: tie through 1-10 kΩ, or leave it open and set it to analog or output-low in firmware (LEAK-3)
```

SHORT-6 also fires on the test schematics of other checks: `ana-20_analog_input_rating`, `ana-26_switch_supply`, `ana-2_clock_beside_analog`, `boot-6_blocked_bootloader`, `boot-8_waiting_hubs`, `err-1_errata_in_the_circuit`, `mem-4_flash_control_pins`, `mux-8_tolerant_pins`, `rf-7_module_antenna`, `ser-19_chip_select_pull_up`, `ser-2_chip_select_grounded`, `ser-6_device_left_out`, `usb-20_dead_battery`, `wire-5_signal_named_like_rail`, `wire-5_stacked_pin`.

<!-- berc:generated-end -->

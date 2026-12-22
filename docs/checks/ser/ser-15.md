# `SER-15` CAN transceiver STB, S or EN pin floating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-9 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The mode pins of CAN transceivers (STB, S, EN, RS, SILENT), what sets their nets, and, from the part data, the pin's internal pull, what the datasheet says of an open pin, and the reset state of the controller's pin.

**What it catches.** A mode pin that nothing sets, unless the transceiver pulls it to normal mode itself or its datasheet allows it open without naming a pull to another mode; and a mode pin that only a controller's pin sets, with no pull outside or inside the transceiver.

**Why it matters.** Internal pulls choose the safe mode, which is usually not the working one: the TCAN1042 pulls STB up into standby, where the driver is off and only the wake-up receiver runs. A floating mode pin with no internal pull (the SN65HVD230's RS pin selects high speed, slope control or listen-only by its level) sits at whatever leakage decides. The node receives nothing or transmits nothing, and the symptom looks like wrong bit timing.

**Example.** A TCAN1042 with STB left open on the schematic because "the reference design has it grounded": the transceiver stays in standby, RXD shows only the wake pattern filter, the MCU never sees a frame.

**How to check.** Find the transceivers by their CANH and CANL pins (`NET-7`). An open mode pin without part data is reported as an estimate. One driven by a controller is reported only when the part data describe the pin and name no pull, and the controller's pin holds no level in reset (`NET-9`). A pin with a resistor, a gate, a transistor, a switch or a connector on its net is quiet.

**Fix.** Tie the mode pin to the working level (STB to GND, RS to GND for high speed) or drive it from a GPIO with a pull to the level wanted during reset.

**References.** TCAN1042H §9.3.5 (Floating Terminals), §9.4.3 (Standby Mode); SN65HVD230 §10.4 (Device Functional Modes).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-15` reports on it.

### `ser-15_can_mode_pins`

<div class="berc-sheet" markdown>
![The test schematic ser-15_can_mode_pins](../../assets/schematics/ser-15_can_mode_pins.svg#only-light){ width="3896" }
![The test schematic ser-15_can_mode_pins](../../assets/schematics/ser-15_can_mode_pins-dark.svg#only-dark){ width="3896" }
</div>

```text
  error      SER-15 #c9w    CAN transceiver mode pin U1.8 (STB) is open: its internal pull-up holds it high, so the transceiver never enters normal mode
                            part U1, pin U1.8
                            U1.8 (STB) when open = pulled up inside (partdb builtin:ti/tcan1044v.toml TCAN1044V)
                            fix: tie the pin to ground, or drive it from a controller's pin with a pull to the level wanted in reset
  error      SER-15 #tb9    CAN transceiver mode pin U5.8 (Rs) is set by U10.5 (PA2) only, without a pull: its mode is undefined while the controller is in reset (estimate)
                            part U5, pin U5.8
                            related: pin U10.5
                            U5.8 (Rs) when open = not held (assumed the part data of the pin state no internal pull)
                            U10.5 (PA2) in reset = an input without a pull (assumed a controller's pin floats from reset until firmware sets it)
                            fix: a pull to the level wanted in reset, such as 10 kΩ
  error      SER-15 #d6m    CAN transceiver mode pin U7.8 (Rs) is open: the transceiver's mode is left to leakage or an internal bias (estimate)
                            part U7, pin U7.8
                            U7.8 (Rs) when open = not held in normal mode (assumed an open mode pin without data)
                            fix: tie the pin to ground, or drive it from a controller's pin with a pull to the level wanted in reset
```

<!-- berc:generated-end -->

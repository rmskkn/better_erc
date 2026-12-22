# `MUX-4` GPIO on a pin that is NRST, BOOT or another reset-time function by default

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-12, IMP-9 |

**Missing:** reset and boot pins of MCUs other than STM32.

**Data it needs:** graph, part classes, values, rails, pin roles, pin functions, signal following.

<!-- berc:facts-end -->

**Looks at.** The vendor's pin data of STM32 MCUs: the GPIOs that are the reset input or a boot pin with the option bytes as delivered, and what the schematic puts on their nets. Other MCUs are not judged.

**What it catches.** A pin used as a plain GPIO although at reset (and with factory option bytes) it is the reset input, a boot pin or another function that the firmware cannot take over before it matters.

**Why it matters.** On the STM32G0 the pin `PF2-NRST` is the reset input/output as delivered (AN5096 §1.3.2); it becomes PF2 only after `NRST_MODE` in the option bytes is changed (RM0444 §3.7.8), and even then the pin must rise above VIH(NRST) at power-on or the chip never leaves power-on reset (RM0444 §7.3.17). A pull-down on it, or a load that pulls it low, holds the MCU in reset.

**Example.** A board uses PF2 of an STM32G0B1 as the reset output for a USB hub, with 10 kΩ to GND. The library symbol says plain `PF2`. In factory state PF2 is the MCU's NRST: the pull-down fights the internal pull-up of about 40 kΩ (AN4899 §6.7), and flashing and booting fail. The hub reset belongs on a plain GPIO, and a symbol pin named `PF2-NRST` makes the clash visible.

**How to check.** better_erc (`erc_checks/src/mux/mux_4.rs`) takes the pins from the vendor's data (`NET-12`), so a symbol that says only `PF2` does not hide one. A GPIO that is the reset input is a finding when one of these holds:

- Resistors to ground of `pull_down_max` or less (50 kΩ) hold the net, or the net is ground, with nothing that pulls it up.
- It lights an LED to ground, with nothing that pulls it up.
- The schematic chooses another alternate function for the pin.
- The net goes to a chip select, address, direction or clock pin of another part.

A capacitor, a button, a header or the reset pin of another part belongs on a reset input and is not reported. A GPIO that is BOOT0 is a finding when the receive output of a CAN, RS-485 or RS-232 transceiver drives it, because that output is high while the bus is idle. A BOOT0 pin pulled high is `BOOT-3`.

The check reads the option bytes as delivered. A design that programs them in production waives the finding.

**Fix.** Use another pin; if the pin must be a GPIO, program the option bytes in production and keep its load compatible with the reset function at power-on.

**References.** RM0444 §3.7.8, §7.3.17; AN5096 §1.3.2; STM32G0B1 Table 12.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."MUX-4"]`, or for one run with `--set MUX-4.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `MUX-4.pull_down_max` | 50000 ohm | largest resistance to ground that keeps a reset input from reading high against its internal pull-up (25 kΩ to 55 kΩ on an STM32's NRST) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MUX-4` reports on it.

### `mux-4_reset_pin_as_gpio`

<div class="berc-sheet" markdown>
![The test schematic mux-4_reset_pin_as_gpio](../../assets/schematics/mux-4_reset_pin_as_gpio.svg#only-light){ width="2342" }
![The test schematic mux-4_reset_pin_as_gpio](../../assets/schematics/mux-4_reset_pin_as_gpio-dark.svg#only-dark){ width="2342" }
</div>

```text
  error      MUX-4 #349     U5.61 PB8-BOOT0 is driven by the receive output U10.4 RXD, high while the bus is idle: the pin is BOOT0 as delivered and high at reset, so the chip does not start from its flash
                            net /CAN_RX, pin U5.61
                            related: pin U10.4
                            U5.61 PB8-BOOT0 as delivered = BOOT0, read at reset (vendor MCU pin data)
                            U10.4 RXD drive = push-pull output (sch mux-4_reset_pin_as_gpio.kicad_sch)
                            fix: move the signal to a pin that is not read at reset, or take BOOT0 from the option bytes in production
  error      MUX-4 #m1s     U4.7 PG10-NRST is set to RCC_MCO: the pin is the chip's reset input as delivered
                            net /CLK_OUT, pin U4.7
                            U4.7 PG10-NRST as delivered = the reset input (vendor MCU pin data)
                            U4.7 PG10-NRST function = RCC_MCO (derived alternate function chosen in the schematic)
                            fix: move the signal to a plain GPIO; else change the option bytes in production and let the pin rise at power-on
  error      MUX-4 #xdh     U2.10 PF2 goes to U9.1 ~{CS}, a chip select: the pin is the chip's reset input as delivered
                            net /FLASH_CS, pin U2.10
                            related: pin U9.1
                            U2.10 PF2 as delivered = the reset input (vendor MCU pin data)
                            U9.1 ~{CS} use = a chip select (derived pin name `~{CS}` on a memory)
                            fix: move the signal to a plain GPIO; else change the option bytes in production and let the pin rise at power-on
  error      MUX-4 #01v     U1.10 PF2 is pulled to /GND by R1 (10 kΩ): the pin is the chip's reset input as delivered
                            net /HUB_RESET, pin U1.10
                            related: net /GND, part R1
                            U1.10 PF2 as delivered = the reset input (vendor MCU pin data)
                            resistance to /GND = 10 kΩ (derived sum of the resistors to ground)
                            fix: move the signal to a plain GPIO; else change the option bytes in production and let the pin rise at power-on
  error      MUX-4 #8zn     U3.10 PF2 drives LED D1 to /GND: the pin is the chip's reset input as delivered
                            net /STATUS, pin U3.10
                            related: net /GND, part D1
                            U3.10 PF2 as delivered = the reset input (vendor MCU pin data)
                            D1 class = LED (derived class from the library symbol)
                            fix: move the signal to a plain GPIO; else change the option bytes in production and let the pin rise at power-on
```

<!-- berc:generated-end -->

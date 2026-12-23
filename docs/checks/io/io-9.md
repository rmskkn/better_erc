# `IO-9` Pins a part drives in its non-firmware modes

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-10, NET-12, CFG-2 |

**Missing:** contention with another output, factory-test and fault states, inputs without a pull, MCUs other than STM32G0B1, G0C1, G474, H725 and H743.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data. **Folds in:** [`IO-3`](io-3.md).

<!-- berc:facts-end -->

**Looks at.** The pins that the ROM bootloader of an MCU drives high while it looks for a host (part data, for the families that have it), the resistors that hold their nets low, and the control inputs on those nets: enables, resets, selects, modes, write protects, gates and bases.

**What it catches.** A control input that a resistor holds low until firmware runs, on a pin that the ROM bootloader drives high. The pull-down states the level the board wants without firmware, and the bootloader overrides it.

**Why it matters.** A ROM bootloader configures the interfaces it listens on: the STM32G0B1's enables USART1-3, I2C1-3, SPI1-2, FDCAN1 and USB, with USART TX pins as push-pull outputs with pull-ups (AN2606 Table 112). The board's firmware may keep those pins in a safe state, but during a ROM update there is no firmware, and whatever hangs on a TX pin sees a high.

**Example.** On a board with an STM32G0B1, PA9 selects a USB data switch for a connected device, with a pull-down for "connected". PA9 is USART1_TX of the G0B1 ROM bootloader, which drives it high while it runs, so every firmware update through the ROM disconnects that device's USB data.

**How to check.** For each pin in the part data that the bootloader drives high, better_erc takes a net that resistors hold low and that no resistor pulls up, and lists the control inputs of other parts there or behind a series resistor that still leaves them a high level. Only the resistance ahead of the pull-down divides the level: with the pull-down at the pin, a series resistor on to a gate takes nothing off it. `high_min` is the high threshold of a CMOS input, 0.7 of its supply (DS12110 Table 50). Not covered: a pin that fights another output, an input without a pull (`IO-3`), the pins of a factory test or of a fault state, and controllers without this part data.

**Fix.** Move the control to a pin the ROM leaves alone, or make the bootloader's level the harmless one.

**References.** AN2606 §4.3, Table 112; STM32G0B1 datasheet §3.5 (bootloader configures GPIOs out of high-Z) [st.com/stm32g0b1re.pdf](https://www.st.com/resource/en/datasheet/stm32g0b1re.pdf).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."IO-9"]`, or for one run with `--set IO-9.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `IO-9.high_min` | 0.7 | the share of the bootloader's high level that must be left at an input, behind series resistors, for it to read high |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only IO-9` reports on it.

### `io-9_bootloader_outputs`

<div class="berc-sheet" markdown>
![The test schematic io-9_bootloader_outputs](../../assets/schematics/io-9_bootloader_outputs.svg#only-light){ width="2932" }
![The test schematic io-9_bootloader_outputs](../../assets/schematics/io-9_bootloader_outputs-dark.svg#only-dark){ width="2932" }
</div>

```text
  error      IO-9 #r8n      R2 and R3 hold Q1.1 (G) low until firmware runs, but the ROM bootloader of U1 drives U1.39 (PD1) high on FDCAN1 while it looks for a host
                            net /GATE_DRV, pin U1.39
                            related: part R2, part R3, part U1, pin Q1.1
                            U1.39 in the ROM bootloader = driven high (datasheet AN2606 table 112 p. 272, TX push-pull with a pull-up)
                            fix: move the control to a pin that the ROM bootloader leaves alone, or make its high level the harmless one
  error      IO-9 #zpp      R200 holds Q20.1 (G) low until firmware runs, but the ROM bootloader of U20 drives U20.29 (PA9) high on USART1 while it looks for a host
                            net /LOAD_ON, pin U20.29
                            related: part R200, part U20, pin Q20.1
                            U20.29 in the ROM bootloader = driven high (datasheet AN2606 table 112 p. 270, TX push-pull with a pull-up)
                            fix: move the control to a pin that the ROM bootloader leaves alone, or make its high level the harmless one
  error      IO-9 #vgr      R1 holds U2.9 (S) low until firmware runs, but the ROM bootloader of U1 drives U1.29 (PA9) high on USART1 while it looks for a host
                            net /USB_SEL, pin U1.29
                            related: part R1, part U1, pin U2.9
                            U1.29 in the ROM bootloader = driven high (datasheet AN2606 table 112 p. 270, TX push-pull with a pull-up)
                            fix: move the control to a pin that the ROM bootloader leaves alone, or make its high level the harmless one
```

IO-9 also fires on the test schematics of other checks: `test-6_bring_up_nets`.

<!-- berc:generated-end -->

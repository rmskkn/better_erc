# `IO-9` Pins a part drives in its non-firmware modes

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-10, NET-12, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** ROM bootloader pin tables, what each pin controls.

**What it catches.** Pins that a controller drives or toggles while no application firmware runs (ROM bootloader, factory test, reset, fault states), where the board uses them for something that reacts to that level.

**Why it matters.** A ROM bootloader configures the interfaces it listens on: the STM32G0B1's enables USART1-3, I2C1-3, SPI1-2, FDCAN1 and USB, with USART TX pins as push-pull outputs with pull-ups (AN2606 Table 111). The board's firmware may keep those pins in a safe state, but during a ROM update there is no firmware, and whatever hangs on a TX pin sees a high.

**Example.** On a board with an STM32G0B1, PA9 selects a USB data switch for a connected device, with a pull-down for "connected". PA9 is USART1_TX of the G0B1 ROM bootloader, which drives it high while it runs, so every firmware update through the ROM disconnects that device's USB data.

**How to check.** For each programmable part, take its ROM and reset-time pin table (part data per family, `NET-12`), then follow each listed pin to what it controls (`NET-10`) and evaluate the bootloader's level there; the board's wanted state per mode comes from the project (`CFG-2`).

**Fix.** Move the control to a pin the ROM leaves alone, or make the bootloader's level the harmless one.

**References.** AN2606 §4.3, §50.1 Table 111; STM32G0B1 datasheet §3.5 (bootloader configures GPIOs out of high-Z) [st.com/stm32g0b1re.pdf](https://www.st.com/resource/en/datasheet/stm32g0b1re.pdf).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

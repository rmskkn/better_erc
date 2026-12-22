# stm32_pins: the STM32 pin function data

Writes `erc_parts/data/stm32_pins.txt` (NET-12), the packages of every STM32 with their pins, the peripheral signals of each pin, and what a pin does at reset. `erc_parts/src/mcu.rs` reads it.

The source is [stm32-data-generated](https://github.com/embassy-rs/stm32-data-generated), the output of [stm32-data](https://github.com/embassy-rs/stm32-data) (MIT OR Apache-2.0), which takes the pins from ST's STM32CubeMX database. It leaves out what a pin does at reset, so that comes from the database itself, [STM32_open_pin_data](https://github.com/STMicroelectronics/STM32_open_pin_data) (BSD-3-Clause). Download a commit of each as an archive or a clone, then:

```sh
cd proto/stm32_pins
uv run python -m stm32_pins SOURCE_DIR DATABASE_DIR ../../erc_parts/data/stm32_pins.txt --commit SHA --database-commit SHA
uv run pytest
```

`SOURCE_DIR` holds `data/chips/*.json`, `DATABASE_DIR` holds `mcu/*.xml`. The commits go into the header of the file. The output depends only on the two, so a new commit shows as a diff of the pins that changed.

## The format

One record per line, words separated by spaces, `#` starts a comment line:

| Record | Content |
|---|---|
| `family NAME` | starts a family; the records below belong to it |
| `package CASE NAME@TABLE... = POSITION:GPIO...` | the part numbers of one pinout (`x` stands for the temperature range), each with its pin table, and the GPIOs by package position; `33:PA11+PA9` is a position that carries either GPIO, `7:NRST` a dedicated pin with its role at reset |
| `pin GPIO TABLES [ROLE...] SIGNAL...` | the roles at reset and the signals of a GPIO in the pin tables listed (`1-4,7`): `USART1.TX:7` with its alternate function number, `ADC1.IN0` without one |

The roles at reset, words without a dot:

| Role | Meaning |
|---|---|
| `NRST` | the reset input |
| `BOOT0` | read at reset; high starts another memory than the flash |
| `BOOT0-IGNORED` | a BOOT0 pin that the option bytes as delivered do not read |
| `BOOT-LOW` | read at reset; low starts the ROM bootloader (RP2350 only) |
| `SWDIO`, `SWCLK`, `JTDI`, `JTDO`, `JTRST` | the debug port, with JTAG on a chip that has it |

Which families read a BOOT0 pin that is a GPIO too is a table in `stm32_pins/roles.py`, each line with its reference manual. A family not in it stops the run.

Chips of a family share a pin table when every GPIO they have in common carries the same signals and roles. The table may then hold GPIOs one of them lacks: the package says which exist.

## What the source leaves out

- Trace pins.
- What the GPIOs of the STM32C5, STM32G5 and STM32H7R/S do at reset: the database does not have these chips.
- The BOOT0 pin of the STM32WBA, whose reference manual gives no option byte value as delivered, and the boot pins of the STM32MP1 and STM32N6, which choose the boot source together.
- STM32F1 remaps: the signals are there without an alternate function number.

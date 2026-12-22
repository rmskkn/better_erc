# stm32_pins: the STM32 pin function data

Writes `erc_parts/data/stm32_pins.txt` (NET-12), the packages of every STM32 with their pins, and the peripheral signals of each pin. `erc_parts/src/mcu.rs` reads it.

The source is [stm32-data-generated](https://github.com/embassy-rs/stm32-data-generated), the output of [stm32-data](https://github.com/embassy-rs/stm32-data) (MIT OR Apache-2.0), which takes the pins from ST's STM32CubeMX database. Download a commit of it as an archive or a clone, then:

```sh
cd proto/stm32_pins
uv run python -m stm32_pins SOURCE_DIR ../../erc_parts/data/stm32_pins.txt --commit SHA
uv run pytest
```

`SOURCE_DIR` holds `data/chips/*.json`. The commit goes into the header of the file. The output depends only on the source, so a new commit shows as a diff of the pins that changed.

## The format

One record per line, words separated by spaces, `#` starts a comment line:

| Record | Content |
|---|---|
| `family NAME` | starts a family; the records below belong to it |
| `package CASE NAME@TABLE... = POSITION:GPIO...` | the part numbers of one pinout (`x` stands for the temperature range), each with its pin table, and the GPIOs by package position; `33:PA11+PA9` is a position that carries either GPIO |
| `pin GPIO TABLES SIGNAL...` | the signals of a GPIO in the pin tables listed (`1-4,7`): `USART1.TX:7` with its alternate function number, `ADC1.IN0` without one |

Chips of a family share a pin table when every GPIO they have in common carries the same signals. The table may then hold GPIOs one of them lacks: the package says which exist.

## What the source leaves out

- Debug pins (SWDIO, SWCLK, JTAG, trace): the source has no signals for them.
- STM32F1 remaps: the signals are there without an alternate function number.

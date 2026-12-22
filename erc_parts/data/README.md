# Vendor pin data

| File | What it is | Source |
|---|---|---|
| `stm32_pins.txt` | the functions of every STM32 pin | [embassy-rs/stm32-data-generated](https://github.com/embassy-rs/stm32-data-generated), written by [embassy-rs/stm32-data](https://github.com/embassy-rs/stm32-data) from ST's STM32CubeMX database |
| | what a GPIO does at reset (`NRST`, `BOOT0`, SWD, JTAG) | [STMicroelectronics/STM32_open_pin_data](https://github.com/STMicroelectronics/STM32_open_pin_data) |
| `rp2350_pins.txt` | the functions of every RP2350 pin | the RP2350 datasheet; the file's header names the tables |

`stm32-data` is licensed MIT OR Apache-2.0 and used here under the MIT licence, [LICENSE-stm32-data-MIT](LICENSE-stm32-data-MIT). `STM32_open_pin_data` is licensed BSD-3-Clause, [LICENSE-STM32_open_pin_data-BSD-3-Clause](LICENSE-STM32_open_pin_data-BSD-3-Clause). `proto/stm32_pins` writes `stm32_pins.txt` from checkouts of both; the commits it was made from are in the file's header. STM32 is a trademark of STMicroelectronics, which has no part in this project.

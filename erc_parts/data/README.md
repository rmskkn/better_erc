# Vendor pin data

| File | What it is | Source |
|---|---|---|
| `stm32_pins.txt` | the functions of every STM32 pin | [embassy-rs/stm32-data-generated](https://github.com/embassy-rs/stm32-data-generated), written by [embassy-rs/stm32-data](https://github.com/embassy-rs/stm32-data) from ST's STM32CubeMX database |
| `rp2350_pins.txt` | the functions of every RP2350 pin | the RP2350 datasheet; the file's header names the tables |

`stm32-data` is licensed MIT OR Apache-2.0 and used here under the MIT licence, [LICENSE-stm32-data-MIT](LICENSE-stm32-data-MIT). `proto/stm32_pins` writes `stm32_pins.txt` from a checkout of the generated data; the commit it was made from is in the file's header. STM32 is a trademark of STMicroelectronics, which has no part in this project.

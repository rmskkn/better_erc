<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo/better_erc-dark.svg">
    <img alt="better_erc" src="assets/logo/better_erc-light.svg" width="420">
  </picture>
</p>

<p align="center"><b>Schematic checks that know what an I2C bus, a pull-up or a power rail is.</b></p>

<p align="center">
  <a href="https://berc.vhrd.tech"><img alt="Book" src="https://img.shields.io/badge/book-berc.vhrd.tech-0891b2"></a>
  <a href="#licence"><img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-373c42"></a>
</p>

# better_erc

better_erc checks electronics designs, from digital and power to analog and RF, for the mistakes a design review catches. The ERC built into an EDA tool checks pin types: an output driving an output, an input left open. better_erc knows the circuit: an I2C bus without pull-ups, a USB-C receptacle without its CC resistors, a rail that nothing powers, a capacitor rated below its working voltage. Each check has an ID (`I2C-1`), a page that explains it, and a test schematic that shows it firing.

It also checks how a sheet is drawn (orientation, alignment, overlapping text, notes) and turns KiCad files into readable `git diff` output. It reads KiCad 8, 9 and 10 projects itself, and Altium, OrCAD, Smart PDF and pick-and-place exports through its importers.

## Quick start

```sh
cargo install --locked --git https://github.com/romixlab/better_erc berc
berc check hw/board        # findings worst first, and the checks that could not run and why
berc explain I2C-3         # what a check catches, why it matters, how to fix it
berc check hw/board --format sarif > berc.sarif   # for GitHub code scanning; also json, md
```

A check that lacks data, such as a rail's voltage, never guesses: the report lists it as not run, with what would enable it. The project file `<name>.berc.toml` gives that data, sets thresholds and records waivers.

## Inside KiCad

A KiCad fork links better_erc into the schematic editor through `better_erc_cxx`: its Electrical Rules Checker runs these checks beside KiCad's own, on the open sheets including unsaved edits. The fork is the `vhrd/10.0` branch of [romixlab/kicad-source-mirror](https://github.com/romixlab/kicad-source-mirror/tree/vhrd/10.0).

## Documentation

The book at [berc.vhrd.tech](https://berc.vhrd.tech), built from [`docs/`](docs/index.md), has a page per check with its test schematic, the [project file](docs/project-file.md), [checks in CI](docs/ci.md), the [drawing guide](docs/drawing-guide.md), [footprint review](docs/footprint-review.md) and [readable git diffs](docs/git-diffs.md). `just docs` serves it locally. [FEATURES.md](FEATURES.md) tracks what is done and planned; [CHANGELOG.md](CHANGELOG.md) what changed.

## Licence

MIT OR Apache-2.0, at your option: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).

The STM32 pin data comes from the [Embassy project's stm32-data](https://github.com/embassy-rs/stm32-data), made from ST's STM32CubeMX database, and from ST's [STM32_open_pin_data](https://github.com/STMicroelectronics/STM32_open_pin_data): [sources and licences](erc_parts/data/README.md).

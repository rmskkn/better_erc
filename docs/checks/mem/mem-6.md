# `MEM-6` eMMC VCCQ on another voltage than the host IO bank, or RST_n without a pull-up

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, NET-7 |

**Missing:** hosts whose IO supply is unknown; an RST_n driven by a host pin without a pull.

**Data it needs:** graph, part classes, values, rail voltages, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The rail on the eMMC's VCCQ pin, the supply of the MCU, SoC or FPGA pins on its CMD, CLK and DAT lines, and what is connected to its RST_n pin.

**What it catches.** An eMMC whose VCCQ (I/O supply) has another voltage than the supply of the host pins it is wired to: 1.8 V VCCQ against a 3.3 V host bank, or the reverse. Also an eMMC RST_n pin that is open, that has nothing on its line that sets a level (capacitors, test points, a clamp diode, a pull-up that is not fitted), or that is tied to ground with nothing to take it high. A host behind a level translator is not compared, and neither is one with several supplies of different voltages when nothing says which of them the pins refer to.

**Why it matters.** The eMMC's IO cells run from VCCQ. A 3.3 V host driving a 1.8 V VCCQ part pushes current through its input clamp diodes into VCCQ and stresses the inputs; a 1.8 V host reading a 3.3 V part sees highs far above its own rail. Neither works reliably. RST_n is ignored while the `RST_n_FUNCTION` field is 0 (the default), but that field is write-once: once a bootloader enables it (`mmc rst-function`), a floating RST_n becomes a live reset input forever, and a board that worked for years starts resetting its storage at random.

**Example.** An STM32H743 with an 8 GB eMMC on SDMMC1: the eMMC's VCCQ comes from the board's +1V8 rail for HS200, while the MCU's VDDMMC pin (the separate supply of the SDMMC pads) is left tied to VDD = 3.3 V. The host drives 3.3 V into 1.8 V IOs.

**How to check.** Find the eMMC by its pins (VCCQ, VCC, CMD, DAT, RST_n) and take the voltage of the VCCQ rail. Find the host pins on CMD, CLK and DAT and the supply of their I/O bank, and compare the two. RST_n must reach a pull-up to VCCQ or an output of the host. The default of `supply_tolerance` is a chosen value: it lets 3.0 V and 3.3 V pass and tells 1.8 V from both.

**Fix.** Feed the host's SD/MMC bank from the eMMC's VCCQ rail (or VCCQ from the host bank's rail); 10 kΩ pull-up from RST_n to VCCQ, or drive it from a host reset output.

**References.** JESD84-A441, RST_n_FUNCTION [162], PDF p. 165 (the card has no internal pull on RST_n, the host has to pull it), §12.5.4 (VCCQ ranges); AN5200 §1.1 (VDDMMC as independent supply of the SD I/Os); U-Boot mmc (`RST_n_FUNCTION`, "a write-once field", default disabled).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."MEM-6"]`, or for one run with `--set MEM-6.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `MEM-6.supply_tolerance` | 0.2 | how far VCCQ and the supply of the host's pins may be apart, as a fraction of the higher one (chosen) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MEM-6` reports on it.

### `mem-6_emmc_supply_and_reset`

<div class="berc-sheet" markdown>
![The test schematic mem-6_emmc_supply_and_reset](../../assets/schematics/mem-6_emmc_supply_and_reset.svg#only-light){ width="2618" }
![The test schematic mem-6_emmc_supply_and_reset](../../assets/schematics/mem-6_emmc_supply_and_reset-dark.svg#only-dark){ width="2618" }
</div>

```text
  error      MEM-6 #x76     U2.2 (VCCQ) is on +1V8, 1.8 V, but U1 drives the bus from +3V3, 3.3 V
                            net +1V8, part U1, part U2
                            related: net +3V3, pin U1.7, pin U2.2
                            +1V8 voltage = 1.8 V (derived voltage from the net name)
                            U1.7 supply = +3V3 (derived the part's only supply)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            fix: VCCQ and the supply of the host's SD/MMC pins on one rail
                            input in1:73fa5f7cc095b266
  error      MEM-6 #273     nothing pulls or drives U10.14 (RST_n): the eMMC has no pull of its own there, and once the host enables the reset function for good, noise resets the memory
                            net /RST10, part U10, pin U10.14
                            fix: 10 kΩ from RST_n to VCCQ, or a reset output of the host
  error      MEM-6 #9xq     nothing pulls or drives U12.14 (RST_n): the eMMC has no pull of its own there, and once the host enables the reset function for good, noise resets the memory
                            net /RST12, part U12, pin U12.14
                            fix: 10 kΩ from RST_n to VCCQ, or a reset output of the host
  error      MEM-6 #3k5     U14.14 (RST_n) is tied to ground: the eMMC has no pull of its own there, and once the host enables the reset function for good, the memory stays in reset
                            net /RST14, part U14, pin U14.14
                            fix: 10 kΩ from RST_n to VCCQ, or a reset output of the host
  error      MEM-6 #6vk     nothing pulls or drives U18.14 (RST_n): the eMMC has no pull of its own there, and once the host enables the reset function for good, noise resets the memory
                            net /RST18, part U18, pin U18.14
                            fix: 10 kΩ from RST_n to VCCQ, or a reset output of the host
  error      MEM-6 #xan     nothing pulls or drives U8.14 (RST_n): the eMMC has no pull of its own there, and once the host enables the reset function for good, noise resets the memory
                            net /RST8, part U8, pin U8.14
                            fix: 10 kΩ from RST_n to VCCQ, or a reset output of the host
  error      MEM-6 #jsa     U16.14 (RST_n) is tied to ground: the eMMC has no pull of its own there, and once the host enables the reset function for good, the memory stays in reset
                            part U16, pin U16.14
                            fix: 10 kΩ from RST_n to VCCQ, or a reset output of the host
  error      MEM-6 #q1p     nothing pulls or drives U4.14 (RST_n): the eMMC has no pull of its own there, and once the host enables the reset function for good, noise resets the memory
                            part U4, pin U4.14
                            fix: 10 kΩ from RST_n to VCCQ, or a reset output of the host
```

MEM-6 also fires on the test schematics of other checks: `mem-1_sd_pull_ups`.

<!-- berc:generated-end -->

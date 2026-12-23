# `HS-3` Clocked bus with only some lines through a buffer

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-10 |

**Missing:** parallel RGB, I2S, RGMII, QSPI IO1 to IO3.

**Data it needs:** graph, part classes, pin roles, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** SPI devices, SD card sockets and eMMC. For the clock pin and each pin that takes data: the way back to the same MCU, SoC or FPGA, and the buffers, level translators, isolators, single gates and series resistors above 220 Ω on it.

**What it catches.** An SPI or SD bus where the clock passes through a buffer, translator, isolator or large resistor and some of the data lines to the device do not, or pass through a part of another type.

**Why it matters.** Every part in the path adds propagation delay, a few nanoseconds for a logic translator and tens for a digital isolator. If clock and data take different paths, the skew between them comes straight off the setup or hold time at the device. The read direction adds up instead: the clock goes out through the buffer, and the data comes back later by that delay and by the delay of its own path.

**Example.** An SPI flash at 50 MHz (10 ns half period) gets a buffer in its clock line to "clean it up", and MOSI stays direct. The flash samples MOSI on a clock edge that is several nanoseconds late, when the controller may already have changed the bit. It works on the bench and fails hot, or with another batch of buffers.

**How to check.** Follow the clock and each data line back to the controller and compare the parts that delay them. A different number or type of these parts is the finding. Two packages of one type count as equal. The check does not compute the timing. It leaves out the answers of an SPI device (MISO), because their delay adds to that of the clock in any case, and any line that runs over a transistor. It is silent where the project file states a `speed` below 10 MHz for a net of the clock. Parallel RGB, I2S, RGMII and the additional data lines of QSPI are not compared. The 220 Ω (`max_series`) and the 10 MHz (`min_clock`) are chosen values, not figures of a standard.

**Fix.** Put every line of the bus through the same kind of part (channels of one translator package match best), lower the clock, or use the controller's sample-delay setting (QSPI and SDIO controllers often have one) and check the timing with the datasheet numbers.

**References.** Johnson & Graham, chapter "Clock Distribution"; SPRAAR7 §2.3 (length matching within a bus).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."HS-3"]`, or for one run with `--set HS-3.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `HS-3.min_clock` | 10000000 Hz | the lowest clock the lines are compared at, where the project states the speed of the clock net |
| `HS-3.max_series` | 220 ohm | the largest series resistor that counts as a termination; a larger one delays the line |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only HS-3` reports on it.

### `hs-3_buffered_clock`

<div class="berc-sheet" markdown>
![The test schematic hs-3_buffered_clock](../../assets/schematics/hs-3_buffered_clock.svg#only-light){ width="3802" }
![The test schematic hs-3_buffered_clock](../../assets/schematics/hs-3_buffered_clock-dark.svg#only-dark){ width="3802" }
</div>

```text
  warning    HS-3 #nhg      clock J2.5 (CLK) comes from U1 straight, but J2.1 (DAT2), J2.2 (DAT3/CD), J2.3 (CMD), J2.7 (DAT0) and J2.8 (DAT1) (DAT2, DAT3/CD, CMD, DAT0, DAT1) through U8: the skew between them comes off the setup or hold time
                            part J2, pin J2.1, pin J2.2, pin J2.3, pin J2.5, pin J2.7, pin J2.8
                            related: part U1, part U8
                            max_series = 220 Ω (derived HS-3 default)
                            fix: clock and data through the same kind of part, best through channels of one package; for a slow bus state `speed` of the clock net in the project file
                            input in1:ab69389763ea20d3
  warning    HS-3 #pyz      clock U5.6 (CLK) comes from U1 through U9, but U5.5 (DI) (DI) straight: the skew between them comes off the setup or hold time
                            part U5, pin U5.5, pin U5.6
                            related: part U1, part U9
                            max_series = 220 Ω (derived HS-3 default)
                            fix: clock and data through the same kind of part, best through channels of one package; for a slow bus state `speed` of the clock net in the project file
                            input in1:91a4172acf6cd817
  warning    HS-3 #77y      clock U7.6 (CLK) comes from U1 straight, but U7.5 (DI) (DI) through R1: the skew between them comes off the setup or hold time
                            part U7, pin U7.5, pin U7.6
                            related: part R1, part U1
                            max_series = 220 Ω (derived HS-3 default)
                            fix: clock and data through the same kind of part, best through channels of one package; for a slow bus state `speed` of the clock net in the project file
                            input in1:0a94d1c88ef34064
```

<!-- berc:generated-end -->

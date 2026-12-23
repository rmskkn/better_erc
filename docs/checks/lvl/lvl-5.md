# `LVL-5` Bidirectional level shifter used for unidirectional signals

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-12 |

**Missing:** GPIO lines whose direction nothing shows.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** Channels of auto-direction translators (TXS and TXB class) and what is on their two ends: the drive of the pins there, a debug pin of a controller, the function in a net's name, and resistors to a rail or ground.

**What it catches.** An auto-direction translator (TXS, TXB) carrying signals that only ever go one way: UART TX/RX, SPI, an enable, a boot-mode strap; and a TXB-class channel with a resistor its weak output has to work against.

**Why it matters.** Auto-direction parts guess the direction from which side moves first. They need strong push-pull drivers and hold a static level only weakly: a TXB through a 4 kΩ output buffer, so any pull-up or pull-down well below 50 kΩ forms a divider with it (SCEA043 §3); a TXS only through its 10 kΩ pull-up after the one-shot (SCEA044 §4). A strap pin behind one is not at a defined level until both rails and OE are up. A fixed-direction translator has none of these problems.

**Example.** A USART plus a BOOT0 strap to a target processor through one TXB0104: the 10 kΩ BOOT0 pull-down on the target holds the TXB's B side, the output never quite reaches the high level, and the boot mode is random.

**How to check.** For each channel of an auto-direction translator, look at both ends (`NET-7`, pin functions from `NET-12`). A channel with an output at one end, or only inputs at one end, goes one way. A controller's pin counts where its net's name gives a function the vendor's pin data confirms (`TX`, `MOSI`), or where the net is a clock. On a push-pull type (TXB class) a resistor below `pull_min` (50 kΩ) to a rail or ground on either end is reported too. A channel whose direction nothing shows is left alone, as are open-drain lines and lines that `LVL-11` reports. Pairs of MOSFETs are not judged here; `LVL-15` reports them on fast lines.

**Fix.** A fixed-direction translator (TXU0204 class with per-channel directions, or 2T45/1T45 with DIR tied), keeping the auto-direction part only for true bidirectional lines (I2C, 1-Wire, SDIO data).

**References.** SCEA043 §2-3; SCEA044 §3-4; SCEA035A §2.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LVL-5"]`, or for one run with `--set LVL-5.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LVL-5.pull_min` | 50000 ohm | the least resistor to a rail or ground on a channel whose weak output holds the level |
| `LVL-5.series_max` | 1000 ohm | the largest series resistor a signal is followed through |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LVL-5` reports on it.

### `lvl-5_one_way_signals`

<div class="berc-sheet" markdown>
![The test schematic lvl-5_one_way_signals](../../assets/schematics/lvl-5_one_way_signals.svg#only-light){ width="2359" }
![The test schematic lvl-5_one_way_signals](../../assets/schematics/lvl-5_one_way_signals-dark.svg#only-dark){ width="2359" }
</div>

```text
  warning    LVL-5 #pg6     U2 finds the direction of each signal by itself, the wrong kind for these: U2.3 (A1) is always an output and the weak outputs U2.4 (A2) and U2.8 (B2) work against R1 (10 kΩ)
                            part U2
                            related: net /BOOT_1V8, net /GNSS1_RX, net /TARGET_BOOT, net /USART1_TX, part R1, pin U2.3, pin U2.4, pin U2.7, pin U2.8, pin U11.4
                            translator type = auto-direction translator (derived class from the library symbol)
                            U11.4 (RXD) = listens (sch lvl-5_one_way_signals.kicad_sch)
                            fix: a translator with fixed directions or a direction pin; an auto-direction part only for lines that go both ways
                            input in1:3a2dfbeea8fde033
  warning    LVL-5 #1ek     U3 finds the direction of each signal by itself, the wrong kind for these: U3.3 (A1) is always an output and U3.8 (B2) is always an output
                            part U3
                            related: net /GNSS2_RX, net /GNSS2_TX, net /USART2_RX, net /USART2_TX, pin U3.3, pin U3.4, pin U3.7, pin U3.8, pin U12.3, pin U12.4
                            translator type = pass-FET translator (derived class from the library symbol)
                            U12.4 (RXD) = listens (sch lvl-5_one_way_signals.kicad_sch)
                            U12.3 (TXD) = drives (sch lvl-5_one_way_signals.kicad_sch)
                            fix: a translator with fixed directions or a direction pin; an auto-direction part only for lines that go both ways
                            input in1:d68c608e982884ed
```

LVL-5 also fires on the test schematics of other checks: `hs-3_buffered_clock`, `i2c-14_push_pull_translator`, `lvl-11_loaded_shifters`.

<!-- berc:generated-end -->

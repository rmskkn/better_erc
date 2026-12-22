# `LVL-14` Digital isolator or transceiver channel direction against the signal

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-12 |

**Data it needs:** graph, part classes, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The signal pins with a fixed direction on digital isolators, transceivers and level translators, and the other pins on their nets, through series resistors up to `series_max`. The direction of a pin is its electrical type in the symbol, or the part database where that states it.

**What it catches.** A fixed-direction channel wired backwards: an MCU TX into an isolator's output pin, two outputs facing each other through a transceiver, the wrong variant of a multi-channel isolator.

**Why it matters.** Isolators and fixed-direction translators come in variants that differ only in which channels go which way: the ADuM1200 has both channels side 1 → side 2, the ADuM1201 one each way, on the same footprint (ADuM1201 tables 15 and 16). Swap the variant in the BOM and two outputs drive each other, while the two inputs float.

**Example.** A UART across isolation designed for an ADuM1201 (TX one way, RX back) is built with an ADuM1200 because the BOM line only said "ADuM120x": RX is an output on the MCU side, fighting the MCU's TX.

**How to check.** Every channel output must meet only inputs, and every channel input a driver. The check reports an output on a net with another certain driver, and an input whose net holds only a controller's own input. A driver is certain when it is a push-pull output of a part that is always enabled, or a controller's pin whose net name says `TX`, `RX`, `MOSI` or `MISO` and whose alternate functions in the vendor's pin data include that one and not the opposite. A net with a connector or another pin that could go either way is left out, and so are isolators and translators that are not enabled all the time. The symbol must match the variant that is fitted: the check cannot see a wrong part number behind a right symbol.

**Fix.** The variant with the right channel split, or swap the connections; give the BOM the full MPN.

**References.** ADuM1201 tables 15-16; TXU0304 datasheet (fixed per-channel directions) [ti.com/lit/ds/symlink/txu0304.pdf](https://www.ti.com/lit/ds/symlink/txu0304.pdf).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LVL-14"]`, or for one run with `--set LVL-14.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LVL-14.series_max` | 1000 ohm | the largest series resistor a signal is followed through to the pin that drives it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LVL-14` reports on it.

### `lvl-14_channel_directions`

<div class="berc-sheet" markdown>
![The test schematic lvl-14_channel_directions](../../assets/schematics/lvl-14_channel_directions.svg#only-light){ width="1430" }
![The test schematic lvl-14_channel_directions](../../assets/schematics/lvl-14_channel_directions-dark.svg#only-dark){ width="1430" }
</div>

```text
  error      LVL-14 #q47    U4 (CAN_Test) is wired against its signals: input U4.1 (TXD) has no driver, only the input U1.12 (PA11) (RX by its net's name); output U4.4 (RXD) meets the driver U1.11 (PA12) (TX by its net's name)
                            net /CAN1_RX, net /CAN1_TX, part U4
                            related: pin U1.11, pin U1.12, pin U4.1, pin U4.4
                            U1.12 (PA11) = listens (derived the function in the net's name, one the vendor's pin data gives the pin)
                            U1.11 (PA12) = drives (derived the function in the net's name, one the vendor's pin data gives the pin)
                            fix: swap the signals, or the part variant whose channels go the other way
  error      LVL-14 #tza    U2 (Iso_1F1R_Test) is wired against its signals: input U2.2 (INA) has no driver, only the input U1.4 (PA10) (RX by its net's name); output U2.3 (OUTB) meets the driver U1.3 (PA9) (TX by its net's name)
                            net /USART1_RX, net /USART1_TX, part U2
                            related: pin U1.3, pin U1.4, pin U2.2, pin U2.3
                            U1.4 (PA10) = listens (derived the function in the net's name, one the vendor's pin data gives the pin)
                            U1.3 (PA9) = drives (derived the function in the net's name, one the vendor's pin data gives the pin)
                            fix: swap the signals, or the part variant whose channels go the other way
  error      LVL-14 #5q1    U3 (Iso_2F0R_Test) is wired against its signals: input U3.3 (INB) has no driver, only the input U1.6 (PA3) (RX by its net's name)
                            net /USART2_RX, part U3
                            related: pin U1.6, pin U3.3
                            U1.6 (PA3) = listens (derived the function in the net's name, one the vendor's pin data gives the pin)
                            fix: swap the signals, or the part variant whose channels go the other way
```

<!-- berc:generated-end -->

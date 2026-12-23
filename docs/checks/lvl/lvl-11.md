# `LVL-11` Edge-accelerated auto-direction shifter driving push-pull signals into a load

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-10 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Channels of translators with a pull-up inside at both ends (from the part database), and what is on the ends they drive: resistors to ground, connectors, capacitors.

**What it catches.** A TXS01xx-class translator (pass FET plus one-shot edge accelerators plus 10 kΩ pull-ups) whose outputs drive a pull-down, a long line or a capacitive load, used for push-pull signals such as SWD, UART or SPI.

**Why it matters.** The TXS drives an edge hard only for its one-shot (10-30 ns); after that the high is held by its internal 10 kΩ pull-up alone (SCEA044 §4, TXS0102 §7.3.5). A 10 kΩ pull-down on the far side makes a divider at half the rail; more than about 70 pF and the one-shot times out before the edge completes, leaving an RC ramp.

**Example.** A debug adapter drives a target's SWD lines through a TXS0102. Into a 10 kΩ SWCLK pull-down and 200 Ω + 5V6 zener protection on the target, SWCLK highs reach only 2.3-2.5 V at 1 MHz and about 2.0 V at 4 MHz, and SWDIO highs ramp over microseconds. A direction-controlled 2T45-class translator per line avoids this.

**How to check.** For every translator with internal pull-ups at both ends of a channel (`NET-7`), follow the side it drives to its loads (`NET-10`); without a known direction, both sides. A pull-down is reported when the pull-ups, internal and external, leave a high below `high_level_min` (0.7) of the supply. A connector (a cable) and capacitors to a rail or ground above `capacitance_max` (70 pF) are reported only where a pin or a net's name shows the signal to be push-pull. Open-drain lines such as I2C are left out. The capacitance of traces and pins is not counted. The 0.7 is a chosen value, the high threshold of a CMOS input.

**Fix.** A direction-controlled translator (SN74AXC2T45, SN74LVC2T45, 1T45 per line) for push-pull signals; keep auto-direction parts for open-drain lines without heavy loads.

**References.** SCEA044 §4; TXS0102 §7.3.5.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LVL-11"]`, or for one run with `--set LVL-11.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LVL-11.high_level_min` | 0.7 | the least high level a pull-down may leave, as a fraction of the supply of that side |
| `LVL-11.capacitance_max` | 0.00000000007 F | the most capacitance on a line that an edge accelerator is taken to charge before it lets go |
| `LVL-11.series_max` | 1000 ohm | the largest series resistor a signal is followed through |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LVL-11` reports on it.

### `lvl-11_loaded_shifters`

<div class="berc-sheet" markdown>
![The test schematic lvl-11_loaded_shifters](../../assets/schematics/lvl-11_loaded_shifters.svg#only-light){ width="2404" }
![The test schematic lvl-11_loaded_shifters](../../assets/schematics/lvl-11_loaded_shifters-dark.svg#only-dark){ width="2404" }
</div>

```text
  warning    LVL-11 #q5y    U2 drives only the edges of a push-pull signal hard, then its internal pull-ups hold the high: the high of U2.3 (A1) reaches only 900 mV on +1V8 against R1, U2.3 (A1) drives a line off the board at J1.1 (Pin_1) and U2.4 (A2) drives a line off the board at J1.2 (Pin_2)
                            part U2
                            related: net +1V8, net /SWCLK_1V8, net /SWDIO_1V8, part R1, pin J1.1, pin J1.2, pin U2.3, pin U2.4
                            U2.3 (A1) = a clock from the controller (derived the function in the net's name)
                            U2.3 internal pull-up = 10 kΩ (SCES640L section 7.3.5 p. 17, off with OE low) (partdb builtin:ti/txs0102.toml TXS0102)
                            U2.4 (A2) = goes both ways (derived the function in the net's name)
                            U2.4 internal pull-up = 10 kΩ (SCES640L section 7.3.5 p. 17, off with OE low) (partdb builtin:ti/txs0102.toml TXS0102)
                            fix: a translator with a direction pin or fixed directions, which drives the level all the time
                            input in1:f06dacf327cb0a89
  warning    LVL-11 #2dt    U3 drives only the edges of a push-pull signal hard, then its internal pull-ups hold the high: U3.3 (A1) drives a line off the board at J2.1 (Pin_1)
                            part U3
                            related: net +1V8, net /EXT_TX, pin J2.1, pin U1.3, pin U3.3
                            U1.3 (PA9) = drives (derived the function in the net's name, one the vendor's pin data gives the pin)
                            U3.3 internal pull-up = 10 kΩ (SCES640L section 7.3.5 p. 17, off with OE low) (partdb builtin:ti/txs0102.toml TXS0102)
                            fix: a translator with a direction pin or fixed directions, which drives the level all the time
                            input in1:996232beab45ada8
  warning    LVL-11 #y6w    U4 drives only the edges of a push-pull signal hard, then its internal pull-ups hold the high: U4.3 (A1) charges 220 pF of C1
                            part U4
                            related: net +1V8, net /CLK_1V8, part C1, pin U4.3, pin U10.11
                            U10.11 (SRCLK) = listens (sch lvl-11_loaded_shifters.kicad_sch)
                            U4.3 internal pull-up = 10 kΩ (SCES640L section 7.3.5 p. 17, off with OE low) (partdb builtin:ti/txs0102.toml TXS0102)
                            fix: a translator with a direction pin or fixed directions, which drives the level all the time
                            input in1:264487b8ed3b9810
```

<!-- berc:generated-end -->

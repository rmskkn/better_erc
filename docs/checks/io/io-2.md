# `IO-2` IO to an input without pull-up/down

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-9 |

**Data it needs:** graph, part classes, rails, values, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The select inputs of analog switches and multiplexers, the pins and pulls on their nets, also behind one series part, what the driving pins do in reset, and what the channels of the switch lead to.

**What it catches.** A select input of an analog switch or multiplexer that only an MCU or SoC port, or an output that can be off, drives, with no pull. The switch then joins any of its channels until firmware runs.

**Why it matters.** A port is high-Z from power-on until the firmware configures it, and again during every reset, in a ROM bootloader and while the MCU has no supply. In those windows the select floats, and a switch has no off state to fall back to: some channel is always closed. Internal pulls do not help on parts whose reset state is "no pull" (most STM32 pins).

**Example.** An MCU port drives the `S` pin of a USB switch with its `~OE` tied low. The host may see the service connector or the internal hub at power-up, and which one changes from board to board.

**How to check.** For each analog switch, find what holds its select nets while firmware is not running. The check reports a select that only ports or switched outputs drive, without an external or internal pull and without a known reset level (the part data, or the `default_gpio_state` property of the driver). It stays quiet when an enable of the switch holds it off or is itself undefined, and when one end of every channel is read by analog inputs only, because firmware sets the select before it measures. Other inputs that float in reset have their own checks: enables and shutdowns `IO-3`, gates and bases `IO-11`, output enables `IO-12`, chip selects `SER-19`, direction pins and enables of level translators `LVL-13`. A select that nothing drives at all is `IO-1`. A plain data input that only a port drives is not reported: its level matters only once firmware uses it.

**Fix.** A pull resistor on each select to the channel that is safe while the controller is not running.

**References.** SCBA004E §5; AN4899 §6.1; Wikipedia, Pull-up resistor.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only IO-2` reports on it.

### `io-2_switch_selects`

<div class="berc-sheet" markdown>
![The test schematic io-2_switch_selects](../../assets/schematics/io-2_switch_selects.svg#only-light){ width="2290" }
![The test schematic io-2_switch_selects](../../assets/schematics/io-2_switch_selects-dark.svg#only-dark){ width="2290" }
</div>

```text
  warning    IO-2 #8sd      U3.3 (IN) on /SEL_LOOSE: only U2.3 (PA0) can set the level and nothing pulls it, so it is undefined from power-up and through every reset of U2 until its firmware sets the pin: U3 may close any of its channels
                            net /SEL_LOOSE, pin U3.3
                            related: pin U2.3
                            U3.3 = channel select (derived pin name `IN` on a analog switch)
                            fix: a pull resistor on each select input to the channel that is safe without firmware; if the driver holds a level in reset, state it in its `default_gpio_state` property
  warning    IO-2 #qpj      U7.3 (S) on /USB_SEL: only U2.7 (PA4) can set the level and nothing pulls it, so it is undefined from power-up and through every reset of U2 until its firmware sets the pin: U7 may close any of its channels
                            net /USB_SEL, pin U7.3
                            related: pin U2.7
                            U7.3 = channel select (derived pin name `S` on a analog switch)
                            fix: a pull resistor on each select input to the channel that is safe without firmware; if the driver holds a level in reset, state it in its `default_gpio_state` property
```

IO-2 also fires on the test schematics of other checks: `dbg-6_unmeasured_rails`.

<!-- berc:generated-end -->

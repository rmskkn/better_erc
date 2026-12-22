# `ETH-7` PHY LED pins that double as straps

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The strap pins of the Ethernet PHYs that the part database describes, with their internal pulls; the strap resistors on them; and the LEDs on them, with the rail or ground each leads to, including LEDs inside an RJ45 jack with pins such as `GA` and `GK`.

**What it catches.** An LED that pulls a strap pin against its internal pull where no strap resistor sets the level, and an LED on the opposite side of the strap resistor on a pin whose LED polarity follows the strap.

**Why it matters.** At reset the PHY reads the pin's level as a strap; afterwards it drives the LED and picks the LED polarity from what it read. An LED and its resistor to a rail or to ground load the strap, so the latched value depends on the diode's forward voltage against the internal pull. On the LAN8720A, LED1 is REGOFF: read high, the internal 1.2 V regulator is switched off and the PHY has no core supply; LED2 is nINTSEL: read low, the PHY starts driving a 50 MHz REF_CLK (`ETH-6`).

**Example.** LAN8720A with both LEDs wired from the pins to 3.3 V (active-low, the usual MCU habit) and no strap resistors: LED1 can latch REGOFF = 1 and the board has no Ethernet until the LED is lifted. The datasheet's own note: a strap pin connected to a load "must be augmented with an external resistor".

**How to check.** An LED from a rail pulls the pin up at reset, an LED to ground pulls it down. Without a strap resistor the LED must be on the side of the internal pull. With one, it must be on the side of the resistor, because the PHY drives the LED active low after a high strap and active high after a low one. An LED on the right side needs no resistor for the default level. A pin with resistors both ways is not judged.

**Fix.** A strap resistor of the value the datasheet gives on every LED/strap pin that needs a level other than its default, and the LED on the same side as the pull: to the rail with a pull-up, to ground with a pull-down.

**References.** LAN8720A Note 2.2, §3.7.3 (REGOFF), §3.8.1.1 (REGOFF and LED1 polarity), §3.8.1.2 (nINTSEL and LED2 polarity); SNLA079 §7 (LED and non-LED strap pins); DP83867 §7.5.2 (LED configuration), Table 7-6 note 3.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ETH-7` reports on it.

### `eth-7_led_straps`

<div class="berc-sheet" markdown>
![The test schematic eth-7_led_straps](../../assets/schematics/eth-7_led_straps.svg#only-light){ width="2848" }
![The test schematic eth-7_led_straps](../../assets/schematics/eth-7_led_straps-dark.svg#only-dark){ width="2848" }
</div>

```text
  error      ETH-7 #q98     strap U1.3 (LED1/REGOFF) has no resistor of its own, and LED D1 to +3V3 pulls it up against the internal pull-down: the level at reset is not defined
                            part D1, pin U1.3
                            related: net +3V3
                            U1.3 strap = LED polarity follows the strap (datasheet DS00002165B table 2-2 p. 8, section 3.8.1.1 p. 32)
                            internal pull = down (datasheet DS00002165B table 2-2 p. 8)
                            fix: a strap resistor to the level wanted, and the LED on the same side: to the rail with a pull-up, to ground with a pull-down
  error      ETH-7 #21v     strap U3.3 (LED1/REGOFF) is pulled down by R7, but LED D5 goes to +3V3: it loads the strap, and the PHY drives the LED active high after this strap, so it lights inverted
                            part D5, pin U3.3
                            related: net +3V3, part R7
                            U3.3 strap = LED polarity follows the strap (datasheet DS00002165B table 2-2 p. 8, section 3.8.1.1 p. 32)
                            internal pull = down (datasheet DS00002165B table 2-2 p. 8)
                            fix: the LED on the side of the strap resistor: to the rail with a pull-up, to ground with a pull-down
  error      ETH-7 #fvb     strap U4.3 (LED1/REGOFF) has no resistor of its own, and LED J1 to +3V3 pulls it up against the internal pull-down: the level at reset is not defined
                            part J1, pin U4.3
                            related: net +3V3
                            U4.3 strap = LED polarity follows the strap (datasheet DS00002165B table 2-2 p. 8, section 3.8.1.1 p. 32)
                            internal pull = down (datasheet DS00002165B table 2-2 p. 8)
                            fix: a strap resistor to the level wanted, and the LED on the same side: to the rail with a pull-up, to ground with a pull-down
```

<!-- berc:generated-end -->

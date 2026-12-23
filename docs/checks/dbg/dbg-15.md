# `DBG-15` Board revision and variant not readable by firmware

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | judgement, depends on `NET-12` (candidates: ADC pins with a fixed divider, strap pins |

**Missing:** board revisions, variants that differ only in an IC's value, ID memories.

**Data it needs:** graph, part classes, rails, pin roles.

<!-- berc:facts-end -->

**Looks at.** The assembly variants of a design, the ICs on the port pins of an MCU, and the resistors and jumpers from its port pins to a rail or ground.

**What it catches.** Two assembly variants that differ in an IC that the MCU drives and gets no answer from, such as a load switch or a driver, while no strap or divider on a pin of the MCU differs with it. The firmware cannot tell which one it runs on.

**Why it matters.** One firmware image for every board in the field is the only maintainable way, and it needs to know whether a pin drives an LED (rev A) or a reset line (rev B), or whether an optional part is fitted. Without an ID the firmware guesses from side effects, and a guess that fails can drive a pin into a part that is not there.

**Example.** Two assembly variants of a USB hub board carry different hubs. The firmware tells them apart by a 10 kΩ pull-down on a GPIO, fitted on one variant only and read at boot. The board revision is still not readable; an ID divider on a free ADC pin would give it.

**How to check.** better_erc compares the variants in pairs, or the base design with the only variant, and lists those that look the same to the MCU as candidates. An IC with an output or a bidirectional pin on the MCU's nets is left out, because firmware can ask whether it is there. Not covered: the board revision, which a single version of a design does not show, a variant that differs only in the value of an IC, and a build described in an ID memory.

**Fix.** A resistor divider per board on a free ADC pin (one resistor per revision or variant, values spaced so tolerances never overlap), or strap resistors on GPIOs, or an ID EEPROM as Raspberry Pi HATs use.

**References.** Raspberry Pi, *HAT specification* (ID EEPROM read at boot) ([github.com/raspberrypi/hats](https://github.com/raspberrypi/hats)).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-15` reports on it.

### `dbg-15_builds`

<div class="berc-sheet" markdown>
![The test schematic dbg-15_builds](../../assets/schematics/dbg-15_builds.svg#only-light){ width="2504" }
![The test schematic dbg-15_builds](../../assets/schematics/dbg-15_builds-dark.svg#only-dark){ width="2504" }
</div>

```text
  suggestion DBG-15 #80a    `Full` and `Lite` differ in U2, driven by U1, and no strap or divider on a pin of U1 differs with them: the firmware cannot tell which build it runs on
                            part U1
                            related: part U2, pin U1.6
                            fix: a resistor on a free pin that only one of the builds fits, or a divider on an ADC pin with a value per build
```

<!-- berc:generated-end -->

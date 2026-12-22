# `DBG-15` Board revision and variant not readable by firmware

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | judgement, depends on `NET-12` (candidates: ADC pins with a fixed divider, strap pins |

<!-- berc:facts-end -->

**Looks at.** Intent (which pins or dividers encode the board).

**What it catches.** No way for the firmware to tell which revision or assembly variant it runs on: no ID resistor divider on an ADC pin, no strap pins, no ID EEPROM.

**Why it matters.** One firmware image for every board in the field is the only maintainable way, and it needs to know whether a pin drives an LED (rev A) or a reset line (rev B), or whether an optional part is fitted. Without an ID the firmware guesses from side effects, and a guess that fails can drive a pin into a part that is not there.

**Example.** Two assembly variants of a USB hub board carry different hubs. The firmware tells them apart by a 10 kΩ pull-down on a GPIO, fitted on one variant only and read at boot. The board revision is still not readable; an ID divider on a free ADC pin would give it.

**How to check.** Not a rule: better_erc can list ADC-capable pins that see only a divider between two rails, and GPIOs tied to a rail through a resistor, as candidate IDs; a reviewer confirms whether one exists.

**Fix.** A resistor divider per board on a free ADC pin (one resistor per revision or variant, values spaced so tolerances never overlap), or strap resistors on GPIOs, or an ID EEPROM as Raspberry Pi HATs use.

**References.** Raspberry Pi, *HAT specification* (ID EEPROM read at boot) ([github.com/raspberrypi/hats](https://github.com/raspberrypi/hats)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

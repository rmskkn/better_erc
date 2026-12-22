# `IO-5` If IO pin default states are known, derive checks

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-9, NET-10, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Per-pin reset states from part data or the project.

**What it catches.** The precise version of `IO-4`: with the real reset state of each pin (from the datasheet, or declared in the project), the same propagation without guessing.

**Why it matters.** Reset states are not uniform: the RP2350 pulls every Bank 0 GPIO low with its input buffer off (RP2350 §9.3); STM32 SWD pins come up with a pull-up (SWDIO) and a pull-down (SWCLK) and everything else floating (AN4899 §6.6); a ROM bootloader then changes several of them (`IO-9`). A pull-down on an enable is redundant on the RP2350 and essential on the STM32.

**Example.** An RP2350B GPIO drives the `~OE` of a 595 shift register chain: the pad pull-down holds it low at reset, so the shift registers are enabled with undefined content (`IO-12`); with the known reset state the check finds this without a guess.

**How to check.** Read reset states per pin (part data or `default_gpio_state` via `CFG-2`), then run the `IO-4` propagation (`NET-10`).

**Fix.** As `IO-4`.

**References.** RP2350 §9.3; AN4899 §6.6.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

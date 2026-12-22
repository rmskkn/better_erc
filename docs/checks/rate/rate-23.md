# `RATE-23` Optocoupler LED current vs its CTR at the load

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-7, CFG-5 |

<!-- berc:facts-end -->

**Looks at.** LED current from the drive, the CTR (minimum, over life and temperature), the output's required current.

**What it catches.** An optocoupler whose LED current is too low for its output to pull the load hard enough (output current = LED current × CTR, at the CTR's minimum), or too high for the LED's maximum forward current.

**Why it matters.** The current transfer ratio of phototransistor optocouplers varies widely from part to part (binned ranges spanning several times) and falls with LED ageing and temperature. A design that works with a typical-CTR part on the bench fails with a low-bin part, or after years of operation. Driving the LED harder ages it faster; driving it from a GPIO limits the current.

**Example.** A phototransistor optocoupler driven from a 3.3 V GPIO through 1 kΩ (LED forward voltage about 1.2 V): about 2 mA. With a minimum CTR of 50 % the output sinks only 1 mA, so a 1 kΩ pull-up to 5 V on the output (5 mA needed to pull it fully low) does not give a valid low. Photo-MOS relays such as the ISOM8600 have a trigger current instead of a CTR: the same calculation against the datasheet's maximum trigger current.

**How to check.** Compute the LED current from the drive voltage (GPIO high level from `NET-7`), forward voltage and series resistor; the output current needed from the pull-up and supply on the output side; compare with the minimum CTR (or trigger current) from the part data, and the LED current with its maximum.

**Fix.** More LED current within its rating, a larger output pull-up, a part with a higher CTR bin, or a digital isolator where speed and lifetime matter.

**References.** Wikipedia, Opto-isolator (current transfer ratio by type) ([en.wikipedia.org/wiki/Opto-isolator](https://en.wikipedia.org/wiki/Opto-isolator)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

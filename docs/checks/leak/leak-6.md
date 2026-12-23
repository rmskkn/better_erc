# `LEAK-6` Pull-up on a line held low in sleep

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-8, NET-7 |

<!-- berc:facts-end -->

**Looks at.** The nets whose level in sleep the project file states, and the resistors that pull them to a rail or ground.

**What it catches.** A pull-up on a line that some part holds low in a low-power state (or a pull-down on a line held high): the resistor carries V / R for the whole sleep.

**Why it matters.** Pull resistors are sized for the active state and forgotten for sleep. A 10 kΩ pull-up on an enable that the MCU holds low while asleep is 330 µA, ten times the sleep current of the MCU itself.

**Example.** A sensor's open-drain interrupt output with a 10 kΩ pull-up to 3.3 V, where the sensor asserts the interrupt (low) until read, and the MCU sleeps before reading it: 330 µA through the night. The internal pull-up of the MCU (~40 kΩ) or a 100 kΩ external one would do at that speed.

**How to check.** State the level that a line rests at while the product sleeps, as `sleep` of the net under `[nets]` in the project file:

```toml
[nets."/SENSOR_INT"]
sleep = "low"
```

The check takes each resistor that pulls such a net to the opposite level and computes the current that it carries. A current above `max_current`, 50 µA by default, is reported. A net without `sleep` is not judged, and the check does not run on a project that states none. A pull-up inside a part, such as the one that the firmware turns on in an MCU, is not known to the check.

**Fix.** Raise the value, pull the other way, or change the firmware so the line rests at the pull's level.

**References.** AN4899 §5.1.3 "GPIO current consumption", §7.4 "Configure GPIO when entering low-power modes".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

# `BKF-10` Level shifter whose pull-ups feed an unpowered target

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-4, NET-7, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Translator type (internal pull-ups), the target side.

**What it catches.** A translator or buffer with internal pull-ups (TXS010x class: 10 kΩ per line, on while OE is high) whose target side faces a device that may be off while the translator is powered and enabled.

**Why it matters.** The pull-ups go to the translator's own supply for that side, which this board powers. With the target off, each line is held high through 10 kΩ into the target's input clamps: the target is fed through its signal pins.

**Example.** A TXS0102 connects an MCU to the SWD lines of a device under test. With OE high, its internal pull-ups hold the target's lines high and feed an unpowered target (and they load any ADC input on the same lines). Push-pull translators with a DIR per line have no such pull-ups.

**How to check.** Translators with internal pull-ups (`NET-7`, library) whose side towards an external connector (project data) is powered by this board; report with the OE net and its default level.

**Fix.** Keep OE low while the target is off (the TXS0102 disables its pull-ups with OE low), or use a translator without internal pull-ups and with Ioff.

**References.** TXS0102 §7.3.5 "Pullup or Pulldown Resistors on I/O Lines" (internal 10 kΩ, disabled with OE low), §7.3.4 "Enable and Disable", §5.5 (Ioff).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

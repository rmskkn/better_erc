# `CONN-7` Reverse or flipped insertion: a pinout without power shorts

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on VIEW-11, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Connector geometry (rows, keying), nets per pin.

**What it catches.** A connector that can be mated the wrong way round (unkeyed pin headers, symmetric housings, a cable turned over) where the reversed mapping puts a supply onto a signal or onto ground.

**Why it matters.** Unkeyed 2.54 mm headers, jumper wires and home-made cables get plugged in reversed sooner or later. With a symmetric pinout the reversed plug is harmless; with a supply at one end and a logic pin at the other the first wrong insertion drives the supply into the logic pin's protection, or shorts it to ground.

**Example.** An unkeyed 1×12 header has VBUS (5 V, up to 20 V after PD) on pin 10 and +3V3 on pin 5. Reversed, pin n lands on pin 13 − n: VBUS reaches a GPIO line on pin 3 and 3.3 V reaches the USB D+ of pin 8. If the GPIO line is protected by 255 Ω and a 5V6 Zener, the resistor then dissipates about 0.8 W at 20 V ((20 − 5.6)² / 255) and the Zener about 0.3 W, more than a small chip resistor survives. Two grounds on pins 6 and 7 map onto each other, which is the right idea for the rest of the pinout too.

**How to check.** For each connector without a key, compute the reversed (and for dual rows, the row-swapped) mapping from the connector geometry (`VIEW-11`), and report pairs where a power net lands on a signal or a ground, or two different rails meet.

**Fix.** A keyed connector or a shrouded header; otherwise a pinout that is symmetric under reversal (ground in the middle or at both ends, supply mirrored onto supply or onto a pin that tolerates it).

**References.** Ott §2.16 (ribbon cable pinouts with grounds); catalogue `CONN-18`, `CONN-17`.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

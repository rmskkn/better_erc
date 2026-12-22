# `MEM-12` SD card power not switchable

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-5, NET-10 |

<!-- berc:facts-end -->

**Looks at.** The card's VDD source, power switches and their enable.

**What it catches.** An SD socket whose VDD comes straight from a rail (or through a resistor, ferrite or fuse), with no load switch or regulator enable that firmware controls.

**Why it matters.** Some card states are left only by removing power: after the switch to 1.8 V signalling for UHS-I the card returns to 3.3 V only through a power cycle, so a host that resets warm cannot re-initialise it; and a card that hangs after a brown-out or an interrupted write answers no command until it loses power. Without a switch the only cure is unplugging the card or the board, which is no cure for a logger in the field. A switch also lets firmware start the card with a controlled ramp and cut it in sleep.

**Example.** A board feeds the card socket's VDD from its 3.3 V rail through 2.2 Ω, with no switch: a card in a bad state stays there until the whole board loses power.

**How to check.** Follow the socket VDD pin back to its source (`NET-5`); passives and fuses do not count; a load switch, FET or regulator does, if its enable reaches an MCU GPIO (`NET-10`).

**Fix.** A small load switch (TPS22917 class, with output discharge) on the card's VDD, enabled by a GPIO with a pull to "off", and the SD lines driven low or tri-stated while it is off so the card is not fed through its IOs (`BKF`).

**References.** SD PLS (power-up, signal voltage switch); Wikipedia, SD card "UHS-I".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

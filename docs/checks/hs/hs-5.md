# `HS-5` Series resistors on USB D+/D-

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-10 |

<!-- berc:facts-end -->

**Looks at.** USB data nets, series resistors, the PHY's need for them (library).

**What it catches.** Resistors in series with USB D+ and D- between the PHY and the connector, on a PHY that does not ask for them.

**Why it matters.** A USB 2.0 PHY's drivers are designed to match the 90 Ω differential line by themselves (SLLA414 §2.1). Extra series resistance adds to the driver impedance, lowers the high-speed swing and moves the eye away from the mask; at full speed it is mostly harmless, at 480 Mbit/s it is a compliance failure. The resistors usually come from an older reference design or from a PHY that needs them: the RP2040 and RP2350 do, 27 Ω close to the chip (RP2350 HW §5.1) between the RP2350 and its connector. STM32 FS PHYs do not: AN4879 Figures 7-10 wire DP and DM straight to the connector. The catalogue's F103 note belongs to this list of per-part exceptions, kept as library data.

**Example.** An STM32H7 board with an external ULPI PHY at high speed, its D+/D- carrying 22 Ω resistors copied from an RP2040 design: enumeration works, high-speed eye tests and long cables fail.

**How to check.** Find resistors in series on USB data nets (by connector pin or PHY pin role, `NET-10`); report them unless the PHY's library data says it wants a series resistor, and then compare the value.

**Fix.** Replace with 0 Ω or remove; keep the resistor only where the PHY's datasheet asks for it, at the value it gives.

**References.** RP2350 HW §5.1 (USB, 27 Ω series termination); AN4879 §3.1 (Figures 7-10); SLLA414 §2.1; USB 2.0.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

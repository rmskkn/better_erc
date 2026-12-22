# `BKF-9` Connector pins an external device can drive while the board is unpowered

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-10, NET-7, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Connector pins facing other devices, paths behind them.

**What it catches.** Pins on a connector that the device on the other side can drive while this board has no power, with a path from the pin into one of this board's rails: op-amp and MCU input clamps, the body diode of a pull-up PMOS, ESD diodes to a rail.

**Why it matters.** A test adapter, a debug probe or a sensor box is powered on its own and does not know whether the board it connects to is. Each path powers part of the board through a pin: the board half-starts, the external device sees a load on its signals, and the clamps may carry more current than they are rated for.

**Example.** A debug adapter must not be powered by the device under test. Three kinds of path break this: the analog buffer's input clamps on the IO lines (255 Ω) and on RX, SDA and SCL (1.25 kΩ) into the buffer's 5 V supply; the body diode of each IO pull-up PMOS into the IO voltage rail (through 10 kΩ); and signals that go straight to MCU pins through 255 Ω into 3.3 V.

**How to check.** From each external connector pin (project data says which connectors face other devices), follow series resistors and switches (`NET-10`) to pins with clamp diodes or FET body diodes to a rail (`NET-7`); report each path with its series resistance.

**Fix.** Op-amps and buffers with powered-off-safe inputs (Ioff, over-voltage tolerant), large series resistance, pull-up switches built from back-to-back FETs so no body diode reaches the rail.

**References.** SSZTAP0; SZZA036 §4.6.20, §4.7 "Live-Insertion Specifications"; SLVAE57 §6.6.1 "Back-to-Back FET Driving Ideal Diode Controllers".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

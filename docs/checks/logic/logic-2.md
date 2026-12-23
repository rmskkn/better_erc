# `LOGIC-2` IO going to two MCUs or SoCs

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-9 |

**Missing:** a button or interrupt on ports of two controllers; backfeed between rails.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following. **Folds in:** [`SHORT-7`](../short/short-7.md).

<!-- berc:facts-end -->

**Looks at.** The ports and reset inputs of MCUs, SoCs and FPGAs, the buttons and interrupt outputs on their nets, and the resistance between them.

**What it catches.** A button or an interrupt output that one controller reads and that also resets another one. And lines that other ICs listen to and that ports of two or more controllers can each drive, with less than 100 Ω between them.

**Why it matters.** Two controllers on one line need an agreement: who drives, when, and what each does while the other is in reset or unpowered (backfeed through the unpowered one's clamp diodes). IRQs and buttons shared by two MCUs are the classic trap: one MCU sets its pin as an output by mistake, or a button that should wake both also reaches a reset input of one.

**Example.** A button on a line that goes both to the application MCU's wake-up pin and, via a forgotten net tie, to the supervisor's `NRST`: pressing it to wake the board resets the supervisor.

**How to check.** Nets joined by ferrites, 0 Ω links and resistors under `series_min` (a chosen value) count as one line. A line with a button or an interrupt output, a port of one controller and the reset input of another is one finding, unless the net is named as a reset or an enable. The lines that two or more controllers can drive and only inputs of other ICs hang on are one finding for each set of controllers. It also stands for the `SHORT-7` findings on those lines. A line between the controllers alone is a link and stays quiet; so do I2C lines, which have `I2C-22`. A button on ports of two controllers is not reported, nor is backfeed between controllers on different rails.

**Fix.** A series resistor (limits the fight and the backfeed), an open-drain arrangement with a pull-up, or a buffer owned by one side; document which controller owns the line.

**References.** AN4899 §6.2 (cross-domain leakage); AoE3 chapter 12.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LOGIC-2"]`, or for one run with `--set LOGIC-2.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LOGIC-2.series_min` | 100 ohm | the least series resistance between two controllers that limits the current when both drive |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LOGIC-2` reports on it.

### `logic-2_two_controllers`

<div class="berc-sheet" markdown>
![The test schematic logic-2_two_controllers](../../assets/schematics/logic-2_two_controllers.svg#only-light){ width="2516" }
![The test schematic logic-2_two_controllers](../../assets/schematics/logic-2_two_controllers-dark.svg#only-dark){ width="2516" }
</div>

```text
  warning    LOGIC-2 #nws   U3.3 (~{INT}) signals U1.5 (PA1) and also resets U5 by U5.3 (~{NRST}): each signal on /MOTION restarts U5
                            net /MOTION, pin U1.5, pin U5.3
                            related: pin U3.3
                            fix: take the signal to a port of each controller and give the reset input a line of its own, or name the net as a reset when the restart is meant
  warning    LOGIC-2 #q40   SW1 signals U1.4 (PA0) and also resets U2 by U2.3 (~{NRST}): each signal on /WAKE restarts U2
                            net /WAKE, pin U1.4, pin U2.3
                            related: part SW1
                            fix: take the signal to a port of each controller and give the reset input a line of its own, or name the net as a reset when the restart is meant
  warning    LOGIC-2 #n55   U1 and U2 can each drive /SR_CLK and /SR_DATA, which other parts listen to, with less than 100 Ω between them: two that drive at once short their outputs together (also SHORT-7)
                            part U1, part U2
                            related: net /SR_CLK, net /SR_DATA
                            fix: one controller that owns the lines, a series resistor in front of each other one, or a buffer whose output enable decides who drives
                            input in1:bd3e791de079ebc4
```

<!-- berc:generated-end -->

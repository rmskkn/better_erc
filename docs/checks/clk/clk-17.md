# `CLK-17` External watchdog with no way to disable it for debugging

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, rails, pin roles.

<!-- berc:facts-end -->

**Looks at.** ICs with a watchdog input named `WDI`, the GPIO that drives it, and the line from the IC to the reset input of the same controller.

**What it catches.** An external watchdog that a GPIO kicks directly and that resets the same controller directly. A resistor, jumper, switch or connector in or on either line can stop it, and so may a pin that enables the watchdog or sets its time (`WDS`, `CWD`, `SET0`) when it is on a signal: none of these is reported.

**Why it matters.** A debugger halt stops the kicks; the watchdog resets the target mid-debug session, and step-through debugging is impossible. Some parts disable the watchdog when WDI floats (TPS3823 §7.3.4), which makes a DNP series resistor on WDI a clean switch. On such a part a debug build can also leave the GPIO an input, but that does not help while other firmware runs, or with a pull resistor on WDI.

**Example.** A TPS3823 with WDI hard-wired to an MCU GPIO: every breakpoint longer than its 1.6 s timeout resets the board. A 0 Ω in series, DNP for debug builds, disables the watchdog.

**How to check.** Follow WDI to the controller and the reset output to its reset pin. With a part to lift or a plug to pull on one of the two, the watchdog can be stopped.

**Fix.** A 0 Ω or jumper in the WDI line (on parts that disable on high-Z), else a jumper in the reset line, or an enable pin on a jumper.

**References.** TPS3823 datasheet (SLVS165O) §7.3.4; Wikipedia, Watchdog timer.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-17` reports on it.

### `clk-17_watchdog_wired_hard`

<div class="berc-sheet" markdown>
![The test schematic clk-17_watchdog_wired_hard](../../assets/schematics/clk-17_watchdog_wired_hard.svg#only-light){ width="2632" }
![The test schematic clk-17_watchdog_wired_hard](../../assets/schematics/clk-17_watchdog_wired_hard-dark.svg#only-dark){ width="2632" }
</div>

```text
  suggestion CLK-17 #d7d    U1.4 (PA0) kicks the watchdog U2 and U1.3 (NRST) is reset by it, both with nothing to open on the way: a debugger halt stops the kicks and the reset ends the session
                            part U2, pin U2.4
                            related: net /KICK1, net /NRST1, pin U1.3, pin U1.4
                            fix: a 0 Ω resistor or jumper in the line to U2.4 (WDI), where the datasheet says an open input stops the watchdog, else one between U2 and the reset line
```

<!-- berc:generated-end -->

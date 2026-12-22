# `DBG-17` SWD header without NRST (and SWO): the probe cannot reset a stuck target or trace

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, part classes.

<!-- berc:facts-end -->

**Looks at.** Debug header (`DBG-1`), reset pin, SWO pin.

**What it catches.** A debug header or test point set that carries SWDIO and SWCLK but not the MCU's reset (and, on parts that have it, not SWO).

**Why it matters.** When the firmware turns the SWD pins into GPIO, puts the part into a low-power mode with the debug clock off, or sets every pin analog, the probe can only regain control by holding NRST low while it connects ("connect under reset"). Without NRST on the header that needs a finger on a button or a power cycle at the right moment. SWO gives printf-style trace without a UART.

**Example.** AN4989 notes that STM32Cube power examples switch every GPIO, SWD included, to analog to save current, which disconnects the debugger: only connect under reset with NRST recovers. A 2×3 SWD header has room for that line too.

**How to check.** Find the header carrying the SWD nets; check that the MCU's reset net reaches a pin of the same header (or a test point beside the SWD ones); for parts with SWO, the same.

**Fix.** Use a standard pinout that includes nRESET (ARM 10-pin: pin 10) and SWO (pin 6); on test-point designs, add an NRST pad.

**References.** AN4989 §4.1 (SWD pins in reset state, connect under reset), §4.2 (reset and connection mode), §7.3 (SWO); SEGGER 9-pin (pin 10 nRESET, pin 6 SWO); AN5096 §4.3.3 (SWD connector with NRST).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-17` reports on it.

### `dbg-17_swd_without_reset`

<div class="berc-sheet" markdown>
![The test schematic dbg-17_swd_without_reset](../../assets/schematics/dbg-17_swd_without_reset.svg#only-light){ width="1937" }
![The test schematic dbg-17_swd_without_reset](../../assets/schematics/dbg-17_swd_without_reset-dark.svg#only-dark){ width="1937" }
</div>

```text
  suggestion DBG-17 #ns1    header J1 carries SWDIO and SWCLK of U1 but not its reset and SWO (U1.5 (NRST) and U1.6 (PB3/SWO))
                            part J1, part U1, pin U1.5, pin U1.6
                            fix: a standard pinout with nRESET (ARM 10-pin: pin 10) and SWO (pin 6); on test-point designs an NRST pad
```

<!-- berc:generated-end -->

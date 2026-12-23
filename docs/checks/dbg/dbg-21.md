# `DBG-21` JTAG pulls: TCK without a pull-down, TMS and TDI without pull-ups, nTRST floating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on `NET-7` |

**Missing:** most JTAG parts state no pull in the part data.

**Data it needs:** graph, part classes, values, rails, pin roles, part data.

<!-- berc:facts-end -->

**Looks at.** TCK, TMS, TDI and nTRST of each IC with a JTAG port, by the vendor's pin data and the pin names; what the part database says of the pins at reset and of their internal pulls; the external pulls and the other ICs on their nets.

**What it catches.** JTAG TAP pins left to float when no probe is connected: TMS or TDI without a pull-up, TCK or nTRST without a defined level.

**Why it matters.** With TMS held high, five TCK edges bring the TAP to Test-Logic-Reset, its quiet state; a floating TMS and a TCK picking up noise can walk the TAP into other states and, on some parts, into boundary-scan modes that take over the pins. IEEE 1149.1 requires internal pull-ups on TMS, TDI and nTRST, but not every part follows it and many are weak. nTRST is the subtle one: XJTAG recommends a pull-down (TAP held in reset when unused, the boundary-scan view), SEGGER says it is normally pulled high so the debug logic is not reset when no probe is attached (the debug view). Floating it is wrong in both.

**Example.** An FPGA with its JTAG header unpopulated in production and no pulls: a field unit with a long cable nearby occasionally loses its configuration.

**How to check.** Report a pin only when its datasheet entry says that it is high impedance and names no internal pull: a part without data is not judged. TMS and TDI need a pull-up, TCK and nTRST a pull to either side, since makers differ on the side. A pin tied to a rail or ground, or driven by another IC (the TDO before it in a chain), has its level. An open pin counts as floating. On a part that speaks SWD too, only TDI and nTRST are judged, and only where one connector carries the whole JTAG port; `DBG-22` has the other two pins.

**Fix.** 1-10 kΩ pull-ups on TMS and TDI, a pull-down on TCK unless the datasheet names a pull-up, nTRST pulled down if a probe or tester drives it, otherwise up (or tied to the power-on reset).

**References.** XJTAG DFT "Pull-ups / Pull-downs" (TDI, TDO, TMS up, nTRST down, 1-10 kΩ); SEGGER 20-pin (nTRST "normally pulled HIGH", TMS "should be pulled up", TCK and TDI "pulled to a defined state"); IEEE 1149.1; Wikipedia, JTAG.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-21` reports on it.

### `dbg-21_jtag_pulls`

<div class="berc-sheet" markdown>
![The test schematic dbg-21_jtag_pulls](../../assets/schematics/dbg-21_jtag_pulls.svg#only-light){ width="1769" }
![The test schematic dbg-21_jtag_pulls](../../assets/schematics/dbg-21_jtag_pulls-dark.svg#only-dark){ width="1769" }
</div>

```text
  warning    DBG-21 #zwx    no pull resistor on U1.26 (TCK), and none inside the part: noise can clock or reset the JTAG port while no probe is connected
                            part U1, pin U1.26
                            related: net /TCK_1
                            U1.26 at reset = high impedance (DST8 table 71 p. 48: no internal pull-up, an external one required; table 30 p. 32: clamp diode in an unpowered bank) (partdb builtin:efinix/t8.toml T8Q144)
                            fix: a resistor at the part, 1-100 kΩ: SWDIO, TMS and TDI up to the IO supply, SWCLK and TCK down or to the side the datasheet names, nTRST down where a probe drives it and up where none does
```

<!-- berc:generated-end -->

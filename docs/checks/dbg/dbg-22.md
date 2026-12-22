# `DBG-22` SWDIO without a pull-up or SWCLK without a pull-down (10k-100k)

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on `NET-7` |

**Data it needs:** graph, part classes, values, rails, pin roles, part data. **Folds in:** [`DBG-2`](dbg-2.md).

<!-- berc:facts-end -->

**Looks at.** The SWDIO and SWCLK pins of each MCU, SoC and FPGA, by the vendor's pin data and the pin names; what the part database says of them at reset and of their internal pulls; the external pulls and the other ICs on their nets.

**What it catches.** SWDIO with no pull-up, or SWCLK with no pull resistor, on a part that has none inside.

**Why it matters.** The ARM SWD protocol expects a defined idle: SWDIO high, SWCLK low. With an unplugged header and a few centimetres of trace, noise can toggle the debug port. On parts with a boot function on SWCLK it matters more: STM32G0's PA14 is also BOOT0, and SWCLK held high at reset enters the ROM bootloader once `nBOOT_SEL` is cleared.

**Example.** An MCU whose datasheet gives SWDIO and SWCLK no internal pulls and asks for external ones, with both lines run straight to the header. By contrast, AN5096 says the STM32G0 has internal pulls on both pins (SWDIO pull-up, SWCLK pull-down) and needs no external ones.

**How to check.** Report a pin only when its datasheet entry says that it is high impedance and names no internal pull: a part without data is not judged. SWDIO needs a pull-up. SWCLK needs a pull to either side: a pull-down is the usual one, but some makers ask for a pull-up. A line another IC drives has its level, and a pin connected to nothing is left to `DBG-1`.

**Fix.** 10-100 kΩ pull-up on SWDIO and pull-down on SWCLK at the MCU, unless the datasheet guarantees internal ones or names another side.

**References.** AN5096 §4.3.2 (internal pull-up and pull-down on SWD pins).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-22` reports on it.

### `dbg-22_swd_pulls`

<div class="berc-sheet" markdown>
![The test schematic dbg-22_swd_pulls](../../assets/schematics/dbg-22_swd_pulls.svg#only-light){ width="1801" }
![The test schematic dbg-22_swd_pulls](../../assets/schematics/dbg-22_swd_pulls-dark.svg#only-dark){ width="1801" }
</div>

```text
  suggestion DBG-22 #8pg    no pull-up on U1.57 (PB6/SWDIO/TMS) and no pull resistor on U1.63 (PB7/SWCLK/TCK), and none inside the part: the debug port sees noise while no probe is connected
                            part U1, pin U1.57, pin U1.63
                            related: net /SWCLK1, net /SWDIO1
                            U1.57 at reset = high impedance (DS60001527 table 6-1 p. 30, section 59.2.2 p. 1951) (partdb builtin:microchip/same70.toml SAM E70/S70/V70/V71)
                            U1.63 at reset = high impedance (DS60001527 table 6-1 p. 30, section 59.2.2 p. 1951) (partdb builtin:microchip/same70.toml SAM E70/S70/V70/V71)
                            fix: a resistor at the part, 1-100 kΩ: SWDIO, TMS and TDI up to the IO supply, SWCLK and TCK down or to the side the datasheet names, nTRST down where a probe drives it and up where none does
  suggestion DBG-22 #n2z    no pull-up on U2.57 (PB6/SWDIO/TMS), and none inside the part: the debug port sees noise while no probe is connected
                            part U2, pin U2.57
                            related: net /SWDIO2
                            U2.57 at reset = high impedance (DS60001527 table 6-1 p. 30, section 59.2.2 p. 1951) (partdb builtin:microchip/same70.toml SAM E70/S70/V70/V71)
                            fix: a resistor at the part, 1-100 kΩ: SWDIO, TMS and TDI up to the IO supply, SWCLK and TCK down or to the side the datasheet names, nTRST down where a probe drives it and up where none does
```

<!-- berc:generated-end -->

# SEQ checks

The `SEQ` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **SLVA670** · TI, *Managing Inrush Current*, SLVA670A (August 2014, revised May 2015): what inrush is, the problems it causes, discrete and load-switch solutions, slew-rate control. [ti.com/lit/an/slva670a](https://www.ti.com/lit/an/slva670a/slva670a.pdf)
- **SLVA716** · TI, *Integrated Load Switches Versus Discrete MOSFETs*, SLVA716A (2015, revised 2019): PMOS discrete circuits, adding a resistor to slow the output rise time. [ti.com/lit/an/slva716](https://www.ti.com/lit/an/slva716/slva716.pdf)
- **SLVA883** · TI, *Timing of Load Switches*, SLVA883 (April 2017); §3.1 slew rate, §3.3 quick output discharge. [ti.com/lit/an/slva883](https://www.ti.com/lit/an/slva883/slva883.pdf)
- **SLVA470** · TI, *Sequencing and Tracking With the TPS621-Family and TPS821-Family*, SLVA470A (2011, revised 2017): sequencing with EN and PG, ratiometric and simultaneous start-up. [ti.com/lit/an/slva470](https://www.ti.com/lit/an/slva470/slva470.pdf)
- **AM335x** · TI, *AM335x Sitara Processors* datasheet, SPRS717L (revised March 2020); §6.1 power supplies (power-up sequencing figures with PWRONRSTn), §6.1.2 power-down sequencing. [ti.com am3358.pdf](https://www.ti.com/lit/ds/symlink/am3358.pdf)
- **TPS22918** · TI, *TPS22918 5.5-V, 2-A, 52-mΩ On-Resistance Load Switch* datasheet, SLVSD76C (2017); §8.3.2 quick output discharge (QOD). [ti.com tps22918.pdf](https://www.ti.com/lit/ds/symlink/tps22918.pdf)
- **Wikipedia** · [Inrush current](https://en.wikipedia.org/wiki/Inrush_current), [Power-on reset](https://en.wikipedia.org/wiki/Power-on_reset), [Bleeder resistor](https://en.wikipedia.org/wiki/Bleeder_resistor).
- **AoE3** · Horowitz & Hill, *The Art of Electronics*, 3rd ed. (Cambridge, 2015), chapter 9 (voltage regulation and power conversion).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`SEQ-1` Power sequencing: intermittent problems on power on or off](seq-1.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`SEQ-2` Feedback or bootstrap loops, e.g. EN set by a divider powered by the device's own output, never starts](seq-2.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`SEQ-3` SD card insertion inrush: no power switch or resistor; decoupling after that switch or resistor ≈ SEQ-6](seq-3.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`SEQ-4` Soft start circuits with a MOSFET or resistor as load; if load is specified, report performance](seq-4.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`SEQ-5` High voltage net without self-discharge resistors](seq-5.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`SEQ-6` Power switch turning hard on into a capacitive load (a downstream board, a hot-plug port): the inrush dips the source and resets the board's own parts. Slow turn-on, fast turn-off (gate RC with a diode, or a load switch with soft start)](seq-6.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`SEQ-7` Multi-rail part (SoC, FPGA, DDR) whose datasheet orders its supplies, with nothing on the board enforcing the order](seq-7.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`SEQ-8` Reset of a multi-rail part released by an RC alone, not gated by its rails being valid: no supervisor or PGOOD chain](seq-8.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`SEQ-9` Output capacitors not discharged at power-off for a part that needs a full power-on reset: a quick off-on leaves it half powered](seq-9.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |

<!-- berc:checks-end -->

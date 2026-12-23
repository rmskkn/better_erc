# `DBG-23` Spare GPIOs not brought to pads or a header for bodges and debug

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on `NET-7`, `NET-12` |

**Data it needs:** graph, part classes, rails, pin roles.

<!-- berc:facts-end -->

**Looks at.** GPIO pins (`NET-7`) of MCUs, SoCs and FPGAs whose footprint is a leadless package (QFN, DFN, SON, MLF, BGA, LGA, CSP), and the test points and headers on their nets.

**What it catches.** A controller with free GPIOs under a leadless package, and no GPIO of it on a pad for spare use. One finding for the controller, however many pins are free. In a package with leads a wire can be soldered to the pin itself, so nothing is reported there.

**Why it matters.** A free GPIO on a pad is the material of every rework: a wire to a signal the design forgot, a scope trigger from firmware, a timing measurement, a second UART. On a QFN, an unrouted pin is out of reach.

**Example.** The reset of a USB hub is wired to PF2 of an STM32G0, which is the MCU's NRST. The rework cuts the trace and wires the reset to the only free pin of the MCU. If that pin is unrouted under the QFN, the fix needs a respin.

**How to check.** List the GPIOs connected to nothing. Then look for one GPIO that goes to a test point or header, directly or over a series resistor, with no other active part on the net. Debug and boot pins do not count, nor do the contacts of a card, USB or cable socket.

**Fix.** Route spare GPIOs to test points or a 2.54 mm header footprint, and tie their default in firmware (`WIRE-8`, `WIRE-9` for unused pins).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-23` reports on it.

### `dbg-23_spare_gpios`

<div class="berc-sheet" markdown>
![The test schematic dbg-23_spare_gpios](../../assets/schematics/dbg-23_spare_gpios.svg#only-light){ width="2557" }
![The test schematic dbg-23_spare_gpios](../../assets/schematics/dbg-23_spare_gpios-dark.svg#only-dark){ width="2557" }
</div>

```text
  suggestion DBG-23 #7bq    U1.4 (PA1) and U1.6 (PA3) are free, and no GPIO of U1 is on a test point or header for spare use: in its package (QFN-48-1EP_7x7mm_P0.5mm_EP5.6x5.6mm) none can be reached for a rework
                            part U1
                            related: pin U1.4, pin U1.6
                            fix: a test point, or a pad of an unfitted header, on one or two of the free GPIOs
  suggestion DBG-23 #nv3    U6.4 (PA1), U6.5 (PA2) and U6.6 (PA3) are free, and no GPIO of U6 is on a test point or header for spare use: in its package (WSON-8-1EP_3x3mm_P0.5mm_EP1.6x2.0mm) none can be reached for a rework
                            part U6
                            related: pin U6.4, pin U6.5, pin U6.6
                            fix: a test point, or a pad of an unfitted header, on one or two of the free GPIOs
```

<!-- berc:generated-end -->

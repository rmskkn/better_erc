# `SER-18` SPI chip select shared, or a MISO that does not tri-state

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7 |

**Missing:** slaves other than logic outputs that hold MISO when deselected; no part data states it.

**Data it needs:** graph, part classes, values, rails, pin roles.

<!-- berc:facts-end -->

**Looks at.** The chip select, clock and data-out pins of SPI slaves by name, the nets they are on (also through one series part), and logic outputs on the slaves' MISO.

**What it catches.** Two or more SPI slaves with the same chip select, the same clock and the same MISO. Also a logic part without an output enable, such as a shift register, whose push-pull output is on the MISO of a slave.

**Why it matters.** With a shared CS both slaves answer at once: MISO is a fight between two push-pull outputs and writes reach both. An output that keeps driving MISO while its part is not selected corrupts every read from the other slaves.

**Example.** A 74HC165 reads eight buttons on the SPI bus of a flash. Its Q7 output has no enable and drives MISO all the time, so the flash reads fail whenever Q7 and the flash disagree.

**How to check.** Group the slaves by CS net, then compare their clock and MISO nets. Slaves in a daisy chain, or with a MISO line each, share a CS on purpose and are not reported; neither are parts with address pins, which decide among themselves who answers. On each MISO with a slave, look for logic outputs that are push-pull and have no output enable. A slave of another kind that does not release MISO is not reported: symbols often type a tri-state SDO as a plain output, and part data has no entry for it. An SD card in SPI mode releases its output when CS goes high, but some cards want extra clocks first: that is for the firmware.

**Fix.** One CS per slave. For an output that does not release MISO, a tri-state buffer (74LVC1G125) enabled by its CS, or a separate bus.

**References.** Wikipedia, Serial Peripheral Interface "Multidrop configuration"; ELM MMC/SDC "Consideration on Multi-slave Configuration"; PJRC SPI (step 2, tri-state buffer).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-18` reports on it.

### `ser-18_shared_chip_select`

<div class="berc-sheet" markdown>
![The test schematic ser-18_shared_chip_select](../../assets/schematics/ser-18_shared_chip_select.svg#only-light){ width="2613" }
![The test schematic ser-18_shared_chip_select](../../assets/schematics/ser-18_shared_chip_select-dark.svg#only-dark){ width="2613" }
</div>

```text
  error      SER-18 #sef    U2 and U3 share the chip select /CS_AB and the data line /SPI_MISO: they answer at the same time and their outputs drive against each other (estimate)
                            net /CS_AB, part U2, part U3
                            related: net /SPI_MISO
                            U2.1 (CS) = active-low chip select (assumed pin name `CS` on a IC, usual polarity)
                            U3.1 (CS) = active-low chip select (assumed pin name `CS` on a IC, usual polarity)
                            fix: a chip select of its own for each slave
  error      SER-18 #hxz    U8.9 (Q7) drives /SPI_MISO all the time, and U2, U3 and U5 answers on the same line: the two outputs drive against each other
                            net /SPI_MISO, pin U8.9
                            related: part U2, part U3, part U5
                            U8.9 = push-pull output (sch ser-18_shared_chip_select.kicad_sch)
                            fix: a tri-state buffer (74LVC1G125) enabled by this part's chip select, or a data line of its own
```

<!-- berc:generated-end -->

# `PAS-34` Ferrite bead where an inductance is needed

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-6, NET-23, NET-24 |

**Missing:** low-frequency filtering.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following. **Folds in:** [`DEC-4`](../dec/dec-4.md).

<!-- berc:facts-end -->

**Looks at.** What is between a converter's switching node and its output or input rail, and the order codes of the parts whose value is an inductance.

**What it catches.** A ferrite bead in a converter's power stage in place of an inductor, or in an LC filter whose design used an inductance value.

**Why it matters.** A bead is built to be a resistor in its band: it dissipates noise instead of storing energy. Below the band it is a small inductance whose value is not specified and collapses with DC bias (by up to 90 % at half its rated current, ADI). A computed LC filter therefore has the wrong corner, and a bead in a power stage saturates.

**Example.** A "600 Ω" bead used as the inductor of a 1 MHz boost converter.

**How to check.** Report a bead that takes the place of a converter's inductor, and a part whose value is an inductance while the order code is that of a bead.

better_erc (`erc_checks/src/pas/pas_34.rs`) looks at the switching node of each switching converter. A bead from there to a rail with no inductor at the node is one finding. A bead in front of an inductor is not reported. A part counts as a bead by its symbol, or by an order code that its maker's numbering reads as a bead. The second finding is an inductor whose value is written in henries (`10uH`) and of which one of the order codes is a bead. A bead that filters frequencies below its band is not found: nothing in the schematic states the frequencies.

**Fix.** An inductor with a specified inductance and saturation current, or a bead chosen for the frequency band with its DC-bias curve.

**References.** Analog Devices AN-1368, Ferrite Bead Demystified, regions of the impedance curve and DC bias current considerations ([analog.com](https://www.analog.com/media/en/technical-documentation/application-notes/AN-1368.pdf)).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-34` reports on it.

### `pas-34_beads_as_inductors`

<div class="berc-sheet" markdown>
![The test schematic pas-34_beads_as_inductors](../../assets/schematics/pas-34_beads_as_inductors.svg#only-light){ width="2752" }
![The test schematic pas-34_beads_as_inductors](../../assets/schematics/pas-34_beads_as_inductors-dark.svg#only-dark){ width="2752" }
</div>

```text
  warning    PAS-34 #vcw    L1 between the switching node /SW1 of U1 and +5V_A is a ferrite bead: it saturates and turns the ripple current into heat instead of storing its energy
                            part L1, part U1
                            related: net +5V_A, net /SW1
                            L1 is a ferrite bead = BLM18HG601SN1D (derived the maker's part numbering)
                            fix: a power inductor of the value the converter's datasheet asks for, with a saturation current above the peak current
  warning    PAS-34 #8sp    L3 between the switching node /SW3 of U3 and +5V_C is a ferrite bead: it saturates and turns the ripple current into heat instead of storing its energy
                            part L3, part U3
                            related: net +5V_C, net /SW3
                            L3 is a ferrite bead = BLM18HG601SN1D (derived the maker's part numbering)
                            fix: a power inductor of the value the converter's datasheet asks for, with a saturation current above the peak current
  warning    PAS-34 #cfn    L5 is 10 µH by its value, and its order code BLM18KG221SN1D is a ferrite bead, which has no specified inductance
                            part L5
                            L5 order code = BLM18KG221SN1D (derived the maker's part numbering)
                            fix: the order code of an inductor of that value, or the bead's impedance as the value if a bead is meant
                            input in1:18b686da8490b05a
```

<!-- berc:generated-end -->

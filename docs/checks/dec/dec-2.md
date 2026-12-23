# `DEC-2` Recommended decoupling values

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, RPT-1 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The capacitors that the part data asks for at supply inputs, and the capacitors from those rails to ground. A part without such an entry is not checked.

**What it catches.** Decoupling that differs from what the part's datasheet or hardware guide recommends: fewer or smaller capacitors, a missing bulk capacitor, or a value outside the stated range.

**Why it matters.** Vendors size decoupling for the part's current profile and internal regulators; boards that follow a generic "100 nF per pin" rule miss the bulk capacitor the part needs for load steps, or the specific value an internal regulator was characterised with. The result is marginal behaviour that shows up only at temperature or with a busy firmware.

**Example.** An STM32F4 board with 100 nF on each VDD pin but no 4.7 µF on the rail: AN4488 §8.3 asks for 100 nF per supply pair *and* one tantalum or ceramic of at least 4.7 µF (typically 10 µF).

**How to check.** Needs a per-part rule (pin group → capacitors and values) in the library; sum the capacitors on the rail and compare with what its parts ask for together.

better_erc (`erc_checks/src/dec/dec_2.rs`) adds up the capacitors from a rail to ground and the capacitance that the datasheets of the parts on it ask for at their supply inputs, and reports a rail that has less: a minimum counts as it is, a typical value to one half (`value_share_min`, a chosen value). One finding for a rail, with every part and its datasheet. A rail with no capacitor at all is reported by `DEC-1`, a capacitor whose value does not read leaves the rail unjudged, and pins other than supply inputs belong to `DEC-3` and `DEC-5`. How many capacitors there are for the pins is counted by `DEC-7`.

**Fix.** Match the datasheet; where it is silent, 100 nF per pin plus 1-10 µF per rail is the usual default.

**References.** AN4488 §8.3; AN2586 §6.4; MT-101 "Types of decoupling capacitors".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DEC-2"]`, or for one run with `--set DEC-2.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DEC-2.value_share_min` | 0.5 | the share of a typical value that is enough; a minimum of a datasheet holds as it is |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DEC-2` reports on it.

### `dec-2_too_little_on_a_rail`

<div class="berc-sheet" markdown>
![The test schematic dec-2_too_little_on_a_rail](../../assets/schematics/dec-2_too_little_on_a_rail.svg#only-light){ width="1834" }
![The test schematic dec-2_too_little_on_a_rail](../../assets/schematics/dec-2_too_little_on_a_rail-dark.svg#only-dark){ width="1834" }
</div>

```text
  suggestion DEC-2 #1kh     +3V3 has 400 nF to ground (C1, C2, C3 and C4): the datasheet asks for 4.7 µF at U1.16 (VDD) and U1.32 (VDD)
                            net +3V3
                            related: part C1, part C2, part C3, part C4, part U1, pin U1.16, pin U1.32
                            capacitance = 400 nF (derived the capacitors from the rail to ground taken together)
                            required at U1.16 (VDD) and U1.32 (VDD) = 4.7 µF (DS12288 figure 16 p. 81, one of 4.7 µF beside 100 nF at each pin) (partdb builtin:st/stm32g474.toml STM32G474)
                            fix: the capacitors the datasheet draws at its supply pins, the large one on the rail and 100 nF at each pin
                            input in1:1b4dfbbab44bb09b
  suggestion DEC-2 #nk4     +5V_B has 1 µF to ground (C9): the datasheets ask for at least 1 µF at U4.1 (IN) and at least 1 µF at U5.1 (IN)
                            net +5V_B
                            related: part C9, part U4, part U5, pin U4.1, pin U5.1
                            capacitance = 1 µF (derived the capacitors from the rail to ground taken together)
                            required at U4.1 (IN) = at least 1 µF (SBVS320D table 5.3 p. 4) (partdb builtin:ti/tlv755p.toml TLV755P)
                            required at U5.1 (IN) = at least 1 µF (SBVS320D table 5.3 p. 4) (partdb builtin:ti/tlv755p.toml TLV755P)
                            fix: the capacitors the datasheet draws at its supply pins, the large one on the rail and 100 nF at each pin
                            input in1:aaa5b3f7a5deb6ba
```

<!-- berc:generated-end -->

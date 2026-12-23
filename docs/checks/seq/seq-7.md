# `SEQ-7` Multi-rail part whose datasheet orders its supplies, with nothing enforcing the order

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-8, NET-7 |

**Missing:** the power-down order, times and voltage limits.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, power states, part data.

<!-- berc:facts-end -->

**Looks at.** The supply order in the [part data](../../part-database.md) (`supply_order`), and the converters and switches that bring up the rails of the part, with their enables.

**What it catches.** A SoC, FPGA, DDR memory or PMIC-fed processor whose datasheet specifies the order of its supply rails (or a maximum difference between them during ramps), on a board where those rails start independently: all ENs tied to the input, no PG chain, no sequencer.

**Why it matters.** Wrong order forward-biases internal diodes between domains, draws large currents through IO structures, latches up, or leaves IO pads in undefined states during start-up. The datasheet's power-up diagram is not a suggestion: parts outside it are out of spec, and the failure may be a slow degradation instead of a dead board.

**Example.** AM335x: Figures 6-2 to 6-6 of the datasheet give the power-up order of the RTC, 1.8 V, DDR, 3.3 V and core supplies, with PWRONRSTn released last, and note H adds that VDDS must come up before the other 1.8 V supplies when they come from separate regulators. Four bucks with EN tied to 5 V start in whatever order their soft starts give.

**How to check.** For each pair of supplies that the part data puts in order, follow both rails back to their sources. The order holds when the later rail is made from the earlier one or enabled by it. There are three findings:

- the earlier rail is made from the later one or enabled by it, so it always comes second.
- the earlier rail can be off while the later one is on, because of an absent source or a switch.
- two converters make the rails and both start by themselves, so their soft starts decide.

Quiet when an MCU, a sequencer or another part drives an enable on the way, because it may do so in the right order; when a capacitor on an enable delays one of the converters; and when both rails come straight from connectors. The order at power-down and a limit on the time or the voltage between two supplies are not checked.

**Fix.** A PMIC made for the part, or EN of each regulator from the previous one's PG (SLVA470 §2), or a sequencer; the power-down order too (AM335x §6.1.2).

**References.** AM335x §6.1 (Figures 6-2 to 6-6, power-up sequencing), §6.1.2 (power-down sequencing); SLVA470 §2.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SEQ-7` reports on it.

### `seq-7_supply_order`

<div class="berc-sheet" markdown>
![The test schematic seq-7_supply_order](../../assets/schematics/seq-7_supply_order.svg#only-light){ width="2694" }
![The test schematic seq-7_supply_order](../../assets/schematics/seq-7_supply_order-dark.svg#only-dark){ width="2694" }
</div>

```text
  warning    SEQ-7 #6b3     U2 needs AVDDH and DVDDH (+3V3_B) up before DVDDL, AVDDL and AVDDL_PLL (+1V2_B), but U11 and U12 start by themselves, in any order
                            net +1V2_B, net +3V3_B, part U2
                            related: part U11, part U12, pin U2.1, pin U2.2, pin U2.3, pin U2.4, pin U2.5
                            supply order = AVDDH and DVDDH before DVDDL, AVDDL and AVDDL_PLL (datasheet DS00002117F figure 7-5 p. 62, note 1)
                            fix: the enable of the later supply from the power-good output or the rail of the earlier one, a sequencer, or a load switch for the later supply
                            input in1:0e8412370034b899
  warning    SEQ-7 #vzj     U1 needs VDD1.8 (+1V8_A) up before VDDIO (+3V3), but +1V8_A comes up only after +3V3
                            net +1V8_A, net +3V3, part U1
                            related: pin U1.1, pin U1.2
                            supply order = VDD1.8 before VDDIO (datasheet USB3315-2.1 section 5.5.3 p. 26; VDDIO stays below 0.7 V while VDD1.8 is off, table 3.1 p. 12)
                            fix: the enable of the later supply from the power-good output or the rail of the earlier one, a sequencer, or a load switch for the later supply
                            input in1:982c2dc79d25a33e
  warning    SEQ-7 #5x3a    U3 needs VDD1.8 (+1V8_C) up before VDDIO (+3V3), but +1V8_C is off when U20.3 (PA0) switches off U13.3 (EN), while +3V3 is on
                            net +1V8_C, net +3V3, part U3
                            related: part U13, part U20, pin U3.1, pin U3.2, pin U13.3, pin U20.3
                            +1V8_C off while +3V3 is on = +1V8_C off (derived power state `+1V8_C off`)
                            supply order = VDD1.8 before VDDIO (datasheet USB3315-2.1 section 5.5.3 p. 26; VDDIO stays below 0.7 V while VDD1.8 is off, table 3.1 p. 12)
                            fix: the enable of the later supply from the power-good output or the rail of the earlier one, a sequencer, or a load switch for the later supply
                            input in1:a735c4d0720727ef
```

<!-- berc:generated-end -->

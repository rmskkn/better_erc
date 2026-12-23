# `SEQ-3` SD card insertion inrush

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-5 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following. **Folds in:** [`SEQ-6`](seq-6.md).

<!-- berc:facts-end -->

**Looks at.** The VDD pin of each SD socket, what feeds its net (load switches, transistors, resistors, ferrite beads), the other parts on the same rail, and the capacitors on the card's side.

**What it catches.** An SD or microSD socket whose VDD is on the rail of an MCU or another IC with no power switch or series resistor between. A ferrite bead, a fuse or a resistor below 1 Ω, such as a current shunt, counts as none. A switch or resistor that takes power from the rail to another load does not count either. Also a socket behind a switch or resistor with no capacitor on the card's side of it. A rail that feeds the card alone, or the card and the parts on its signal lines, is not reported.

**Why it matters.** A card carries its own decoupling capacitance, and an inserted card charges it from the rail in microseconds. The rail dips, the MCU sharing it browns out or resets, and the card itself may not reach a clean power-on reset. A power switch also lets firmware power-cycle a card that hangs, which the SD protocol has no other way to recover.

**Example.** A microSD socket on the MCU's `+3V3` with 100 nF: hot insertion of a card with ~10 µF dips `+3V3` by hundreds of mV and resets the MCU. With a TPS22918-class load switch with a slow rise time and the 4.7 µF on the card side, the dip stays in the noise.

**How to check.** Find the socket and follow its VDD pin. If it reaches the rail of other ICs through nothing that limits the current, report it. If a switch or resistor is there, the capacitors must sit between it and the socket. The limit of 1 Ω is a chosen value: a resistor that small lets more than 3 A through at 3.3 V.

**Fix.** A load switch with slew-rate control (or a PMOS with an RC on the gate, `SEQ-6`) driven by a GPIO, card decoupling after it.

**References.** SLVA670 §1.1 (effects of load capacitance), §2 (problems caused by inrush current), §3.3 (integrated load switches); Wikipedia, Inrush current.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SEQ-3"]`, or for one run with `--set SEQ-3.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SEQ-3.max_series` | 100 ohm | the largest resistor taken to feed the card's supply rather than to pull it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SEQ-3` reports on it.

### `seq-3_card_supply`

<div class="berc-sheet" markdown>
![The test schematic seq-3_card_supply](../../assets/schematics/seq-3_card_supply.svg#only-light){ width="2954" }
![The test schematic seq-3_card_supply](../../assets/schematics/seq-3_card_supply-dark.svg#only-dark){ width="2954" }
</div>

```text
  warning    SEQ-3 #d1k     J21.4 (VDD) is on +3V0 with U21 and nothing limits the current: an inserted card charges its capacitors from the rail, which dips
                            net +3V0, part J21
                            related: part U21, pin J21.4
                            fix: a load switch with a slow turn-on that a GPIO controls, or a series resistor of a few ohms, with the card's capacitors behind it
  warning    SEQ-3 #x28     J1.4 (VDD) is on +3V3 with U2 and U22 and nothing limits the current: an inserted card charges its capacitors from the rail, which dips
                            net +3V3, part J1
                            related: part U2, part U22, pin J1.4
                            fix: a load switch with a slow turn-on that a GPIO controls, or a series resistor of a few ohms, with the card's capacitors behind it
  warning    SEQ-3 #9kz     J22.4 (VDD) is on /VDD_SD22 with U2 and U22 and nothing limits the current: an inserted card charges its capacitors from the rail, which dips
                            net /VDD_SD22, part J22
                            related: part U2, part U22, pin J22.4
                            fix: a load switch with a slow turn-on that a GPIO controls, or a series resistor of a few ohms, with the card's capacitors behind it
  warning    SEQ-3 #h7w     J2.4 (VDD) is on /VDD_SD2 with U2 and U22 and nothing limits the current: an inserted card charges its capacitors from the rail, which dips
                            net /VDD_SD2, part J2
                            related: part U2, part U22, pin J2.4
                            fix: a load switch with a slow turn-on that a GPIO controls, or a series resistor of a few ohms, with the card's capacitors behind it
  warning    SEQ-3 #f0w     J3.4 (VDD) is fed through Q1, and no capacitor is on /VDD_SD3: the card has no decoupling on its side
                            net /VDD_SD3, part J3
                            related: part Q1, pin J3.4
                            fix: the card's decoupling capacitors at the socket, behind the switch or resistor
```

SEQ-3 also fires on the test schematics of other checks: `conn-16_floating_shell`, `conn-18_supply_next_to_ground`, `dbg-13_card_without_warning`, `dbg-13_watched_input`, `hs-3_buffered_clock`, `mem-12_card_power`, `mem-1_sd_pull_ups`, `mem-3_clk_and_detect_pulls`.

<!-- berc:generated-end -->

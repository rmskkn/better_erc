# `MEM-12` SD card power not switchable

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-5, NET-10 |

**Missing:** hosts behind a connector, eMMC parts.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, power states.

<!-- berc:facts-end -->

**Looks at.** The supply pin of each card socket, the parts between it and its source, the power states of the board, and the part on the command and clock lines of the card.

**What it catches.** An SD socket whose VDD comes straight from a rail (or through a resistor, ferrite or fuse), with no load switch or regulator enable that firmware controls.

**Why it matters.** Some card states are left only by removing power: after the switch to 1.8 V signalling for UHS-I the card returns to 3.3 V only through a power cycle, so a host that resets warm cannot re-initialise it; and a card that hangs after a brown-out or an interrupted write answers no command until it loses power. Without a switch the only cure is unplugging the card or the board, which is no cure for a logger in the field. A switch also lets firmware start the card with a controlled ramp and cut it in sleep.

**Example.** A board feeds the card socket's VDD from its 3.3 V rail through 2.2 Ω, with no switch: a card in a bad state stays there until the whole board loses power.

**How to check.** Take the sockets whose command or clock line reaches an MCU, a processor or an FPGA, also through resistors and translators. The card cannot be switched when its supply is that of the host itself, directly or through ferrites, fuses, inductors and resistors of up to 100 Ω. Nor can it when it comes from another regulator and no power state of the board takes it off while the host is on. A load switch, transistor or regulator that a pin of a programmable part enables passes. A supply that cannot be followed back to its source is not judged.

**Fix.** A small load switch (TPS22917 class, with output discharge) on the card's VDD, enabled by a GPIO with a pull to "off", and the SD lines driven low or tri-stated while it is off so the card is not fed through its IOs (`BKF`).

**References.** SD PLS (power-up, signal voltage switch); Wikipedia, SD card "UHS-I".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MEM-12` reports on it.

### `mem-12_card_power`

<div class="berc-sheet" markdown>
![The test schematic mem-12_card_power](../../assets/schematics/mem-12_card_power.svg#only-light){ width="3401" }
![The test schematic mem-12_card_power](../../assets/schematics/mem-12_card_power-dark.svg#only-dark){ width="3401" }
</div>

```text
  suggestion MEM-12 #73f    J1.4 (VDD) is on +3V3, the supply of U1: U1 cannot take the card's power away, so a card that hangs, or one left in 1.8 V signalling, stays there until the whole board is off
                            pin J1.4
                            related: net +3V3, part U1
                            fix: a load switch with output discharge in the card's supply, its enable on a GPIO with a pull to off, and the card's lines low or floating while it is off
  suggestion MEM-12 #39r    J2.4 (VDD) is on /VDD_SD2, fed from +3V3, the supply of U2, with no switch between: U2 cannot take the card's power away, so a card that hangs, or one left in 1.8 V signalling, stays there until the whole board is off
                            pin J2.4
                            related: net +3V3, net /VDD_SD2, part U2
                            fix: a load switch with output discharge in the card's supply, its enable on a GPIO with a pull to off, and the card's lines low or floating while it is off
  suggestion MEM-12 #3st    J3.4 (VDD) is on /VDD_SD3, which is up whenever +3V3, the supply of U3, is: U3 cannot take the card's power away, so a card that hangs, or one left in 1.8 V signalling, stays there until the whole board is off
                            pin J3.4
                            related: net +3V3, net /VDD_SD3, part U3
                            fix: a load switch with output discharge in the card's supply, its enable on a GPIO with a pull to off, and the card's lines low or floating while it is off
```

MEM-12 also fires on the test schematics of other checks: `conn-18_supply_next_to_ground`, `dbg-13_card_without_warning`, `dbg-13_watched_input`, `seq-3_card_supply`.

<!-- berc:generated-end -->

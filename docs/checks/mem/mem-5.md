# `MEM-5` SD card detect wired to the wrong pins

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7 |

**Missing:** the detect polarity the firmware assumes; sockets without part data.

**Data it needs:** graph, part classes, values, rails.

<!-- berc:facts-end -->

**Looks at.** The card-detect and shell pins of each SD socket, what they are connected to, the pull resistors on the detect line, and how the [part database](../../part-database.md#card-detect-switch) says the socket's switch is built.

**What it catches.** A detect input that reads the same with and without a card, because of how the switch is wired:

- The switch closes to the shell and has several pads for its one contact, and one of those pads is on ground or a rail.
- The switch closes to the shell, and the shell is connected to nothing.
- The switch lies between two contacts, and both are on one net, or one is connected to nothing.
- The input is pulled to the level that the switch closes to.

The last case is also found on a socket without part data, when one detect pin is on ground or a rail and the other one is pulled to the same level. A detect contact that reaches no signal is taken as not used.

**Why it matters.** Micro-SD sockets implement detect in several ways: a switch between two dedicated pins, a contact that closes against the grounded shell, normally open or normally closed. The generic library symbol (two DET pins and a shield) hides which one the footprint really has. Wired against the socket, the input reads the same with and without a card, and firmware either never mounts the card or keeps polling a card that is not there.

**Example.** The drawing of a GCT MEM2061-01 shows a card-detect contact with two solder pads. The contact closes to the grounded shell without a card and opens when one is inserted. A schematic uses KiCad's generic `Micro_SD_Card_Det2` symbol for it, with DET_A on an MCU input with a 10 kΩ pull-up, and DET_B and the shield on GND. The symbol shows a switch between two pins, but on this socket both pins are the same contact: the input is always low.

**How to check.** Read in the socket's drawing which pins form the switch and what it closes to. The detect contact needs a pull to the opposite level and an input, and no other pad of the same contact may be on ground. The firmware needs to know the polarity: whether the switch is open or closed with a card is not checked.

**Fix.** Wire per the socket's switch circuit, pull the detect contact up to the IO rail, and write down the polarity (low = card present or absent) on the schematic for the firmware.

**References.** GCT MEM2061 drawing, "Card Detect Switch Circuit" and "Recommended PCB Layout"; Molex drawing SD-104031-001, card detect switch table; Same Sky MSD-1-A, p. 3, "Card status".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MEM-5` reports on it.

### `mem-5_card_detect_switch`

<div class="berc-sheet" markdown>
![The test schematic mem-5_card_detect_switch](../../assets/schematics/mem-5_card_detect_switch.svg#only-light){ width="2752" }
![The test schematic mem-5_card_detect_switch](../../assets/schematics/mem-5_card_detect_switch-dark.svg#only-dark){ width="2752" }
</div>

```text
  warning    MEM-5 #af5     J1.9 (DET_B) is on GND, but the switch of this socket closes to the shell and J1.10 (DET_A) is the same contact: the detect input reads the same with and without a card
                            net /DET1, part J1, pin J1.9, pin J1.10
                            related: net GND
                            J1 detect switch = closes to the shell (datasheet MEM2061 p. 1, card detect switch circuit and recommended PCB layout)
                            fix: every pad of the detect contact on the input with its pull-up, the shell on ground
                            input in1:339714ff0f301021
  warning    MEM-5 #0qx     the switch of J3.9 (DET_B) and J3.10 (DET_A) closes to the shell, and J3.11 (SHIELD) is connected to nothing: the detect input reads the same with and without a card
                            net /DET3, part J3, pin J3.11
                            related: pin J3.9, pin J3.10
                            J3 detect switch = closes to the shell (datasheet MEM2061 p. 1, card detect switch circuit and recommended PCB layout)
                            fix: the shell on ground
                            input in1:339714ff0f301021
  warning    MEM-5 #jdk     J4.9 (DET_B) and J4.10 (DET_A) are the two sides of the switch, both on /DET4: the detect input reads the same with and without a card
                            net /DET4, part J4, pin J4.9, pin J4.10
                            J4 detect switch = between two contacts (datasheet SD-104031-001 p. 1, card detect switch table)
                            fix: one contact on ground, the other on the input with a pull-up
                            input in1:80fce684a903b4de
  warning    MEM-5 #s9v     J6.10 (DET_A) is pulled down by R6, and the switch closes it to J6.9 (DET_B) on GND: the detect input reads the same with and without a card
                            net /DET6, part J6, pin J6.9, pin J6.10
                            related: net GND, part R6
                            fix: a pull to the opposite level, a pull-up for a switch to ground
  warning    MEM-5 #jyh     J7.9 (DET_B) is pulled down by R7, and its switch closes to the grounded shell: the detect input reads the same with and without a card
                            net /DET7, part J7, pin J7.9
                            related: net GND, part R7, pin J7.10
                            J7 detect switch = closes to the shell (datasheet MEM2061 p. 1, card detect switch circuit and recommended PCB layout)
                            fix: a pull-up to the supply of the input in place of the pull-down
                            input in1:339714ff0f301021
  warning    MEM-5 #d86     J8.9 (DET_B) is one side of the switch and is connected to nothing: the detect input reads the same with and without a card
                            net /DET8, part J8, pin J8.9, pin J8.10
                            J8 detect switch = between two contacts (datasheet SD-104031-001 p. 1, card detect switch table)
                            fix: one contact on ground, the other on the input with a pull-up
                            input in1:80fce684a903b4de
```

<!-- berc:generated-end -->

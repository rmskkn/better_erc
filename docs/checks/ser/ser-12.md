# `SER-12` RS-485 A/B or CAN H/L swapped against the connector's pinout

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, CFG-2 |

**Missing:** connectors without a stated pinout, except CAN on a 9-pin D-sub; mirrored footprints.

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The contacts of each connector on the bus lines of a CAN or RS-485 transceiver, followed through chokes, fuses, ties and series resistors up to 47 Ω; the signal the connector's [internals](../../part-internals.md) name for each contact; for CAN on a 9-pin D-sub without them, the CiA pinout.

**What it catches.** CANH on the contact documented for CANL, or the transceiver's A on the contact documented for B, and the other way round.

**Why it matters.** A swapped differential pair inverts every bit. A CAN node with H/L swapped reads the dominant bits of the others as recessive, and they read its dominant bits as recessive. No node acknowledges it, it goes error-passive, and it disturbs their frames while it sends; RS-485 swapped reads inverted data, which a UART turns into framing errors. RS-485 adds a naming trap: the standard's A is the inverting line, most transceiver datasheets name the non-inverting pin A, and Profibus calls the green wire A. Two products wired "A to A" can be inverted against each other.

**Example.** A CAN adapter brings CAN out on a DE-9 plug: the de facto pinout (CiA 303-1) puts CAN_L on pin 2, ground on pin 3, CAN_H on pin 7. A footprint whose pin numbering runs mirrored (plug vs receptacle) swaps 2 and 7 without a single wrong label on the schematic.

**How to check.** State the pinout in the project file, `signal` in `[parts.REF.pins]` or an `[internals.NAME]` entry: `CAN_H` and `CAN_L`, or `A` and `B` as the transceiver's datasheet names them (`RS485_A` reads too). Each contact whose signal names the other line is reported, one finding per connector. A 9-pin D-sub without a stated pinout is compared with CAN_L on pin 2 and CAN_H on pin 7, and reported only when both lines are exchanged; one line on another pin is another pinout. Any other connector without a stated pinout is not judged, and neither is a footprint with mirrored pin numbers.

**Fix.** Swap in the schematic, or in the footprint if the pin numbers are mirrored; put the pinout and the A/B convention on the silkscreen.

**References.** CiA 106 (before: CiA 303-1) table 2, D-sub 9-pin connector; Wikipedia, CAN bus "Layers" (DE-9 pin-out); Wikipedia, RS-485 "Signals" (A/B naming); SLOA101 §5.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SER-12"]`, or for one run with `--set SER-12.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SER-12.max_series` | 47 ohm | the largest resistor in series with a line that the line is followed through |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-12` reports on it.

### `ser-12_swapped_bus_lines`

<div class="berc-sheet" markdown>
![The test schematic ser-12_swapped_bus_lines](../../assets/schematics/ser-12_swapped_bus_lines.svg#only-light){ width="3990" }
![The test schematic ser-12_swapped_bus_lines](../../assets/schematics/ser-12_swapped_bus_lines-dark.svg#only-dark){ width="3990" }
</div>

```text
  error      SER-12 #bpv    CAN bus of U1 on J1: J1.2 carries CANH, where the pinout has CANL and J1.7 carries CANL, where the pinout has CANH
                            part J1, part U1
                            related: net /CAN1_H, net /CAN1_L, pin J1.2, pin J1.7
                            J1.2 by the pinout = CANL (datasheet CiA 106 (before: CiA 303-1) table 2, D-sub 9-pin connector)
                            J1.7 by the pinout = CANH (datasheet CiA 106 (before: CiA 303-1) table 2, D-sub 9-pin connector)
                            fix: exchange the two lines at the connector, or correct the stated pinout
  error      SER-12 #ev4    CAN bus of U3 on J3: J3.1 carries CANH, where the pinout has CANL and J3.2 carries CANL, where the pinout has CANH
                            part J3, part U3
                            related: net /CAN3_H, net /CAN3_L, pin J3.1, pin J3.2
                            J3.1 by the pinout = CANL (project ser-12_swapped_bus_lines.berc.toml parts.J3.pins."1")
                            J3.2 by the pinout = CANH (project ser-12_swapped_bus_lines.berc.toml parts.J3.pins."2")
                            fix: exchange the two lines at the connector, or correct the stated pinout
  error      SER-12 #bzx    RS-485 bus of U5 on J5: J5.1 carries A, where the pinout has B and J5.2 carries B, where the pinout has A
                            part J5, part U5
                            related: net /RS5_A, net /RS5_B, pin J5.1, pin J5.2
                            J5.1 by the pinout = B (project ser-12_swapped_bus_lines.berc.toml parts.J5.pins."1")
                            J5.2 by the pinout = A (project ser-12_swapped_bus_lines.berc.toml parts.J5.pins."2")
                            fix: exchange the two lines at the connector, or correct the stated pinout
```

<!-- berc:generated-end -->

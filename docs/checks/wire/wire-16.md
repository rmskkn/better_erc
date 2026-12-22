# `WIRE-16` Bus mismatch

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3 |

**Data it needs:** schematic drawing, drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing: buses, bus entries, the names on both and the project's bus aliases.

**What it catches.** A net joined to a bus it is not a member of (`D[0..7]` with an entry labelled `D8`), a wire that enters a bus with no label at all, buses of different widths connected together, and ranges that start at different indices joined through a sheet pin.

**Why it matters.** A bus is drawing shorthand: what actually connects is each member by name. A member outside the bus definition connects to nothing through it, and two buses of different widths joined together leave the extra members open. The drawing shows a thick line going to the right place. Ranges are worse: KiCad joins the members of two vector buses by position, not by name, so a sheet pin `D[8..15]` on a bus `D[0..15]` puts `D0` on the `D8` inside the sheet.

**Example.** A bus `A[0..15]` from the MCU sheet joined through a sheet pin to `A[0..16]` on the memory sheet: `A16` is open on the SRAM side and floats, so the upper half of the memory appears at random.

**How to check.** Expand each bus name to its members, aliases included. Every entry's wire needs a label or sheet pin that is a member; a wire with a power symbol keeps the symbol's name and is not reported, nor is an entry whose wire reaches no pin. Where a bus carries several names, each member of one must be carried by another, or picked up by a label on the sheet: vectors match by position (`D[0..7]` and `DATA[0..7]` are a renamed bus), groups by member name (`USB1{DP DM}` and `USB2{DP DM}`). A vector joined to a group is not judged, and a bus without a name has no members to compare.

**Fix.** One bus definition per group, entries labelled with members that exist.

**References.** KiCad sections "Buses" and "Bus members"; checks "Net is graphically connected to a bus but not a bus member" (`net_not_bus_member`), "Buses are graphically connected but share no bus members", "Invalid connection between bus and net items" (`bus_to_net_conflict`).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only WIRE-16` reports on it.

### `wire-16_bus_members`

<div class="berc-sheet" markdown>
![The test schematic wire-16_bus_members](../../assets/schematics/wire-16_bus_members.svg#only-light){ width="1234" }
![The test schematic wire-16_bus_members](../../assets/schematics/wire-16_bus_members-dark.svg#only-dark){ width="1234" }
</div>

```text
  error      WIRE-16 #9fg   `A[0..3]` and `A[0..4]` are one bus here, but their members differ: nothing on it takes `A4` of `A[0..4]`
                            sheet /, label A[0..3], label A[0..4]
                            fix: define the bus with the same members at both ends
  error      WIRE-16 #11r   `D8` is drawn into bus `D[0..7]` at x 76.2 y 127 and is no member of it: it does not connect through the bus
                            sheet /, label D8
                            related: net /D8
                            fix: name the wire as a member of the bus, or add the member to the bus
  error      WIRE-16 #31k   `Q[0..7]` and `Q[4..7]` are one bus here, and KiCad joins their members by position across the sheet pin: `Q0` meets `Q4`
                            sheet /, label Q[0..7], label Q[4..7]
                            fix: give the sheet pin and the bus one range, and take the members a sheet needs off with bus entries
  error      WIRE-16 #d71   the wire of R3.1 enters bus `D[0..7]` at x 88.9 y 127 with no label: it is joined to no member
                            sheet /, pin R3.1
                            fix: label the wire with the member it carries, or remove the bus entry
```

<!-- berc:generated-end -->

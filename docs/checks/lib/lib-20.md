# `LIB-20` Placed footprint overrides the symbol's own `Footprint`

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| info | <span class="berc-dot berc-done">●</span> done | easy, depends on TOOL-10 |

**Data it needs:** graph, layout.

<!-- berc:facts-end -->

**Looks at.** The board file's footprint names and the `Footprint` field of the schematic's symbols.

**What it catches.** A board footprint (`Lib:Name`) that names a different library footprint than its schematic symbol does: the placed symbol's `Footprint` field, or when that is empty, the field of the schematic's copy of the library symbol. A footprint placed with no library nickname at all is not this: it is a legitimate case with nothing to compare the name against, and `LIB-17`'s broken-link check covers it instead.

**Why it matters.** The two usually agree because KiCad writes the board's footprint from the schematic's field at "Update PCB from Schematic". They drift apart when a footprint library is renamed or migrated (a vendor copy of a stock part, `VHRD_*`) and only one side of the project is updated, or when someone edits the board's footprint by hand without touching the schematic. Either way the review and the library tooling should look at what the board actually carries, not the symbol's possibly stale say-so, and the mismatch is worth a look even when it turns out to be a deliberate per-instance override.

**Example.** b153a's U201 (a USB hub) placed `VHRD_Package_QFP:LQFP-48` on the board while its library symbol's `Footprint` field still said the stock `Package_QFP:LQFP-48`, left behind by an earlier, partial library migration. `berc fp check` and `berc fp todo` took the symbol's field without a word; a footprint review of the symbol reviewed the stock footprint, not the one actually on the board.

**How to check.** For each board footprint with a schematic symbol: its own `Lib:Name` against the symbol's `Footprint` field (the placed symbol's, else the schematic's library copy), string equality after trimming, skipped when the board's own name has no library nickname. A field without a nickname is compared by the footprint name alone; one with a text variable is skipped. The footprint review tools compare against the library symbol itself: `FpEntry::footprint_overridden` (`berc fp check`, per board footprint, naming both) and `TodoEntry::overridden` (`berc fp todo`, per footprint hash and cover, the references that disagree).

**Fix.** Update the schematic symbol's `Footprint` field to match what the board places (`berc fp accept --footprint LIB:NAME`, or the app's Accept confirmation, writes it into the library and every schematic copy), or update the board from the schematic if the board is the one that is wrong.

**References.** None beyond the project's own history; `TOOL-10`, `IMP-19` (the writer).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-20` reports on it.

### `lib-20_board_footprint`

<div class="berc-sheet" markdown>
![The test schematic lib-20_board_footprint](../../assets/schematics/lib-20_board_footprint.svg#only-light){ width="1376" }
![The test schematic lib-20_board_footprint](../../assets/schematics/lib-20_board_footprint-dark.svg#only-dark){ width="1376" }
</div>

```text
  info       LIB-20 #2mq    J2: the board places Local_Headers:PinHeader_1x02_P2.54mm_Vertical, its symbol names Connector_PinHeader_2.54mm:PinHeader_1x02_P2.54mm_Vertical
                            part J2
                            placed footprint = Local_Headers:PinHeader_1x02_P2.54mm_Vertical (pcb lib-20_board_footprint.kicad_pcb)
                            Footprint field = Connector_PinHeader_2.54mm:PinHeader_1x02_P2.54mm_Vertical (sch lib-20_board_footprint.kicad_sch)
                            fix: set the symbol's Footprint field to what the board places, or update the board from the schematic
                            input in1:55d1722a29a73777
  info       LIB-20 #717    J4: the board places Local_Headers:PinHeader_1x02_P2.54mm_Vertical, its symbol names Connector_PinHeader_2.54mm:PinHeader_1x02_P2.54mm_Vertical
                            part J4
                            placed footprint = Local_Headers:PinHeader_1x02_P2.54mm_Vertical (pcb lib-20_board_footprint.kicad_pcb)
                            Footprint field = Connector_PinHeader_2.54mm:PinHeader_1x02_P2.54mm_Vertical (sch lib-20_board_footprint.kicad_sch)
                            fix: set the symbol's Footprint field to what the board places, or update the board from the schematic
                            input in1:55d1722a29a73777
```

<!-- berc:generated-end -->

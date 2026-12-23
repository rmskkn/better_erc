# `DRAW-38` Leader line crossing a wire, a part, a label or text

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-26 |

**Missing:** leaders from free texts or tables.

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry), graphic lines.

**What it catches.** A leader that runs through a wire, a bus, a part's body or pin, a power symbol, a field, a label, a text, a table or a sheet symbol on its way from a note box to what it points at. One finding per note box, with everything its leaders cross.

**Why it matters.** A leader drawn through things reads as a wire or hides what it crosses.

**How to check.** A leader is a dotted or dashed line of any colour that starts on a note box's border and ends away from any note box; pieces that share an end are one leader. Each of its pieces is held against the items on the sheet. Its note box, and what is grouped with or inside that box, do not count. Neither does its target: the symbol, label or text within `target_reach` of its tip, or the wire within `wire_reach`. A text counts as crossed when the line runs more than `text_inset` into its box.

The defaults of `target_reach`, `wire_reach` and `text_inset` are chosen values: one grid step, two grid steps and a fifth of a grid step.

**Fix.** Bend the leader around them in orthogonal or 45 degree pieces, or move the note.

**Scope.** Leaders from a free text or a table are not recognized.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-38"]`, or for one run with `--set DRAW-38.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRAW-38.target_reach` | 1.27 mm | how near a leader's tip a part, a label or a text is what it points at |
| `DRAW-38.wire_reach` | 2.54 mm | how near a leader's tip a wire is what it points at |
| `DRAW-38.text_inset` | 0.254 mm | how far into the box of a text a leader has to run to cross it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-38` reports on it.

### `draw-38_leader_crossings`

<div class="berc-sheet" markdown>
![The test schematic draw-38_leader_crossings](../../assets/schematics/draw-38_leader_crossings.svg#only-light){ width="1832" }
![The test schematic draw-38_leader_crossings](../../assets/schematics/draw-38_leader_crossings-dark.svg#only-dark){ width="1832" }
</div>

```text
  suggestion DRAW-38 #bgx   leader of text box "Leader over a part" runs through R3 body
                            sheet /, item text box "Leader over a part"
                            fix: bend it around them in orthogonal or 45 degree pieces, or move the note
  suggestion DRAW-38 #nad   leader of text box "Leader over a wire" runs through wire of GND
                            sheet /, item text box "Leader over a wire"
                            fix: bend it around them in orthogonal or 45 degree pieces, or move the note
```

<!-- berc:generated-end -->

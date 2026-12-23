# `DRAW-37` Note box that names a part or block and has no leader to it

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | judgement, depends on NET-26 |

**Missing:** notes about a block, free texts and lists; where the leader ends.

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** Text boxes, graphic lines, symbols.

**What it catches.** A note box about one part of its sheet that stands more than `beside` away from the part and has no leader. One candidate per sheet, with all such notes.

**Why it matters.** A note about a part that does not point at it makes the reader match references by eye.

**How to check.** A note is about a part when its text starts with the part's reference, after its kind if it names one (`Critical: Q1 ...`), and names no other part of the sheet. The distance runs from the box to the nearest thing drawn of the part. A leader is a dotted or dashed line of any colour that starts on the box's border and ends away from any note box. A note that frames the part, or is grouped with it, needs none.

The default of `beside` (10 mm) is a chosen value, not taken from a standard.

**Fix.** Draw a dotted leader from the note box to the part, or move the note beside it.

**Scope.** Notes that only mention a part, name several, or start as a list are left out, and so are free texts and notes about a block. Where the leader ends is not checked here.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-37"]`, or for one run with `--set DRAW-37.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRAW-37.beside` | 10 mm | a note box no farther than this from its part stands beside it and needs no leader |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-37` reports on it.

### `draw-37_note_without_leader`

<div class="berc-sheet" markdown>
![The test schematic draw-37_note_without_leader](../../assets/schematics/draw-37_note_without_leader.svg#only-light){ width="1649" }
![The test schematic draw-37_note_without_leader](../../assets/schematics/draw-37_note_without_leader-dark.svg#only-dark){ width="1649" }
</div>

```text
  suggestion DRAW-37 #xk1   note about a part on the sheet, away from it and with no leader to it: text box "R1 must stay an anti-sur..." (R1, 35.56 mm away)
                            sheet /, item text box "R1 must stay an anti-sur..."
                            related: part R1
                            fix: draw a dotted leader from the note to the part, or move the note beside it
```

DRAW-37 also fires on the test schematics of other checks: `draw-48_block_notes`.

<!-- berc:generated-end -->

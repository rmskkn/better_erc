# `DRAW-20` Sheets of one project with different revisions in their title blocks

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The title blocks of all sheets, and the text variables of the KiCad project file.

One of them is wrong, and a reader with only that page takes it for another revision.

The check compares the revision of each sheet file with the most common one. Between equally common revisions, the one that comes first in the project is the reference, usually the root sheet's. Text variables are replaced first, and spelling does not count: `Rev B`, `rev. b` and `B` are one revision.

A sheet without a revision belongs to [`DRAW-19`](draw-19.md). A revision with a variable that has no known value, such as `${VCSHASH}`, is left out. One text variable of the project, used as the revision of every sheet, keeps them all the same.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-20` reports on it.

### `draw-20_mixed_revisions`

<div class="berc-sheet" markdown>
![The test schematic draw-20_mixed_revisions](../../assets/schematics/draw-20_mixed_revisions.svg#only-light){ width="1545" }
![The test schematic draw-20_mixed_revisions](../../assets/schematics/draw-20_mixed_revisions-dark.svg#only-dark){ width="1545" }
</div>

```text
  warning    DRAW-20 #e3t   the title block says revision A, but revision B on / and 2 more sheets
                            sheet /Power/
                            related: sheet /, sheet /MCU/, sheet /Mechanical/
                            revision = A (sch draw-20_mixed_revisions_power.kicad_sch)
                            fix: give every sheet the same revision; a text variable of the project keeps them together
```

<!-- berc:generated-end -->

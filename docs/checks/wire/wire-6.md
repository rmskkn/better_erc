# `WIRE-6` Global label used on one sheet only

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3 |

**Data it needs:** graph, schematic drawing.

<!-- berc:facts-end -->

**Looks at.** The schematic (label scopes and sheets), the pins of each net with the sheet they are on.

**What it catches.** A global label whose name appears on a single sheet and nowhere else in the project.

**Why it matters.** Global labels exist to cross sheets. One that does not is either a local label in the wrong scope (harmless but misleading, and a collision waiting to happen when another sheet reuses the name), or the other end is misspelled and the signal is open (`WIRE-1`, `WIRE-2`).

**Example.** `LED_STATUS` as a global label on the MCU sheet, `LED_STAT` on the front-panel sheet: each is alone, the status LED never lights.

**How to check.** In a design of two sheets or more, group the global labels by name and sheet. Report a name that occurs on one sheet only when every pin of its net is on that sheet too. A lone global label on another sheet that is at most `max_edits` letters away (2 by default) and has the same digits is named beside it, as the likely other end. A sheet used twice counts as two sheets.

Cases that other checks report are left out: a net with fewer than two pins (`WIRE-1`), a net whose name differs from another's only in case, separators or markers (`WIRE-2`), and a text that is also a local or hierarchical label or a power symbol (`WIRE-5`, `WIRE-12`).

The default of `max_edits` (2) is a chosen value, not taken from a standard.

**Fix.** Fix the spelling on the other sheet, or make it a local label if it is meant to stay on one sheet.

**References.** KiCad "Global label only appears once in the schematic" (`single_global_label`, off by default: severity Ignore).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."WIRE-6"]`, or for one run with `--set WIRE-6.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `WIRE-6.max_edits` | 2 | the most letters added, dropped or changed between a label and the similar one named beside it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only WIRE-6` reports on it.

### `wire-6_global_on_one_sheet`

<div class="berc-sheet" markdown>
![The test schematic wire-6_global_on_one_sheet](../../assets/schematics/wire-6_global_on_one_sheet.svg#only-light){ width="1050" }
![The test schematic wire-6_global_on_one_sheet](../../assets/schematics/wire-6_global_on_one_sheet-dark.svg#only-dark){ width="1050" }
</div>

```text
  warning    WIRE-6 #mkm    the global label `LED_STATUS` is on sheet /MCU/ only: a local label was meant, or the other end has another name
                            net LED_STATUS, label LED_STATUS
                            related: label LED_STAT
                            similar global label = LED_STAT on sheet /Front/ (derived a global label on one other sheet only, a few letters apart)
                            fix: make it a local label, or give the label on the other sheet the same name
  warning    WIRE-6 #4rq    the global label `LED_STAT` is on sheet /Front/ only: a local label was meant, or the other end has another name
                            net LED_STAT, label LED_STAT
                            related: label LED_STATUS
                            similar global label = LED_STATUS on sheet /MCU/ (derived a global label on one other sheet only, a few letters apart)
                            fix: make it a local label, or give the label on the other sheet the same name
  warning    WIRE-6 #efp    the global label `VDIV_MID` is on sheet /MCU/ only: a local label was meant, or the other end has another name
                            net VDIV_MID, label VDIV_MID
                            fix: make it a local label, or give the label on the other sheet the same name
```

WIRE-6 also fires on the test schematics of other checks: `i2c-11_sensors_on_second_sheet`.

<!-- berc:generated-end -->

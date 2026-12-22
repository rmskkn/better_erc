# `WIRE-4` Hierarchical sheet pin without a matching label

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3 |

**Data it needs:** schematic drawing.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing: sheet pins, the hierarchical labels inside each sheet, and what is attached to each sheet pin on the parent.

**What it catches.** A sheet pin on a hierarchical sheet symbol with no hierarchical label of the same name inside the sheet, a hierarchical label inside with no sheet pin outside, or a sheet pin with nothing attached on the parent.

**Why it matters.** The sheet pin is the only path from the parent into the child sheet. If either side is missing or unwired, the signal stops at the sheet border while both sheets look complete when read alone. It typically happens after renaming a label inside the sheet without updating the sheet symbol.

**Example.** A motor driver sheet used twice (`MOTOR_L`, `MOTOR_R`) whose inner label was renamed from `FAULT` to `nFAULT`: both sheet symbols still show `FAULT`, the MCU never sees either driver's fault output.

**How to check.** Match sheet pins against hierarchical labels per sheet symbol by exact name; check that something touches each sheet pin on the parent: a wire, a bus, a label, another pin. A no-connect flag on the sheet pin says it is left open on purpose. A hierarchical label on a root sheet has no symbol to match and is left out, and the names inside a sheet file that could not be read are not judged. A sheet symbol in a parent that is itself used several times is reported once.

**Fix.** Sync the sheet pins with the child's labels (KiCad: "Sync Sheet Pins") and wire them; delete stale ones.

**References.** KiCad "Mismatch between hierarchical labels and sheet pins" (`hier_label_mismatch`), sections "Hierarchical sheet pins" and "Syncing sheet pins"; Altium ERC "Port not linked to parent sheet symbol", "Sheet Entry not linked to child sheet".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only WIRE-4` reports on it.

### `wire-4_sheet_pins`

<div class="berc-sheet" markdown>
![The test schematic wire-4_sheet_pins](../../assets/schematics/wire-4_sheet_pins.svg#only-light){ width="1446" }
![The test schematic wire-4_sheet_pins](../../assets/schematics/wire-4_sheet_pins-dark.svg#only-dark){ width="1446" }
</div>

```text
  error      WIRE-4 #3ka    pin `EN` of sheet /MOTOR_R/ has nothing attached to it on the parent sheet
                            sheet /MOTOR_R/, label EN
                            fix: wire the sheet pin, or put a no-connect flag on it when the port is left open on purpose
  error      WIRE-4 #c12    pin `FAULT` of sheet /MOTOR_L/ has no hierarchical label of that name inside
                            sheet /MOTOR_L/, label FAULT
                            fix: give the label inside and the sheet pin one name (KiCad: Sync Sheet Pins), or delete the stale pin
  error      WIRE-4 #tsk    hierarchical label `nFAULT` in sheet /MOTOR_L/ has no pin of that name on the sheet symbol
                            sheet /MOTOR_L/, label nFAULT
                            fix: import the sheet pin and wire it (KiCad: Sync Sheet Pins), or delete the label
```

<!-- berc:generated-end -->

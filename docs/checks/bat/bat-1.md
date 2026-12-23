# `BAT-1` Rechargeable lithium cell without protection

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, CFG-2 |

**Data it needs:** graph, part classes, values, rails, pin roles.

<!-- berc:facts-end -->

**Looks at.** Batteries whose value, part number or description names a rechargeable lithium type (`Li-Ion`, `LiPo`, `LiFePO4`, `18650`, `LIR2032`), the packs on the battery net of a charger, the protector ICs wired to them, and the setting `pack`.

**What it catches.** A rechargeable lithium cell (Li-ion, LiPo, LiFePO4) on the board or on a battery connector with no protection against overcharge, over-discharge and overcurrent: no protector IC with its FETs on the board, and no statement that the pack carries one.

**What it leaves out.** A battery that names no type, or a primary type (`BAT-4`). A cell whose text says that it is protected (`Protected 18650`, `with PCM`; not `non-protected` or `without PCM`). A pack that plugs into a connector, unless the project says `pack = "bare"`: nothing on the board shows whether the pack protects itself, so the report has a note instead of a finding. The thresholds of the protector and the wiring of its FETs are not checked.

**Why it matters.** A charger limits the charge voltage only while it works and only while it is the source. A shorted load, a charger fault or a load that drains the cell to zero is not stopped by anything: a shorted lithium cell delivers tens of amperes and can go into thermal runaway, and a cell discharged far below its cut-off is damaged and unsafe to charge again.

**Example.** A raw 18650 cell (bare, no protection board) on a board with an MCP73831 charger: the charger stops at 4.2 V, but nothing opens the circuit when a downstream regulator fails short, and nothing stops the system from draining the cell to 0 V in storage. A BQ2970 with a dual NMOS in the cell's negative lead covers all three.

**How to check.** Find the lithium cells and join those that share a terminal into one pack. Follow each terminal through resistors up to `protector_feed`, fuses, switches and transistors, and look for a protector: an IC whose description names the protection of a battery or lithium cell, or one with the two gate outputs of a protector (`OD` and `OC`, `DOUT` and `COUT`, `DSG` and `CHG`). A regulator or charger is not a protector, whatever its text says of its own protection. A pack with a protection circuit of its own is stated with `pack = "protected"`.

The default of `protector_feed` is a chosen value, not a datasheet figure.

**Fix.** Use protected packs and state it with `pack = "protected"` under `[checks."BAT-1"]` in the project file, or put a protector (BQ297xx class: overcharge, over-discharge, charge and discharge overcurrent, short circuit) with its two FETs on the board.

**References.** BQ297xx §8.4 (normal, overcharge, over-discharge and overcurrent states), §9.2 (typical application); Adafruit, "Protection Circuitry" (raw cells are not protected); Wikipedia, Battery management system.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BAT-1"]`, or for one run with `--set BAT-1.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BAT-1.pack` | `unstated` | protected: the cells or packs have a protection circuit of their own; bare: they have none; unstated: a cell on the board counts as bare, a pack on a connector is only noted |
| `BAT-1.protector_feed` | 10000 ohm | the largest resistor between a cell and the supply or sense pin of its protector |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BAT-1` reports on it.

### `bat-1_bare_cells`

<div class="berc-sheet" markdown>
![The test schematic bat-1_bare_cells](../../assets/schematics/bat-1_bare_cells.svg#only-light){ width="2757" }
![The test schematic bat-1_bare_cells](../../assets/schematics/bat-1_bare_cells-dark.svg#only-dark){ width="2757" }
</div>

```text
  error      BAT-1 #k5f     BT1 (Li-Ion 18650) is a rechargeable lithium cell with no protection circuit: nothing stops an overcharge, a deep discharge or a short circuit
                            part BT1
                            BT1 type = Li-Ion 18650 (sch bat-1_bare_cells.kicad_sch)
                            pack = unstated (derived BAT-1 default)
                            fix: a protector IC with its two FETs at the cell, or a protected pack, stated with `pack = "protected"` under `[checks."BAT-1"]` in the project file
                            input in1:6d828248d531526f
  error      BAT-1 #s3m     BT10 (Li-Ion 18650) is a rechargeable lithium cell with no protection circuit: nothing stops an overcharge, a deep discharge or a short circuit
                            part BT10
                            BT10 type = Li-Ion 18650 (sch bat-1_bare_cells.kicad_sch)
                            pack = unstated (derived BAT-1 default)
                            fix: a protector IC with its two FETs at the cell, or a protected pack, stated with `pack = "protected"` under `[checks."BAT-1"]` in the project file
                            input in1:d945e93e0b7c626a
  error      BAT-1 #wyr     BT11 (Li-Ion 18650 without PCM) is a rechargeable lithium cell with no protection circuit: nothing stops an overcharge, a deep discharge or a short circuit
                            part BT11
                            BT11 type = Li-Ion 18650 without PCM (sch bat-1_bare_cells.kicad_sch)
                            pack = unstated (derived BAT-1 default)
                            fix: a protector IC with its two FETs at the cell, or a protected pack, stated with `pack = "protected"` under `[checks."BAT-1"]` in the project file
                            input in1:89b797a58ea19ba6
  error      BAT-1 #qt2     BT2 and BT3 are rechargeable lithium cells with no protection circuit: nothing stops an overcharge, a deep discharge or a short circuit
                            part BT2, part BT3
                            BT2 type = LiPo 500mAh (sch bat-1_bare_cells.kicad_sch)
                            BT3 type = LiPo 500mAh (sch bat-1_bare_cells.kicad_sch)
                            pack = unstated (derived BAT-1 default)
                            fix: a protector IC with its two FETs at the cell, or a protected pack, stated with `pack = "protected"` under `[checks."BAT-1"]` in the project file
                            input in1:a84b2e52dccd1283
  error      BAT-1 #8pb     BT8 (Non-protected 18650) is a rechargeable lithium cell with no protection circuit: nothing stops an overcharge, a deep discharge or a short circuit
                            part BT8
                            BT8 type = Non-protected 18650 (sch bat-1_bare_cells.kicad_sch)
                            pack = unstated (derived BAT-1 default)
                            fix: a protector IC with its two FETs at the cell, or a protected pack, stated with `pack = "protected"` under `[checks."BAT-1"]` in the project file
                            input in1:3d5b5b4ad44b9690
```

BAT-1 also fires on the test schematics of other checks: `bat-4_primary_cells`, `bat-6_low_lockout`, `leak-5_battery_leds`, `leak-7_battery_dividers`, `pas-17_stiff_capacitors`, `pin-12_joined_sources`, `pin-1_reversed_inputs`, `pin-4_unfused_inputs`, `pin-5_unclamped_inputs`, `short-8_ahead_of_the_fuse`.

<!-- berc:generated-end -->

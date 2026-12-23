# `LAY-24` Fab notes without stackup, impedance targets or IPC-356 netlist

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | judgement, depends on CFG-2 |

**Missing:** the cells of KiCad tables, IPC-D-356 netlists.

**Data it needs:** graph, layout, project file: nets.impedance.

<!-- berc:facts-end -->

**Looks at.** The nets whose impedance the project file states, and the stackup and the texts in the KiCad board file.

**What it catches.** A fabrication package without the stackup (layer order, thicknesses, materials), without the controlled-impedance nets and their targets, or without an IPC-D-356 netlist for electrical test.

**Why it matters.** Without a stackup the fab picks its default, which may not give the impedances the design assumed. Without impedance targets per net class the fab does not tune the line widths. Without an IPC-356 netlist the fab's electrical test compares the board against its own Gerbers only, so an inverted inner layer (the files say one thing, the stack was built in another order) or a missing connection that the Gerbers also miss passes test.

**Example.** A 4-layer board with USB (90 Ω differential) and Ethernet (100 Ω differential) ordered with Gerbers only: the fab builds its standard stack, the actual impedance is 110 Ω, and an inner layer swap would go unnoticed at test because there is no netlist to compare against.

**How to check.** State the target of a controlled trace as `impedance` of the net under `[nets]` in the project file. For a line of a differential pair, state the impedance of the pair:

```toml
[nets."/USB_DP"]
impedance = "90 Ω"
```

For a board with such nets, the check asks for two things in the board file. The first is a stackup with the thickness of each dielectric, which you enter in the board setup. The second is a text on any layer that states each target, such as "90 Ω differential, 0.2 mm on F.Cu".

A finding is a reminder, because the notes may be in a document that better_erc does not see. The check does not read the cells of a KiCad table, so a target that is written only there is reported as missing. It does not look for the IPC-D-356 netlist: confirm by hand that the package contains one.

**Fix.** Add the stackup and impedance tables to the fab drawing (KiCad can place both as board items), export an IPC-D-356 netlist, and ask the fab to confirm the stack before production.

**References.** IPC-D-356A (bare substrate electrical test data format), by title; KiCad PCB "Fabrication outputs and plotting" and "Configuring board stackup and physical parameters".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-24` reports on it.

### `lay-24_no_stackup`

```text
  suggestion LAY-24 #t2z    the board has lines of a stated impedance, and its board file lacks a stackup with the thickness of each dielectric and a text with the 50 Ω of /RF: the manufacturer builds its own stack and does not tune the widths
                            board lay-24_no_stackup
                            related: net /RF
                            board file = stackup and texts (pcb lay-24_no_stackup.kicad_pcb)
                            impedance of /RF = 50 Ω (project lay-24_no_stackup.berc.toml nets."/RF".impedance)
                            fix: fill in the stackup under Board Setup, place it and an impedance table on the board, and send an IPC-D-356 netlist with the Gerbers
```

<!-- berc:generated-end -->

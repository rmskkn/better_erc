# `WIRE-12` Same label text in different scopes

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3 |

**Data it needs:** graph, schematic drawing, drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (label scopes, power symbols, sheet pins and the wires they are on), the net of each label.

**What it catches.** One label text used in two scopes: a local label and a global label or power symbol, or a hierarchical sheet pin and a global label, of the same name.

**Why it matters.** Whether such labels join is a tool rule, and the rules differ between tools and versions: a designer from one tool assumes they are one net, the tool keeps them apart (or the other way round). Either the signal is open, or two signals that were meant to be separate are shorted. Moving the design between tools changes the netlist with no visible edit.

**Example.** A local `SDA` on a sensor sheet and a global `SDA` from the MCU sheet: in KiCad they are separate nets and the sensor has no bus; renamed to a global label it joins, but so does the unrelated local `SDA` of a second, isolated bus.

**How to check.** For each text of a global label or power symbol, look at the narrower labels of the same text. There is one finding per text:

- Separate nets, an error: a local label or local power symbol on another net than the global name, or a sheet pin on another net on a sheet where the global name is drawn too.
- Joined by the text alone, a warning: a local or hierarchical label on the same sheet as the global label, with no wire between them. KiCad makes them one net, other tools do not.

Two labels of one text on the same wire are fine. A hierarchical label or sheet pin on a sheet without the global name is fine too: it names that sheet's port. A label joined to a power symbol by its text is `WIRE-5`; labels attached to nothing are `WIRE-3`.

**Fix.** One scope per name: global for cross-sheet signals, local with a sheet-specific name for the rest.

**References.** KiCad "Local and global labels have the same name" (`same_local_global_label`), section "Net name assignment rules"; Altium ERC "Nets with multiple names"; catalogue `WIRE-5`, `WIRE-6`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only WIRE-12` reports on it.

### `wire-12_two_scopes`

<div class="berc-sheet" markdown>
![The test schematic wire-12_two_scopes](../../assets/schematics/wire-12_two_scopes.svg#only-light){ width="1328" }
![The test schematic wire-12_two_scopes](../../assets/schematics/wire-12_two_scopes-dark.svg#only-dark){ width="1328" }
</div>

```text
  error      WIRE-12 #f5s   `+3V3` is a power symbol on / and a local label on /Sensor/: separate nets of one name (+3V3 and /Sensor/+3V3)
                            net +3V3, net /Sensor/+3V3, label +3V3
                            fix: one scope per name: a global label or power symbol on every sheet where one net is meant, another name where two are
  error      WIRE-12 #kwr   `ALERT` is a global label on / and a sheet pin on /: separate nets of one name (ALERT and /Sensor/ALERT)
                            net /Sensor/ALERT, net ALERT, label ALERT
                            fix: one scope per name: a global label or power symbol on every sheet where one net is meant, another name where two are
  error      WIRE-12 #khg   `SDA` is a global label on / and a local label on /Sensor/: separate nets of one name (SDA and /Sensor/SDA)
                            net /Sensor/SDA, net SDA, label SDA
                            fix: one scope per name: a global label or power symbol on every sheet where one net is meant, another name where two are
  warning    WIRE-12 #ta5   `RESET` is a global label on /Sensor/ and a local label on /Sensor/, not wired together: KiCad joins them by name, other tools keep them apart
                            net RESET, label RESET
                            fix: use the global label at both places, or give the local signal a name of its own
```

<!-- berc:generated-end -->

# `LAY-16` Trace width below the current it carries

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3, CFG-2 |

**Missing:** vias, narrow places in pours, nets with several supplies, IPC-2152.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, layout, project file: nets.current.

<!-- berc:facts-end -->

**Looks at.** The nets with a `current` in the project file, the tracks, vias and zone fills that join their pads, and the copper thickness in the board's stackup.

**What it catches.** A track on a power or high-current net whose width (for its copper weight and layer) is below what the net's current needs for the allowed temperature rise.

**Why it matters.** Narrow tracks heat up, drop voltage and, at the extreme, fuse. The neck-down where a wide trace meets a small pad or a via is the usual weak spot. The netlist knows nothing about current; the project data has to say how much flows in each net.

**Example.** A 0.25 mm track on an outer layer of 35 µm (1 oz) copper carrying 2 A to a motor driver: the IPC-2221 formula for external conductors (I = 0.048 · ΔT^0.44 · A^0.725, A in mil²) gives a rise of about 65 °C; a 10 °C rise needs about 0.8 mm. IPC-2152 refines these charts with the board's own heat spreading.

**How to check.** Give the net its current under `[nets]` in the project file. The copper of the net is then followed from the pads of its one supply (a regulator, an inductor, a series part, else a connector) to the pads of everything that may take the current. Each piece of a track carries I = k · ΔT^0.44 · A^0.725, with A in mil², k = 0.048 on the outer layers and 0.024 inside, and ΔT from `rise`; the copper thickness comes from the stackup, else from `copper`. Tracks side by side add up. The net is reported when all ways together carry less than its current. Zone fills, vias and pads limit nothing, a branch without a load does not count, and a narrow stretch shorter than `neck` is left to the copper at its ends. A net with several supplies, or with a load that no copper reaches yet, is not judged. The formula is the conservative one: IPC-2152 allows more on a board with planes. Vias and narrow places in a pour need a look by eye. The 20 °C of `rise` and the 2 mm of `neck` are chosen values.

**Fix.** Wider tracks or pours, more vias in parallel where the current changes layers, thicker copper.

**References.** IPC-2221B (conductor sizing) and IPC-2152 (current carrying capacity), by title; the formula and its constants as printed by Newark, *PCB Trace Width Calculator* ([newark.com/pcb-trace-width](https://www.newark.com/pcb-trace-width)); Altium, *IPC-2221 Calculator for PCB Trace Current and Heating* ([resources.altium.com](https://resources.altium.com/p/ipc-2221-calculator-pcb-trace-current-and-heating)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-16"]`, or for one run with `--set LAY-16.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-16.rise` | 20 °C | how much warmer than the board a track may get |
| `LAY-16.copper` | 35 µm | the thickness of the copper on layers whose thickness the board file does not state |
| `LAY-16.neck` | 2 mm | a narrow stretch shorter than this is not judged: the wider copper at its ends cools it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-16` reports on it.

### `lay-16_narrow_supply_tracks`

<div class="berc-sheet" markdown>
![The test schematic lay-16_narrow_supply_tracks](../../assets/schematics/lay-16_narrow_supply_tracks.svg#only-light){ width="2560" }
![The test schematic lay-16_narrow_supply_tracks](../../assets/schematics/lay-16_narrow_supply_tracks-dark.svg#only-dark){ width="2560" }
</div>

```text
  warning    LAY-16 #vjf    /+5V_A carries up to 2 A, but between J1 and U1 it runs through a track 0.25 mm wide on F.Cu at x 110 y 100, which carries only 1.19 A when 20 °C warmer than the board (estimate)
                            net /+5V_A
                            related: part J1, part U1
                            track widths = 0.25 mm wide on F.Cu at x 110 y 100 (pcb lay-16_narrow_supply_tracks.kicad_pcb)
                            F.Cu copper thickness = 35 µm (assumed LAY-16.copper)
                            temperature rise = 20 °C (derived LAY-16 default)
                            current of a track = I = k · ΔT^0.44 · A^0.725 (derived the formula of the IPC-2221 charts)
                            /+5V_A current = 2 A (project lay-16_narrow_supply_tracks.berc.toml nets."/+5V_A".current)
                            fix: a pour, or a track 0.51 mm wide on F.Cu, along the whole way
                            input in1:a43f6eaf27075bed
  warning    LAY-16 #qxj    /+5V_F carries up to 2 A, but between J6 and U6 it runs through tracks 0.15 mm wide on F.Cu at x 110 y 149.6 and 0.15 mm wide on F.Cu at x 110 y 150.4, which together carry only 1.64 A when 20 °C warmer than the board (estimate)
                            net /+5V_F
                            related: part J6, part U6
                            track widths = 0.15 mm wide on F.Cu at x 110 y 149.6 and 0.15 mm wide on F.Cu at x 110 y 150.4 (pcb lay-16_narrow_supply_tracks.kicad_pcb)
                            F.Cu copper thickness = 35 µm (assumed LAY-16.copper)
                            temperature rise = 20 °C (derived LAY-16 default)
                            current of a track = I = k · ΔT^0.44 · A^0.725 (derived the formula of the IPC-2221 charts)
                            /+5V_F current = 2 A (project lay-16_narrow_supply_tracks.berc.toml nets."/+5V_F".current)
                            fix: a pour, or a track 0.51 mm wide on F.Cu, along the whole way
                            input in1:c7328de7eafd4f81
```

<!-- berc:generated-end -->

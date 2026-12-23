# `LAY-10` Large pads with a full paste aperture

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3 |

**Data it needs:** graph, part classes, layout.

<!-- berc:facts-end -->

**Looks at.** Pad sizes, paste layer apertures and margins per pad.

**What it catches.** Large pads (exposed pads, screw pads, big SMD tabs) whose solder paste aperture covers nearly the whole pad instead of being split into a window-pane pattern.

**Why it matters.** A full aperture on a large pad prints far more solder than the joint needs. In reflow the excess floats the part (opens on the small pins around an exposed pad), voids, and squeezes out to bridge neighbours. TI's guidance for QFN exposed pads is 50 to 70 % paste coverage; a 1:1 aperture "results in excessive metal volume that can float the part".

**Example.** Screw pads printed with full paste wet up and almost short to their neighbours; less paste fixes it. The exposed pad of another part can need a little more paste instead: the paste on large pads is a choice to make per part, not a default.

**How to check.** For copper pads of `area` or more, read the paste layer: the pad's own opening, sized by the paste margin and ratio of the pad, its footprint or the board, or a paste-only pad inside it. One opening over more than `coverage` of the pad (80 %, a chosen value above the 50 to 70 % of SLUA271, as is the 4 mm² of `area`) is a finding, one per library footprint over all its placements; two or more openings are a window pane. Left out: parts with two equal pads (chip parts, diodes, power inductors), where the solder pulls both ends alike, the equal contacts of a connector, button or switch, whose leads press into the solder, their mounting and shield tabs (`MP`, `MP1`, `SH1`), and parts that are not fitted.

**Fix.** Window-pane apertures for 50 to 70 % coverage on exposed pads (per the part's datasheet when it gives one), reduced and split apertures on screw and shield pads; no paste over thermal vias of 0.3 mm or larger unless the datasheet says so.

**References.** SLUA271 §4.4 (exposed-pad stencil design); KLC F4.4 (no paste over thermal vias of 0.3 mm or larger).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-10"]`, or for one run with `--set LAY-10.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-10.area` | 4 mm² | pad area from which a pad counts as large |
| `LAY-10.coverage` | 0.8 | share of the pad one paste opening may cover |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-10` reports on it.

### `lay-10_large_pad_paste`

<div class="berc-sheet" markdown>
![The test schematic lay-10_large_pad_paste](../../assets/schematics/lay-10_large_pad_paste.svg#only-light){ width="1781" }
![The test schematic lay-10_large_pad_paste](../../assets/schematics/lay-10_large_pad_paste-dark.svg#only-dark){ width="1781" }
</div>

```text
  suggestion LAY-10 #me3    Fixture:ScrewPad_BoardOnly: one paste opening covers 100 % of pad 1 (28.3 mm²)
                            pad H9.1
                            paste = 100 % of pad 1 (28.3 mm²) (pcb lay-10_large_pad_paste.kicad_pcb)
                            coverage = at most 80 % (derived LAY-10 default)
                            fix: split the opening into window panes over 50 to 70 % of the pad, or as the part's datasheet says
  suggestion LAY-10 #hxr    Fixture:ScrewPad_M3 (H1): one paste opening covers 100 % of pad 1 (28.3 mm²)
                            part H1
                            paste = 100 % of pad 1 (28.3 mm²) (pcb lay-10_large_pad_paste.kicad_pcb)
                            coverage = at most 80 % (derived LAY-10 default)
                            fix: split the opening into window panes over 50 to 70 % of the pad, or as the part's datasheet says
  suggestion LAY-10 #npr    Fixture:Conn_1x02_OnePlate (J4): one paste opening covers 100 % of pad 1 (9.0 mm²)
                            part J4
                            paste = 100 % of pad 1 (9.0 mm²) (pcb lay-10_large_pad_paste.kicad_pcb)
                            coverage = at most 80 % (derived LAY-10 default)
                            fix: split the opening into window panes over 50 to 70 % of the pad, or as the part's datasheet says
  suggestion LAY-10 #a34    Fixture:QFN-2-1EP_Full (U1 and U5): one paste opening covers 100 % of pad 3 (7.3 mm²)
                            part U1, part U5
                            paste = 100 % of pad 3 (7.3 mm²) (pcb lay-10_large_pad_paste.kicad_pcb)
                            coverage = at most 80 % (derived LAY-10 default)
                            fix: split the opening into window panes over 50 to 70 % of the pad, or as the part's datasheet says
  suggestion LAY-10 #ftq    Fixture:QFN-2-1EP_OneOpening (U4): one paste opening covers 93 % of pad 3 (7.3 mm²)
                            part U4
                            paste = 93 % of pad 3 (7.3 mm²) (pcb lay-10_large_pad_paste.kicad_pcb)
                            coverage = at most 80 % (derived LAY-10 default)
                            fix: split the opening into window panes over 50 to 70 % of the pad, or as the part's datasheet says
```

LAY-10 also fires on the test schematics of other checks: `lib-11_diode_polarity`, `lib-28_no_model_shown`, `lib-8_chip_pads`.

<!-- berc:generated-end -->

# `TEST-7` Test points too small or too close for the probe or fixture they are meant for (layout)

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on a layout import (none yet), `CFG-2` |

**Missing:** distance to tall parts.

**Data it needs:** graph, part classes, layout.

<!-- berc:facts-end -->

**Looks at.** The pads of the test points on the board (width, spacing, mask layers), and what probes them, from the project file.

**What it catches.** Test pads narrower than the probe needs, test points of different nets closer to each other than the probe allows, and test pads under solder mask.

**Why it matters.** A test point the fixture cannot hit reliably is worse than none: it gives intermittent failures on good boards. Spring probes on a bed of nails need pad size and pitch matched to the probe type; flying probes allow less but still have limits. Hand probing at the bench needs a pad large enough not to slip onto the neighbour.

**Example.** 0.6 mm test pads at 1.27 mm pitch next to a 6 mm tall electrolytic on a board meant for a bed-of-nails fixture with standard 2.54 mm probes: half the pads need the expensive fine-pitch probes and two cannot be reached.

**How to check.** `probe` says what the test points are for. For a probe held by `hand`, the default, a pad narrower than `hand_pad` (0.5 mm) and a gap between two pads smaller than `hand_gap` (0.3 mm) are findings; both are chosen values. For a `fixture`, the limits are `fixture_pad` for the width and `fixture_spacing` between centres; the defaults are PCBCart's guideline (1.0 mm pads preferred, 0.9 mm acceptable, 2.54 mm spacing). Test points on one net, or on opposite sides, may be close. Test points too close to each other are one finding for each group. A test point with no mask opening is a finding with any probe. Distances to tall parts need a look by eye.

**Fix.** Bigger pads, more spacing, test points away from tall parts, mask open; agree the fixture type with the assembler before layout.

**References.** PCBCart TP (pad diameter, spacing, tall-part clearance); Altium testpoint rules; Wikipedia, In-circuit testing (bed of nails and flying probe).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."TEST-7"]`, or for one run with `--set TEST-7.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `TEST-7.probe` | `hand` | what the test points are for: a probe held by hand, or the spring needles of a fixture |
| `TEST-7.hand_pad` | 0.5 mm | the narrowest pad a hand probe stays on |
| `TEST-7.hand_gap` | 0.3 mm | the smallest gap between the pads of two test points that the tip of a hand probe does not bridge |
| `TEST-7.fixture_pad` | 0.9 mm | the narrowest pad a fixture needle hits |
| `TEST-7.fixture_spacing` | 2.54 mm | the smallest distance between the centres of two test points with a needle each |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only TEST-7` reports on it.

### `test-7_small_and_close_points`

<div class="berc-sheet" markdown>
![The test schematic test-7_small_and_close_points](../../assets/schematics/test-7_small_and_close_points.svg#only-light){ width="946" }
![The test schematic test-7_small_and_close_points](../../assets/schematics/test-7_small_and_close_points-dark.svg#only-dark){ width="946" }
</div>

```text
  suggestion TEST-7 #tpk    TP1 and TP2 are too close together: as little as 0.2 mm between their pads, less than 0.3
                            part TP1, part TP2
                            nearest = 0.2 mm (pcb test-7_small_and_close_points.kicad_pcb)
                            probe = hand (derived TEST-7 default)
                            hand_gap = 0.3 mm (derived TEST-7 default)
                            fix: move the test points apart, so that the tip of a probe does not short them
  suggestion TEST-7 #1ga    the pad of TP3 is 0.4 mm wide, less than the 0.5 a hand probe needs
                            part TP3
                            width = 0.4 mm (pcb test-7_small_and_close_points.kicad_pcb)
                            probe = hand (derived TEST-7 default)
                            hand_pad = 0.5 mm (derived TEST-7 default)
                            fix: a wider test pad: 1 mm suits hand probes and most fixtures
  suggestion TEST-7 #rgy    no opening in the solder mask over the pad of TP4
                            part TP4
                            mask layers = none on the pads (pcb test-7_small_and_close_points.kicad_pcb)
                            probe = hand (derived TEST-7 default)
                            fix: add the mask layer of its side to the pad
```

TEST-7 also fires on the test schematics of other checks: `test-8_pogo_needles`.

<!-- berc:generated-end -->

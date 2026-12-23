# `GND-2` Suggest a Y cap between isolated grounds

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, NET-7 |

**Missing:** transceivers with a built-in converter, converters across three grounds, stitching capacitance in the layout.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** Converters and transformers that are switched by a converter, with nets on two grounds that an isolation barrier keeps apart, and the capacitors that lead from one ground to the other.

**What it catches.** Two isolated grounds with a converter across the barrier and no capacitor between them.

**Why it matters.** Isolated DC/DC converters push common-mode current across the barrier through their transformer's interwinding capacitance at the switching frequency. Without a low-impedance return next to the converter, that current returns through the cables and the environment: a large antenna, and the usual reason an isolated board fails radiated emissions. A small safety-rated capacitor across the barrier, or stitching capacitance between planes, closes the loop locally.

**Example.** An isolated USB to CAN adapter with a Y capacitor across its barrier, between the USB ground and the isolated CAN ground, gives the common-mode current a short way back. A board with only the isolators and no capacitor across is the finding.

**How to check.** For each pair of isolated grounds (`GND-1`) with an isolated converter, or a transformer on a transistor or on the switching pin of an IC, between them, look for a way from one ground to the other through capacitors. Two capacitors over the chassis count, and so does one with up to 100 Ω in series; a bleed resistor alone does not. A barrier with signal isolators only is not reported, nor is the magnetics of a data line. `GND-6` judges the rating of the capacitor.

**Fix.** A Y-rated capacitor (typically hundreds of pF to a few nF), sized for the leakage current the application allows, or interlayer stitching capacitance in the PCB.

**References.** SLLA368 §4 (side 1-to-side 2 capacitor, stitching capacitance); SLLA353 (CIO); IEC 60384-14 (Y class).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only GND-2` reports on it.

### `gnd-2_isolated_converters`

<div class="berc-sheet" markdown>
![The test schematic gnd-2_isolated_converters](../../assets/schematics/gnd-2_isolated_converters.svg#only-light){ width="2731" }
![The test schematic gnd-2_isolated_converters](../../assets/schematics/gnd-2_isolated_converters-dark.svg#only-dark){ width="2731" }
</div>

```text
  suggestion GND-2 #pmy     U1 carries power across the barrier between /GND_A and GND, and no capacitor joins the two grounds: the switching noise returns through the cables
                            net /GND_A, net GND
                            related: part U1
                            fix: a Y capacitor between the two grounds beside the converter, rated for the voltage the barrier must hold and small enough for the leakage current the application allows, or overlapping planes as the capacitor
                            input in1:f4c0720c80e2bd46
  suggestion GND-2 #3yf     U4 carries power across the barrier between /GND_D and GND, and no capacitor joins the two grounds: the switching noise returns through the cables
                            net /GND_D, net GND
                            related: part U4
                            fix: a Y capacitor between the two grounds beside the converter, rated for the voltage the barrier must hold and small enough for the leakage current the application allows, or overlapping planes as the capacitor
                            input in1:575f5e92dc169f95
  suggestion GND-2 #yka     T1 carries power across the barrier between /GND_F and GND, and no capacitor joins the two grounds: the switching noise returns through the cables
                            net /GND_F, net GND
                            related: part T1
                            fix: a Y capacitor between the two grounds beside the converter, rated for the voltage the barrier must hold and small enough for the leakage current the application allows, or overlapping planes as the capacitor
                            input in1:c4106fbdc7d29ba8
```

GND-2 also fires on the test schematics of other checks: `drv-8_minimum_load`.

<!-- berc:generated-end -->

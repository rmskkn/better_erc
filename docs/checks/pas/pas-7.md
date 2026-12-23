# `PAS-7` Class 2 ceramic in an audio or precision analog signal path

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-23, NET-24, CFG-2 |

**Missing:** codec coupling capacitors.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, passive roles, passive technology.

<!-- berc:facts-end -->

**Looks at.** The net's class and what the project file says of it, the capacitor's role, the dielectric of each of its order codes, and for a coupling capacitor the resistors on both of its sides.

**What it catches.** X5R, X7R or higher-K capacitors where a signal voltage swings across them: audio coupling capacitors, gain-setting and feedback capacitors, active filter capacitors in audio or precision measurement paths.

**Why it matters.** The capacitance of a class 2 dielectric depends on the voltage across it, so a signal modulates its own filter or coupling: harmonic distortion that C0G and film capacitors do not add. In a coupling capacitor with a large DC bias and a small signal the effect is smaller; in a feedback or filter capacitor carrying the signal it can dominate the distortion budget.

**Example.** A Sallen-Key filter in an audio ADC front end with X7R capacitors: THD rises by an order of magnitude against the same filter with C0G.

**How to check.** A signal path is one that the design marks: a net whose class contains `Audio` or `Precision`, or that has `kind = "analog"` under `[nets]` in the project file. With `audio = true` under `[intent]`, the nets at op-amp pins count too. There the check reports class 2 and 3 dielectrics in the roles `FeedbackCap`, `FilterCorner` and `Coupling`, one finding for each network. A coupling capacitor is reported only if its corner with the resistors around it is known and less than `coupling_margin` times below `lowest_signal`, because otherwise almost no signal is across it. A capacitor that steadies a bias voltage is left out, and so are the active filters that `PAS-6` judges.

The coupling capacitors of an audio codec are not judged, because the input resistance inside the chip is not known.

The defaults of `lowest_signal` and `coupling_margin` are chosen values: no source states them.

**Fix.** C0G/NP0 for small values, PPS, PP or PET film for larger ones; for coupling capacitors, enough capacitance that the signal across it is small.

**References.** ADI-BLD (high-K ceramics as distortion producers, "unsuitable for signal path filtering"); ADI-CER; MUR-VOLT.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-7"]`, or for one run with `--set PAS-7.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-7.lowest_signal` | 20 Hz | the lowest frequency of the signals |
| `PAS-7.coupling_margin` | 10 | a coupling capacitor whose corner lies this many times below the lowest frequency has almost no signal across it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-7` reports on it.

### `pas-7_signal_capacitors`

<div class="berc-sheet" markdown>
![The test schematic pas-7_signal_capacitors](../../assets/schematics/pas-7_signal_capacitors.svg#only-light){ width="2133" }
![The test schematic pas-7_signal_capacitors](../../assets/schematics/pas-7_signal_capacitors-dark.svg#only-dark){ width="2133" }
</div>

```text
  warning    PAS-7 #sbc     C1 and C2 (X7R ceramic) are in the signal path of /AUD_IN1: such a capacitance follows the signal's own voltage, which adds distortion
                            part C1, part C2
                            related: net /AUD_IN1
                            C1 = X7R ceramic (sch pas-7_signal_capacitors.kicad_sch)
                            C2 = X7R ceramic (sch pas-7_signal_capacitors.kicad_sch)
                            fix: C0G (NP0) for small values, PPS, polypropylene or polyester film for large ones; for a coupling capacitor a value with a corner far below the signal
                            input in1:d483e9a0f6922cdc
```

<!-- berc:generated-end -->

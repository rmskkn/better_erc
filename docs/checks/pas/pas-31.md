# `PAS-31` Inductor core loss at the converter's switching frequency and ripple

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-6, NET-24, CFG-5, RPT-3 |

**Missing:** AC winding loss; only one inductor series has core loss figures.

**Data it needs:** graph, part classes, values, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The inductor at the switching node of a step-down or step-up converter, the switching frequency, both voltages, and the core loss figures of the inductor in the part data.

**What it catches.** A power inductor chosen by inductance, Isat and DCR whose core and AC losses at the actual switching frequency and ripple are large: powder-iron and some composite cores at MHz switching, any core with a large ripple ratio.

**Why it matters.** Datasheet DCR gives the DC loss only; ESR curves are measured at low current and miss core loss. Core loss grows with frequency and with the flux swing (ripple) to a power of 2 or more. Coilcraft's 4 MHz example: an inductor with lower DCR loses over 1400 mW against under 400 mW for a part made for the frequency. Vishay's IHLP guideline keeps core loss under a third of the loss budget for 40 K rise.

**Example.** A 500 kHz converter makes 3.3 V from 12 V with a 1 µH iron powder inductor. The ripple is 4.8 A, and the core alone loses 0.6 W. The data sheet gives 0.87 W of total loss for a rise of 40 K. With 4.7 µH of the same series the core loses 0.15 W.

**How to check.** The check computes the ripple of the inductor at the highest input voltage and the flux swing that it makes in the core. The core loss follows from the Steinmetz equation with the figures of the part's data sheet: `core_loss × (f / 1 MHz)^a × (B / 0.1 T)^b`. It is reported when it exceeds `share` of the loss that heats the inductor by 40 K, a third by default as Vishay's guideline advises.

The figures `core_flux_per_amp`, `core_loss`, `core_loss_f_exp`, `core_loss_b_exp` and `loss_rise_40k` come from the [part files](../../part-database.md). An inductor without them is not judged, nor is a converter whose frequency is not known, or one whose inductor current stops within each period at full load. The AC loss of the winding is not counted.

**Fix.** An inductor rated for the frequency (low-loss composite or ferrite), more inductance for less ripple, or a lower switching frequency.

**References.** CCeBook; VI34252; CC469; MMcat.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-31"]`, or for one run with `--set PAS-31.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-31.share` | 33.3 % | the largest core loss, as a part of the total loss that heats the inductor by 40 K (a third by Vishay's guideline 34252) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-31` reports on it.

### `pas-31_core_loss`

<div class="berc-sheet" markdown>
![The test schematic pas-31_core_loss](../../assets/schematics/pas-31_core_loss.svg#only-light){ width="2873" }
![The test schematic pas-31_core_loss](../../assets/schematics/pas-31_core_loss-dark.svg#only-dark){ width="2873" }
</div>

```text
  warning    PAS-31 #2j2    the core of L1 loses about 620 mW at the 4.83 A of ripple that U1 makes from the 12 V of +12V, 71 % of the 870 mW that heat it by 40 K: the DC resistance does not show this loss
                            part L1
                            related: net +3V3_A, net +12V, part R13, part U1
                            L1 inductance = 1 µH (sch pas-31_core_loss.kicad_sch)
                            L1 flux swing = 181 mT (datasheet HCM0703 product specifications p. 2, K-factor 374 times 1 µH)
                            L1 core loss at 1 MHz and 100 mT = 311 mW (datasheet HCM0703 core loss graph p. 4, fitted)
                            L1 total loss for 40 K = 870 mW (datasheet HCM0703 temperature rise graph p. 3)
                            +12V voltage = 12 V (derived voltage from the net name)
                            +3V3_A voltage = 3.32 V (derived the reference of U1 (partdb builtin:ti/lm61460-q1.toml LM61460-Q1) through its divider R11, R12)
                            U1 switching frequency = 497.378 kHz (derived R13 of 26.7 kΩ, SNVSB70F table 8.5 p. 7, RT of 5.76 kΩ, 33.2 kΩ and 66.5 kΩ)
                            fix: more inductance for less ripple, an inductor whose core is made for the frequency, or a larger one
                            input in1:57df7cd67e347908
```

<!-- berc:generated-end -->

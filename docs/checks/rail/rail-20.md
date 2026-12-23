# `RAIL-20` Reference input without its own decoupling, or from a noisy rail

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7, RPT-1 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The reference inputs of MCUs (VREF+, AREF, VREF), and those of other parts whose [part data](../../part-database.md) asks for a capacitor there: the capacitors on the pin's net, and the converter that makes the net.

**What it catches.** A reference input with no capacitor on its net, 0 Ω links included, or one that is directly on the output of a switching converter with no filter.

**What it leaves out.** A net that also supplies a part is a rail, and its capacitors are `DEC-1`'s. A pin named VREF+, VREFP or VDDA that shares a rail with digital supplies is `RAIL-19`'s. The reference pins of amplifiers, translators and USB bridges, which are offsets, supplies or bias pins. The capacitor's value is not compared with the datasheet.

**Why it matters.** Every ADC reading is a ratio to the reference: reference noise and droop during the sampling current spikes are conversion errors, one for one. A shared capacitor three centimetres away does not hold the reference during the charge-redistribution spikes.

**Example.** An STM32 in a 100-pin package with an external reference on VREF+ and no capacitor at the pin: AN2834 asks for 10 nF and 1 µF on VREF+ (and 10 nF + 1 µF on VDDA). An RP2350's reference is its ADC_AVDD, which can have its decoupling and still lack a filter from the buck (`RAIL-19`).

**How to check.** Take the reference pins by role. On the pin's net look for a capacitor; one on the far side of a series resistor does not count. Then trace the net back: when a switching converter makes it, a ferrite, a resistor or a linear regulator has to be in between.

**Fix.** The decoupling the datasheet gives at the pin; for accuracy an external reference (`ANA`) or a filtered rail.

**References.** AN2834 §3.2.1 (reference voltage noise), §3.2.3 (reference decoupling and impedance), §4.2.1 (VDDA and VREF+ decoupling, Figure 20).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-20` reports on it.

### `rail-20_reference_inputs`

<div class="berc-sheet" markdown>
![The test schematic rail-20_reference_inputs](../../assets/schematics/rail-20_reference_inputs.svg#only-light){ width="4385" }
![The test schematic rail-20_reference_inputs](../../assets/schematics/rail-20_reference_inputs-dark.svg#only-dark){ width="4385" }
</div>

```text
  warning    RAIL-20 #jhn   reference input U2.1 (AREF) takes +3V3, the output of the switching converter U3, with no filter: its ripple is in every conversion
                            net +3V3, pin U2.1
                            related: part U3
                            fix: a reference or a linear regulator for the pin, or a ferrite or a small resistor with the capacitors on the pin's side
  warning    RAIL-20 #q1p   reference input U1.1 (VREF+) on /VREF_A has no capacitor: the current it draws at each conversion moves the reference
                            net /VREF_A, pin U1.1
                            fix: the capacitors the datasheet gives for the reference, from the pin to the ground pin beside it
```

RAIL-20 also fires on the test schematics of other checks: `ana-17_ratiometric_sensors`.

<!-- berc:generated-end -->

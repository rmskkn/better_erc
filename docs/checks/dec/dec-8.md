# `DEC-8` Decoupling only on the source side of a ferrite, filter or series resistor

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5 |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Rails split by series parts, capacitors per sub-net.

**What it catches.** A power pin on a net reached through a ferrite, filter inductor or series resistor, where all the capacitors sit on the source side and none on the pin's side.

**Why it matters.** The series part is there to stop current spikes from crossing; with the capacitors on the wrong side the pin's spikes now go *through* the filter impedance, so the pin sees more noise than with no filter at all. It happens when a filter is inserted into an existing net and the capacitors keep the old net name.

**Example.** The right form: `+3V3A` is `+3V3` through a 0 Ω resistor, with 4.7 µF and 100 nF on the `+3V3A` side, at the VDDA pin. Rename the capacitors' net back to `+3V3` and VDDA has nothing local: that is the case the check flags.

**How to check.** For each two-pin series part between two rail nets (`NET-5`), the net that holds power-input pins must also hold at least one capacitor to ground.

**Fix.** Put the capacitors on the load side, at the pin; keep a capacitor on the source side only if the filter design needs it.

**References.** MT-101 "Localized high frequency decoupling recommendations" (correct vs incorrect ferrite placement figure); Ferrite Beads Demystified.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DEC-8` reports on it.

### `dec-8_source_side_caps`

<div class="berc-sheet" markdown>
![The test schematic dec-8_source_side_caps](../../assets/schematics/dec-8_source_side_caps.svg#only-light){ width="2701" }
![The test schematic dec-8_source_side_caps](../../assets/schematics/dec-8_source_side_caps-dark.svg#only-dark){ width="2701" }
</div>

```text
  warning    DEC-8 #t0v     +3V3_VDDA behind resistor R1 feeds 1 power pin and has no capacitor; C1 and C2 sit on the source side +3V3_DCDC
                            net +3V3_VDDA, part R1
                            related: net +3V3_DCDC, part C1, part C2
                            fix: put the capacitors on the load side, at the pins
```

DEC-8 also fires on the test schematics of other checks: `dec-1_no_decoupling`, `mem-5_card_detect_switch`, `mem-7_uhs_on_fixed_supply`, `rail-5_unsourced_rail`, `rate-28_inductor_heating`, `rate-6_regulator_current`, `short-6_sense_nets`.

<!-- berc:generated-end -->

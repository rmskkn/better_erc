# `DEC-4` Caution against ferrite beads without measurements

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5 |

**Data it needs:** graph, part classes, rails, values.

<!-- berc:facts-end -->

**Looks at.** Ferrites in power paths.

**What it catches.** A ferrite bead in series with a supply (between two rails, or between a rail and a part's power pin).

**Why it matters.** A bead is an inductor at low frequency and a resistor only in a band; with the decoupling capacitor behind it it forms an LC low-pass with a resonant peak, often in the hundreds of kHz to a few MHz, where it *amplifies* noise instead of filtering it. Its impedance also drops with DC bias current (`DEC-9`). A bead added "for cleanliness" without looking at the impedance curve at the operating current or measuring the result can make the rail worse.

**Example.** An 0603 bead feeding an ADC's AVDD with 10 µF behind it: a low-frequency inductance of about 1 µH with 10 µF resonates near 50 kHz, in the band of a switching regulator's ripple and its harmonics, and the AVDD ripple at that frequency is higher than without the bead.

**How to check.** Ferrites (designator `FB`/`L` with a bead value or library class) in series on a rail; report each as a suggestion with the LC resonance computed from the bead inductance and the capacitance behind it.

**Fix.** Check the bead's impedance at the rail current, damp the resonance (a series resistor or a lossy capacitor, as in the ADI article), or use a 0 Ω or an RC filter; measure the ripple either way.

**References.** Ferrite Beads Demystified ("DC bias current considerations", LC resonance and damping); MT-101 "Resonant circuits formed by LC decoupling networks"; Wikipedia, Ferrite bead.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DEC-4"]`, or for one run with `--set DEC-4.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DEC-4.bead_inductance` | 0.000001 H | low-frequency inductance assumed for a bead while its part data is not known |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DEC-4` reports on it.

### `dec-4_ferrite_beads`

<div class="berc-sheet" markdown>
![The test schematic dec-4_ferrite_beads](../../assets/schematics/dec-4_ferrite_beads.svg#only-light){ width="2683" }
![The test schematic dec-4_ferrite_beads](../../assets/schematics/dec-4_ferrite_beads-dark.svg#only-dark){ width="2683" }
</div>

```text
  suggestion DEC-4 #9ve     ferrite FB1 in series from +3V3 to +3V3_A: with 1 µF behind it the LC resonance is near 159.155 kHz; check its impedance at the rail current and the ripple (estimate)
                            net +3V3, net +3V3_A, part FB1
                            capacitance behind it = 1 µF (C3) (derived capacitors from the load side to ground)
                            bead inductance = 1 µH (assumed DEC-4 bead_inductance: no part data for the bead)
                            fix: look at the bead's impedance curve at the operating current, damp the resonance (series R or a lossy capacitor), or use a 0 Ω or an RC filter; measure the ripple
```

DEC-4 also fires on the test schematics of other checks: `ana-17_ratiometric_sensors`, `bkf-10_translator_pull_ups`, `dec-6_bulk_capacitance`, `dec-8_source_side_caps`, `dec-9_bead_current`, `lvl-7_several_rails`, `mem-12_card_power`, `name-8_moving_rails`, `pas-34_beads_as_inductors`, `pas-35_undamped_beads`, `pin-3_series_parts`, `pin-6_unfiltered_inputs`, `rail-11_feedback_sense_point`, `rail-19_unfiltered_analog_supply`, `rail-1_unpowered_pins`, `rail-20_reference_inputs`, `rail-2_divider_output`, `rail-3_wrong_voltage_names`, `rail-4_fixed_output`, `rail-5_unsourced_rail`, `rail-8_output_capacitors`, `rate-6_regulator_current`, `seq-3_card_supply`, `test-2_duplicate_test_points`, `usb-5_device_bulk`.

<!-- berc:generated-end -->

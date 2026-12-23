# `BOM-11` Same value in two packages

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, part classes, values.

<!-- berc:facts-end -->

**Looks at.** Value and footprint.

**What it catches.** One value used in two case sizes: 100 nF in 0402 and in 0603, 10 kΩ in 0402 and 0805.

**Why it matters.** Two BOM lines and two reels for one value, and often unintended (a block copied from another board). Sometimes it is right: power rating, voltage rating, or DC-bias derating ask for the bigger case.

**Example.** A board with 23 × 100 nF 0402 and 2 × 100 nF 0603 (copied with a USB block from an older design).

**How to check.** Group by value and footprint; report values with more than one package, with designators. better_erc (`erc_checks/src/bom/bom_11.rs`) groups the fitted parts whose value reads in their class's unit (resistors, capacitors, inductors, ferrites, crystals, fuses) by class and value (`100n` and `100nF` are one), and reports a value in more than one package: the case size, else the footprint name.

**Fix.** Move the minority to the majority package unless rating or derating needs the bigger one.

**References.** EPCI DC bias §2 (0805 vs 0603 capacitance loss with DC bias); catalogue `BOM-2`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOM-11` reports on it.

### `bom-11_packages`

<div class="berc-sheet" markdown>
![The test schematic bom-11_packages](../../assets/schematics/bom-11_packages.svg#only-light){ width="1231" }
![The test schematic bom-11_packages](../../assets/schematics/bom-11_packages-dark.svg#only-dark){ width="1231" }
</div>

```text
  suggestion BOM-11 #tpx    capacitor 100 nF in 2 packages: 3 × 0402 (C1, C2, C3), 1 × 0603 (C4)
                            part C1, part C2, part C3, part C4
                            fix: move the minority to 0402 unless a power, voltage or DC-bias rating needs the bigger case
```

BOM-11 also fires on the test schematics of other checks: `bom-19_odd_one_out`, `bom-2_second_ratings`, `bom-4_resistor_arrays`, `lay-11_tight_small_parts`, `lib-17_stale_links`, `lib-6_package_vs_footprint`, `lib-8_chip_pads`, `pas-17_stiff_capacitors`, `pas-19_resistor_ahead_of_clamp`, `pas-25_shunt_technology`, `pas-28_ntc_self_heating`, `rate-1_capacitor_voltage`, `rate-29_zero_ohm_current`, `rate-2_resistor_power`, `rate-9_resistor_voltage`.

<!-- berc:generated-end -->

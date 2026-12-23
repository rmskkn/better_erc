# `WIRE-13` Output pin whose net reaches no input

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist (NET-10 to look through series resistors |

**Data it needs:** graph, part classes.

<!-- berc:facts-end -->

**Looks at.** Pin types, signal following through series parts.

**What it catches.** A net driven by an output pin with no input, bidirectional or passive load other than passives to a rail, test points or a connector-free dead end.

Two passives are loads themselves. An inductor or ferrite bead into a rail takes a converter's switch node, and a resistor or capacitor takes an output named as a setting pin (`REF`, `ISET`, `COMP`), whose value the part sets. An output with only a test point, or with only a resistor to a rail under any other name, is still reported.

**Why it matters.** An output that drives nothing is a function that was designed and then lost on the way: the consumer was deleted, renamed (`WIRE-1`), or sits on another sheet behind a broken sheet pin (`WIRE-4`). Sometimes it is on purpose (a spare kept for rework), and then the review should say so.

**Example.** The serial output of the last shift register in a 32-bit chain goes to a test point only: the MCU cannot read the chain back to verify that it loaded. It may be a deliberate choice, and it is exactly the kind of net this check lists for a decision.

**How to check.** For each output pin, follow the net through series resistors (`NET-10`) and list nets where no other pin is an input, bidirectional or an IC pin of unknown type.

**Fix.** Connect the consumer, or note why the output is spare (and add a test point if it should be measurable).

**References.** KiCad sections "Pin electrical types" and "ERC violation severity and pin conflicts map"; catalogue `WIRE-1`, `WIRE-4`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."WIRE-13"]`, or for one run with `--set WIRE-13.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `WIRE-13.max_hops` | 3 | how many series parts (R, C, L, ferrite, jumper) the search for a load looks through |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only WIRE-13` reports on it.

### `wire-13_output_to_nowhere`

<div class="berc-sheet" markdown>
![The test schematic wire-13_output_to_nowhere](../../assets/schematics/wire-13_output_to_nowhere.svg#only-light){ width="1836" }
![The test schematic wire-13_output_to_nowhere](../../assets/schematics/wire-13_output_to_nowhere-dark.svg#only-dark){ width="1836" }
</div>

```text
  warning    WIRE-13 #441   /QH_CHK: driven by U1.9 (QH') and taken by no input, only passives, test points or other outputs
                            net /QH_CHK, pin U1.9
                            fix: connect the consumer, or note why the output is spare (a test point if it should be measurable)
```

### `wire-13_passive_loads`

<div class="berc-sheet" markdown>
![The test schematic wire-13_passive_loads](../../assets/schematics/wire-13_passive_loads.svg#only-light){ width="1164" }
![The test schematic wire-13_passive_loads](../../assets/schematics/wire-13_passive_loads-dark.svg#only-dark){ width="1164" }
</div>

```text
  warning    WIRE-13 #61d   /LED: driven by U2.4 (LED) and taken by no input, only passives, test points or other outputs
                            net /LED, pin U2.4
                            fix: connect the consumer, or note why the output is spare (a test point if it should be measurable)
  warning    WIRE-13 #ec4   /REF_TP: driven by U3.1 (REF) and taken by no input, only passives, test points or other outputs
                            net /REF_TP, pin U3.1
                            fix: connect the consumer, or note why the output is spare (a test point if it should be measurable)
```

WIRE-13 also fires on the test schematics of other checks: `ana-5_reference_divider`, `ana-7_output_swing`, `bkf-2_lines_across_domains`, `bom-4_placement`, `boot-10_fpga_configuration_pins`, `boot-3_wrong_boot_level`, `boot-7_flash_on_second_select`, `dbg-5_silent_flags`, `draw-40_carried_cluster`, `draw-40_signal_branch`, `draw-56_wire_would_do`, `drv-14_fan_connector`, `eth-10_powered_device`, `eth-13_magnetics_ratings`, `eth-14_strap_dividers`, `eth-2_rgmii_delay`, `eth-6_ref_clk_direction`, `hs-12_lane_directions`, `hs-9_choke_on_lanes`, `name-4_uart_names`, `pas-36_choke_for_a_slow_bus`, `pas-6_timing_capacitors`, `rf-1_tuning_network`, `ser-5_incomplete_buses`, `wire-7_flag_on_wired_pin`.

<!-- berc:generated-end -->

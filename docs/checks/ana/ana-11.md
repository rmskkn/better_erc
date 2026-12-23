# `ANA-11` Unused op-amp channel left floating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Op-amp units and their pins.

**What it catches.** A channel of a dual or quad op-amp whose inputs (and output) are not connected, or are connected in a way that drives it into saturation.

**Why it matters.** A floating channel picks up whatever is around it and its output swings between the rails, drawing extra supply current and coupling into the used channels in the same package. Tying both inputs to a rail is no better: the input stage may sit outside its common-mode range or see a large differential voltage. TI's guidance is a follower whose input is held inside the common-mode and output ranges, ideally at mid-supply.

**Example.** The spare follower of a TLV9004 has its input grounded on a single 5 V supply. The TLV9004 input range includes ground, but the output cannot reach 0 V, so the loop sits in saturation at the bottom rail: the configuration TI's note warns about. A 10 kΩ / 10 kΩ divider to mid-supply, or the input tied to any in-range voltage already on the board, is the clean version.

**How to check.** For each op-amp unit, inputs with no connection, or a follower whose non-inverting input is on the negative rail while the part's output cannot reach it.

**Fix.** Wire the channel as a follower with its input at mid-supply or any voltage inside the input and output ranges.

**References.** SBOA204 (single-supply implementation, Figure 2; grounded follower input saturates the output); TLV9004 §8.3.2, §8.3.3.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-11` reports on it.

### `ana-11_unused_channels`

<div class="berc-sheet" markdown>
![The test schematic ana-11_unused_channels](../../assets/schematics/ana-11_unused_channels.svg#only-light){ width="2882" }
![The test schematic ana-11_unused_channels](../../assets/schematics/ana-11_unused_channels-dark.svg#only-dark){ width="2882" }
</div>

```text
  warning    ANA-11 #3wn    op-amp U1 unit 2: an unused channel left open (U1.5 (+) and U1.6 (-)); it picks up noise, swings between the rails and draws current
                            part U1, pin U1.5, pin U1.6
                            fix: wire the channel as a follower with its input at mid-supply, or any voltage inside the input and output ranges
  warning    ANA-11 #pmy    op-amp U2 unit 2: a follower with its input on GND, a supply rail: unless the output swings to that rail the loop saturates (estimate)
                            part U2, pin U2.5
                            related: net GND
                            output swing to the rail = not reaching it (assumed ANA-11: output swing not known (no part data), assumed not rail to rail)
                            fix: wire the channel as a follower with its input at mid-supply, or any voltage inside the input and output ranges
  warning    ANA-11 #neh    op-amp U3 unit 2: both inputs on rails (GND and GND): outside the common-mode range or with a large differential voltage
                            part U3, pin U3.5, pin U3.6
                            related: net GND
                            fix: wire the channel as a follower with its input at mid-supply, or any voltage inside the input and output ranges
```

ANA-11 also fires on the test schematics of other checks: `ana-6_common_mode_range`, `ana-7_output_swing`, `ana-9_capacitive_loads`, `dec-10_unsourced_bypass`, `draw-12_right_to_left`, `draw-36_loop_and_stub_labels`, `lib-13_units_disagree`, `lib-14_unplaced_units`, `mux-6_analog_on_digital_pin`.

<!-- berc:generated-end -->

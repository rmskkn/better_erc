# `DRV-6` Q-Q chain not back to back

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist (FET pin names, channel type from the symbol |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** FET orientation (source and drain), channel type.

**What it catches.** Two MOSFETs in series meant to block current in both directions (a bidirectional switch, pogo-pin or connector VBUS protection, a power selector) whose body diodes point the same way, so one direction is not blocked at all; the thresholds of both FETs are checked along with it.

**Why it matters.** A single MOSFET blocks only one direction; its body diode conducts in the other. Two in series block both only when they face each other (source to source, or drain to drain). Drawn in the same orientation the pair behaves like one FET: the "switch" leaks the full current through both body diodes in one direction.

**Example.** Three back-to-back PMOS pairs select 5 V, 3.3 V or 1.8 V for an IO reference rail, and with all three off a level fed in through a connector is blocked from all three rails. With the 3.3 V pair drawn in series instead of back to back, an external 5 V on the connector would flow straight into the 3.3 V rail.

**How to check.** Chains of two FETs between two nets with a shared middle node; the body diodes, from pin names and channel type, must point in opposite directions.

**Fix.** Turn one FET around so the sources (or drains) meet in the middle, and drive both gates together.

**References.** SLVAE57 §4 "Reverse Battery Protection using MOSFETs", §5 "Reverse Polarity Protection vs Reverse Current Blocking", §6.6.1 "Back-to-Back FET Driving Ideal Diode Controllers"; AN11158 §2.2 "Pinning information" (the body diode).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-6` reports on it.

### `drv-6_back_to_back`

<div class="berc-sheet" markdown>
![The test schematic drv-6_back_to_back](../../assets/schematics/drv-6_back_to_back.svg#only-light){ width="2531" }
![The test schematic drv-6_back_to_back](../../assets/schematics/drv-6_back_to_back-dark.svg#only-dark){ width="2531" }
</div>

```text
  error      DRV-6 #19p     Q3 (source at /MID_B) and Q4 (drain at /MID_B) are in series between +3V3 and /VREF_OUT with their body diodes the same way: current from +3V3 flows through both diodes
                            net /MID_B, part Q3, part Q4
                            related: net +3V3, net /VREF_OUT
                            fix: turn one FET around so the sources (or drains) meet in the middle, and drive both gates together
```

<!-- berc:generated-end -->

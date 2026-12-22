# `RAIL-15` Enable pin tied or driven above its maximum, or below its high threshold

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, pin thresholds, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The enable and shutdown pins of regulators and load switches: the highest voltage that reaches the pin itself, against the pin's absolute maximum and high threshold (VIH) in the part data. The voltage is that of the rail the pin is tied to, of the resistor network in front of it (a pull-up, a divider, a series resistor) with every rail at its maximum, or of the supply of the pin that drives it.

**What it catches.** An EN pin tied straight to a rail above its absolute maximum, or driven from a rail or GPIO whose high is below the EN high threshold.

**What it leaves out.** A pin without limits in the part data, a rail without a known voltage, and a net that a connector, a zener, a diode or a pin of unknown use also reaches. A pin at 0 V is off on purpose. The high threshold is not judged on an active-low pin, nor on one with an internal pull-up. Above the maximum behind a resistor the finding is an estimate, because a part with an internal clamp may allow it with a limited current.

**Why it matters.** Many regulators have a low-voltage EN (6 V, or Vin + 0.3 V) even when Vin goes much higher; tying EN to Vin is a habit copied from parts whose EN is high-voltage. Above the rating the pin breaks down; below VIH the part never starts or starts at random.

**Example.** The AP64060 on B153A has EN tied to VIN: fine, its EN "is a high-voltage pin and can be directly connected to VIN". The same tie on a TLV702 is out of rating above 6 V (EN max is VIN + 0.3 V or 6 V, whichever is smaller); an AOZ1375DI (EN max 6 V) tied to a 20 V VBUS breaks down.

**How to check.** The voltage at the EN pin (the rail from `NET-5` through the resistors in front of the pin, or the driving pin's supply) against the part's EN absolute maximum and VIH (`NET-7`). A maximum relative to the supply (VIN + 0.3 V) is taken with that supply at its own maximum.

**Fix.** A divider from Vin (which also sets a UVLO, `RAIL-25`), or drive EN from logic of the right level.

**References.** AP64060 "Enable"; TLV702 §6.1 (EN absolute maximum, note 3), §6.5 (VEN(high)); AOZ1375DI Absolute Maximum Ratings (EN to GND 6 V).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-15` reports on it.

### `rail-15_enable_levels`

<div class="berc-sheet" markdown>
![The test schematic rail-15_enable_levels](../../assets/schematics/rail-15_enable_levels.svg#only-light){ width="2659" }
![The test schematic rail-15_enable_levels](../../assets/schematics/rail-15_enable_levels-dark.svg#only-dark){ width="2659" }
</div>

```text
  error      RAIL-15 #h8c   U1.3 (EN) of TLV70218 gets 5 V from +5V, above its maximum of 3.6 V
                            pin U1.3
                            related: net +5V
                            maximum = 3.6 V (SLVSAG6D table 6.1 p. 4, table 6.5 p. 5) (partdb builtin:ti/tlv702.toml TLV702)
                            +5V voltage = 5 V (derived voltage from the net name)
                            fix: a divider that keeps the pin within its maximum, or an enable from logic of the right level
                            input in1:5395ea119b83e127
  error      RAIL-15 #tev   U11.3 (EN) of TLV70218 gets 5 V from U12.3 (PA0), supplied by +5V, above its maximum of 3.6 V
                            pin U11.3
                            related: net +5V, pin U12.3
                            maximum = 3.6 V (SLVSAG6D table 6.1 p. 4, table 6.5 p. 5) (partdb builtin:ti/tlv702.toml TLV702)
                            +5V voltage = 5 V (derived voltage from the net name)
                            fix: a divider that keeps the pin within its maximum, or an enable from logic of the right level
                            input in1:5395ea119b83e127
  error      RAIL-15 #hrh   U2.3 (EN) of AOZ1375DI-01 gets 24 V from +24V, above its maximum of 6 V
                            pin U2.3
                            related: net +24V
                            maximum = 6 V (AOZ1375DI p. 3, thresholds p. 4, open pin p. 12) (partdb builtin:aos/aoz1375di.toml AOZ1375DI)
                            +24V voltage = 24 V (derived voltage from the net name)
                            fix: a divider that keeps the pin within its maximum, or an enable from logic of the right level
                            input in1:7aa3a8441eb003fc
  error      RAIL-15 #ym3   U3.3 (EN) of RT5760A gets 24 V from +24V through R1, above its maximum of 6.5 V (estimate)
                            pin U3.3
                            related: net +24V, part R1
                            maximum = 6.5 V (DS5760-04 p. 9 and 10, open pin p. 3) (partdb builtin:richtek/rt5760.toml RT5760)
                            +24V voltage = 24 V (derived voltage from the net name)
                            pin current = none (assumed the pin has no internal clamp and draws no current through its resistor)
                            fix: a divider that keeps the pin within its maximum, or an enable from logic of the right level
                            input in1:eb27122e08e1911b
  error      RAIL-15 #znb   U4.3 (EN) of RT5760A gets at most 454.545 mV from +5V through R2 and R3, below its high threshold of 950 mV: the part may never start
                            pin U4.3
                            related: net +5V, part R2, part R3
                            high threshold = 950 mV (DS5760-04 p. 9 and 10, open pin p. 3) (partdb builtin:richtek/rt5760.toml RT5760)
                            +5V voltage = 5 V (derived voltage from the net name)
                            fix: an enable from a higher rail, or a divider that gives more than the threshold
                            input in1:f0f436e410a716ef
  error      RAIL-15 #ws8   U5.3 (EN) of TLV70218 gets at most 800 mV from +0V8, below its high threshold of 900 mV: the part may never start
                            pin U5.3
                            related: net +0V8
                            high threshold = 900 mV (SLVSAG6D table 6.1 p. 4, table 6.5 p. 5) (partdb builtin:ti/tlv702.toml TLV702)
                            +0V8 voltage = 800 mV (derived voltage from the net name)
                            fix: an enable from a higher rail, or a divider that gives more than the threshold
                            input in1:b030e1385ca93f82
```

<!-- berc:generated-end -->

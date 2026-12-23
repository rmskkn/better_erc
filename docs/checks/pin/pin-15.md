# `PIN-15` Fuse voltage rating below the supply voltage

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, CFG-2 |

**Data it needs:** graph, part classes, values, rails, rail voltages.

<!-- berc:facts-end -->

**Looks at.** Fuse voltage rating, from its MPN in the parts snapshot, its `Voltage` field or its value (`5A 32V`), and the highest voltage of the rail it is on.

**What it catches.** A fuse whose voltage rating (for DC, the DC rating) is below the voltage of the rail it is on.

**Why it matters.** The voltage rating is the voltage at which the fuse is guaranteed to clear the fault: when the element melts, the arc across the gap must go out. At a higher voltage, and in DC where there is no zero crossing, the arc can keep burning, the fuse body ruptures and the circuit is not interrupted. The fuse "works" in every test until the fault it is there for.

**Example.** A 32 V DC automotive blade fuse on a 48 V telecom input: it carries the load fine and fails to break a short.

**How to check.** `rated_voltage` of each MPN in the parts snapshot (`CFG-9`), else the `Voltage` field, else the voltage in the value; the rail voltage from the project, with its maximum, not its nominal, else from the net name (`NET-5`, `CFG-2`). Whether a rating is for AC or DC is not known to the check: compare the DC rating on a DC rail by hand.

**Fix.** A fuse rated at or above the maximum supply voltage, with a DC rating for DC rails.

**References.** Fuseology "Selection Factors" 2 (application voltage: the fuse rating must be equal to or greater than the available circuit voltage) and "Voltage Rating"; Wikipedia, Fuse (electrical).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-15` reports on it.

### `pin-15_fuse_voltage`

<div class="berc-sheet" markdown>
![The test schematic pin-15_fuse_voltage](../../assets/schematics/pin-15_fuse_voltage.svg#only-light){ width="2116" }
![The test schematic pin-15_fuse_voltage](../../assets/schematics/pin-15_fuse_voltage-dark.svg#only-dark){ width="2116" }
</div>

```text
  warning    PIN-15 #vgx    F1 (5A 32V) is rated 32 V, +48V_IN reaches 48 V: it may not break a fault there
                            part F1, item F1 Value
                            related: net +48V_IN
                            Value = 5A 32V (sch pin-15_fuse_voltage.kicad_sch)
                            +48V_IN = 48 V (derived voltage from the net name)
                            fix: a fuse rated at or above the highest supply voltage, with a DC rating on a DC rail
                            input in1:26df0de1a3adc19a
  warning    PIN-15 #7fa    F2 (32V) is rated 32 V, +48V_IN reaches 48 V: it may not break a fault there
                            part F2, item F2 Voltage
                            related: net +48V_IN
                            Voltage = 32V (sch pin-15_fuse_voltage.kicad_sch)
                            +48V_IN = 48 V (derived voltage from the net name)
                            fix: a fuse rated at or above the highest supply voltage, with a DC rating on a DC rail
                            input in1:957f58df15d0fb89
  warning    PIN-15 #xxe    F5 Mpn1 MF-MSMF110/16: rated 16 V, +24V_IN reaches 24 V
                            part F5, item F5 Mpn1
                            related: net +24V_IN
                            net +24V_IN = 24..24 (derived voltage from the net name)
                            Mpn1.rated_voltage = 16 (partdb parts.lock.toml MF-MSMF110/16 rated_voltage (manual))
                            fix: a fuse rated at or above the highest supply voltage, with a DC rating on a DC rail
                            input in1:cbc72b8d9aa9d53a
```

PIN-15 also fires on the test schematics of other checks: `pin-7_fuse_load`.

<!-- berc:generated-end -->

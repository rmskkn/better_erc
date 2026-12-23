# `RATE-4` MOSFET Vds rating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, CFG-5, LIB-3 |

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The voltages of the drain and source nets of each MOSFET, and its drain-source rating from the part database. A net without a voltage of its own takes that of the highest rail that a resistor, an inductor or a diode ties it to. A net that another MOSFET switches to a rail, such as the switching node of a half-bridge, takes the voltage of that rail.

**What it catches.** A MOSFET whose maximum drain-source voltage is below, or too close to, the highest voltage it must block between drain and source.

**Why it matters.** Above Vds(max) the FET avalanches: it may survive a few events, then fails short, which for a power switch means the load is always on or the supply is shorted. Inductive loads and hot-plugged inputs add spikes above the steady voltage. Load switches on USB-C VBUS must block whatever the port can negotiate.

**Example.** A MOSFET switches the VBUS of a USB-C receptacle onto a header pin. VBUS can be 20 V after PD negotiation, so a MOSFET rated 20 V has no margin: with the default derating of 1.25 it needs at least 25 V, in practice a 30 V part.

**How to check.** The voltage to block is the largest difference between the two ends when the transistor is off, and either end may also be at 0 V: a load behind a switch that is off, or a rail that is not up yet. That voltage times `derating.mosfet_vds` (1.25 unless the project file sets it) must not exceed the rating.

The check says nothing about a drain that a divider, a lower rail, a zener or a TVS may hold below the rail, a net whose voltage is not known, or a MOSFET without a rating in the part database. It does not add the spikes of an inductive load.

The factor 1.25 is a chosen margin, not a datasheet limit.

**Fix.** A FET with a higher Vds rating; a clamp (TVS, snubber, freewheeling diode) for inductive spikes.

**References.** Wikipedia, USB hardware "USB Power Delivery" (fixed supplies up to 20 V); AoE3 chapter 3 (FETs).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-4` reports on it.

### `rate-4_mosfet_vds`

<div class="berc-sheet" markdown>
![The test schematic rate-4_mosfet_vds](../../assets/schematics/rate-4_mosfet_vds.svg#only-light){ width="2195" }
![The test schematic rate-4_mosfet_vds](../../assets/schematics/rate-4_mosfet_vds-dark.svg#only-dark){ width="2195" }
</div>

```text
  warning    RATE-4 #6a5    Q3 (AO3401A) blocks up to 28 V at +28V when it is off: its drain-source rating of 30 V is below 1.25 times that
                            net +28V, part Q3
                            +28V voltage = 28 V (derived voltage from the net name)
                            drain-source rating = 30 V (AO3401A p. 1) (partdb builtin:aos/ao3401a.toml AO3401A)
                            derating.mosfet_vds = 1.25 (derived default derating.mosfet_vds)
                            fix: a MOSFET with a higher drain-source rating; an inductive load needs a clamp as well
                            input in1:8f14c397c68b02c8
  warning    RATE-4 #jjj    Q1 (SSM3K16FV) blocks up to 24 V at /LOAD1 when it is off, above its drain-source rating of 20 V
                            net /LOAD1, part Q1
                            related: net +24V
                            +24V voltage = 24 V (derived voltage from the net name)
                            drain-source rating = 20 V (SSM3K16FV p. 1) (partdb builtin:toshiba/ssm3k16fv.toml SSM3K16FV)
                            derating.mosfet_vds = 1.25 (derived default derating.mosfet_vds)
                            fix: a MOSFET with a higher drain-source rating; an inductive load needs a clamp as well
                            input in1:ca8406f4dbc43f78
  warning    RATE-4 #9qs    Q8 (SSM3K16FV) blocks up to 24 V at /SW7 when it is off, above its drain-source rating of 20 V
                            net /SW7, part Q8
                            related: net +24V
                            +24V voltage = 24 V (derived voltage from the net name)
                            drain-source rating = 20 V (SSM3K16FV p. 1) (partdb builtin:toshiba/ssm3k16fv.toml SSM3K16FV)
                            derating.mosfet_vds = 1.25 (derived default derating.mosfet_vds)
                            fix: a MOSFET with a higher drain-source rating; an inductive load needs a clamp as well
                            input in1:43f7775af59047b0
```

<!-- berc:generated-end -->

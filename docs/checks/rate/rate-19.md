# `RATE-19` Parts on a PD-capable VBUS rated below 22 V

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, CFG-2, CFG-5 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The VBUS nets of each USB-C port that can go above 5 V, and the voltage ratings of the capacitors, MOSFETs, TVS diodes, supply pins and connectors on them.

**What it catches.** Capacitors, FETs, TVS diodes, regulators and connectors on a USB-C VBUS that can carry Power Delivery voltages, rated below 22 V.

**Why it matters.** USB PD's standard power range has fixed supplies up to 20 V; with tolerance and transients VBUS goes above that. A board that "only uses 5 V" still sees 20 V if its own firmware, a PD controller, a pass-through to another port or a misbehaving charger negotiates it. Parts chosen for a 5 V VBUS (6.3 V and 10 V capacitors, a 6 V LDO, a 12 V TVS) fail at the first PD contract.

**Example.** A board passes the receptacle's VBUS through a MOSFET to a header pin. The host can negotiate 9 to 20 V, so the MOSFET, the input capacitors and whatever the header feeds must all be rated for 20 V plus margin, and a net name like `+5V` hides that (`NAME-8`).

**How to check.** A port counts when a USB Power Delivery controller is on its CC lines (the UCPD of an MCU, or a part whose symbol or description says Power Delivery), or when the project file states a voltage above 5.5 V for VBUS. The connector alone is no reason, nor is a net name. A port with a controller that only supplies power is left out.

The highest VBUS is the stated one, else `pd_vbus_max` (20 V). Parts behind fuses, ferrites, inductors and resistors up to 100 Ω count as on VBUS; parts behind a switch do not. The limits are:

| Part | Must be at least |
|---|---|
| Capacitor to ground, rated voltage | highest VBUS × `margin` (22 V) |
| MOSFET that switches VBUS, drain-source voltage | highest VBUS × `margin` |
| Another connector, rated voltage | highest VBUS × `margin` |
| Supply pin of an IC, any VBUS pin of a regulator or load switch | absolute maximum: highest VBUS × `margin`; operating maximum: highest VBUS |
| TVS to ground, standoff voltage | highest VBUS |

Where the project file states the voltage, only capacitors are judged here: the other checks of ratings use the stated voltage for the rest. A capacitor that [`RATE-1`](rate-1.md) reports is left out. A part without a rating in the part database, the parts snapshot or its fields is not judged.

For a port whose firmware never asks for more than 5 V, state 5 V for its VBUS net in the project file.

The `margin` of 1.1 is a chosen value for tolerance and transients on top of 20 V.

**Fix.** Parts rated 25 V or more (capacitors often 35-50 V for margin against bias and transients), or a switch that disconnects the 5 V-only parts above 5.5 V.

**References.** Wikipedia, USB hardware "USB Power Delivery" (fixed supply voltages up to 20 V).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RATE-19"]`, or for one run with `--set RATE-19.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RATE-19.vbus_max` | 5.5 V | the highest VBUS of a port with no USB Power Delivery and no voltage in the project file |
| `RATE-19.pd_vbus_max` | 20 V | the highest VBUS taken for a port with a USB Power Delivery controller on CC, unless the project file states the net's voltage |
| `RATE-19.margin` | 1.1 | the least rating of a part on VBUS over the highest VBUS: 22 V for 20 V |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-19` reports on it.

### `rate-19_pd_vbus_ratings`

<div class="berc-sheet" markdown>
![The test schematic rate-19_pd_vbus_ratings](../../assets/schematics/rate-19_pd_vbus_ratings.svg#only-light){ width="2315" }
![The test schematic rate-19_pd_vbus_ratings](../../assets/schematics/rate-19_pd_vbus_ratings-dark.svg#only-dark){ width="2315" }
</div>

```text
  warning    RATE-19 #hdy   VBUS of USB connector J1 can reach 20 V, which U1 can negotiate: too much for C11 (16 V), D1 (12 V standoff), Q1 (12 V drain-source) and U2 (6 V absolute maximum at VIN) (estimate)
                            net /VBUS_1, part J1
                            related: part C11, part D1, part Q1, part U1, part U2, pin U2.1
                            highest VBUS = 20 V (assumed U1 can negotiate Power Delivery: VBUS up to `pd_vbus_max` unless the project file states less)
                            margin = 1.1 (derived RATE-19 default)
                            C11 rating = 16 V (Value) (sch rate-19_pd_vbus_ratings.kicad_sch)
                            D1 rating = 12 V (LITTELFUSE-SMAJ p. 2) (partdb builtin:littelfuse/smaj.toml SMAJ)
                            Q1 rating = 12 V (SLPS453E p. 1) (partdb builtin:ti/csd23382f4.toml CSD23382F4)
                            U2 rating = 6 V (SBVS310C table 6.1 p. 5) (partdb builtin:ti/tlv743p.toml TLV743P)
                            fix: parts rated for at least 22 V, or a switch that keeps VBUS off them above 5.5 V; a port that never negotiates more than 5 V says so in the project file, as the voltage of its VBUS net
                            input in1:1c41623f8ffe9585
  warning    RATE-19 #sq7   VBUS of USB connector J3 can reach 20 V: too much for C31 (10 V)
                            net /VBUS_3, part J3
                            related: part C31
                            highest VBUS = 20 V (project rate-19_pd_vbus_ratings.berc.toml nets."/VBUS_3".voltage)
                            margin = 1.1 (derived RATE-19 default)
                            C31 rating = 10 V (Value) (sch rate-19_pd_vbus_ratings.kicad_sch)
                            fix: parts rated for at least 22 V, or a switch that keeps VBUS off them above 5.5 V; a port that never negotiates more than 5 V says so in the project file, as the voltage of its VBUS net
                            input in1:68720fc95534f004
```

<!-- berc:generated-end -->

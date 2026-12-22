# `SHORT-10` TVS or zener with standoff voltage below the net voltage

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, CFG-2 |

**Data it needs:** graph, part classes, values, rails, rail voltages.

<!-- berc:facts-end -->

**Looks at.** Zeners from any rail to ground, and TVSs on rails that are not a power input: the zener or standoff voltage in the MPN or value, and the rail's highest voltage.

**What it catches.** A TVS whose reverse standoff voltage (VRWM) or a zener whose zener voltage is below the highest normal voltage of the net it protects.

**Why it matters.** A TVS is meant to be an open circuit up to VRWM and conduct only during a transient. Below the net's working voltage it conducts all the time: it heats, drags the rail down, or burns open and leaves the line unprotected. A zener clamp below the signal's high level clips every high.

**Example.** A 5 V TVS (SMAJ5.0A, VRWM 5 V) on a USB-C VBUS that negotiates 9 V or 20 V with USB PD: at 9 V it conducts heavily, the source sees a short and drops the contract, or the TVS fails short. A 5V6 zener that clamps a 3.3 V signal behind a series resistor is right: it is above the working level, so it stays open in normal use.

**How to check.** Standoff or zener voltage from the MPN (common TVS series, BZX84, BZX384, BZB84, BZT52, BZV55, MM3Z, MMSZ5V1, 1N47xx) or a value in volts (`5V6`), against the rail's maximum voltage: the range in the project file, else the voltage in its name (`NET-5`). Error for a zener, or a TVS above its minimum breakdown voltage (`breakdown_ratio` × standoff); warning for a TVS between the two. Left out: a TVS on a power input, which is `PIN-8`'s; a zener on a net fed only through a resistor, which is a shunt regulator; and clamps on signal nets.

**Fix.** Pick VRWM at or above the highest working voltage (and the clamp voltage below what the protected part survives); for PD VBUS a 24 V TVS class part.

**References.** SSZB130 §2.1 "Working Voltage (VRWM)"; ROHM TVS, point 1 "Selection with consideration of the voltage on the wiring"; Wikipedia, Transient-voltage-suppression diode "Characterization".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SHORT-10"]`, or for one run with `--set SHORT-10.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SHORT-10.breakdown_ratio` | 1.11 | the minimum breakdown voltage of a TVS over its standoff voltage, for an MPN that gives only the standoff |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SHORT-10` reports on it.

### `short-10_clamped_rails`

<div class="berc-sheet" markdown>
![The test schematic short-10_clamped_rails](../../assets/schematics/short-10_clamped_rails.svg#only-light){ width="2135" }
![The test schematic short-10_clamped_rails](../../assets/schematics/short-10_clamped_rails-dark.svg#only-dark){ width="2135" }
</div>

```text
  error      SHORT-10 #tsa  D1 (SMAJ5.0A) sees up to 12 V from +12V to GND, above its standoff voltage of 5 V and its minimum breakdown voltage of 6.4 V: it conducts in normal operation
                            net +12V, part D1
                            related: net GND
                            standoff voltage = 5 V (derived SMAJ5.0A: the standoff voltage in the part number)
                            highest voltage = 12 V (derived voltage from the net name)
                            minimum breakdown voltage = 6.4 V (derived SMAJ5.0A: the standoff voltage in the part number)
                            fix: a standoff or zener voltage at or above the rail's highest voltage, with a clamping voltage the parts on the rail survive
                            input in1:117cfeb085413d5b
  error      SHORT-10 #472  D3 (BZX84C5V6) sees up to 12 V from +12V to GND, above its zener voltage of 5.6 V: it conducts in normal operation
                            net +12V, part D3
                            related: net GND
                            zener voltage = 5.6 V (derived BZX84C5V6: the zener voltage in the part number)
                            highest voltage = 12 V (derived voltage from the net name)
                            fix: a standoff or zener voltage at or above the rail's highest voltage, with a clamping voltage the parts on the rail survive
                            input in1:090b484d1a1f105f
  error      SHORT-10 #dvv  D7 (SMAJ5.0A) sees up to 12 V from -12V to GND, above its standoff voltage of 5 V and its minimum breakdown voltage of 6.4 V: it conducts in normal operation
                            net -12V, part D7
                            related: net GND
                            standoff voltage = 5 V (derived SMAJ5.0A: the standoff voltage in the part number)
                            highest voltage = 12 V (derived voltage from the net name)
                            minimum breakdown voltage = 6.4 V (derived SMAJ5.0A: the standoff voltage in the part number)
                            fix: a standoff or zener voltage at or above the rail's highest voltage, with a clamping voltage the parts on the rail survive
                            input in1:ad53b6faff0b75ec
```

<!-- berc:generated-end -->

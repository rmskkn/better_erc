# `PIN-2` Fast blow fuse where inrush is expected

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, RPT-1 |

**Missing:** motors, relays, outputs to hot-plugged boards, current-limited supplies.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The one-time fuse behind a power input that is plugged in live, its nominal melting I²t from the part database, the input's voltage, and the capacitance behind the fuse.

**What it catches.** A fast-acting or very-fast-acting fuse ahead of a load that draws a large current pulse in normal operation: bulk capacitance charged on plug-in, a motor start, a hot-plugged downstream board.

**Why it matters.** A fuse opens on the energy it absorbs (I²t), not on the current alone. A fast fuse sized for the steady current melts on a few milliseconds of inrush, or survives it partly melted and opens weeks later after enough plug cycles: a nuisance trip that looks like a random field failure.

**Example.** A 1 A very-fast-acting chip fuse on a hot-plugged 24 V input followed by 2 × 220 µF. Only the cable and the capacitors' ESR limit the plug-in current: tens of amperes for a few hundred microseconds, an I²t in the range of the fuse's own melting I²t.

**How to check.** Charging a capacitance C to a voltage V turns C·V²/2 into heat in the resistance on the way, however the current runs, so the I²t of the pulse is C·V²/(2·R). R is `loop_ohms` (0.2 Ω, a chosen value, unless the project sets it: supply, cable, contacts, capacitor ESR) plus the resistors on the way. The capacitors are those that direct current reaches from the fuse without a switch or a regulator.

The pulse must stay below `pulse_share` of the nominal melting I²t, 0.38 by default: the Littelfuse guide gives 38 % for 1,000 pulses, 29 % for 10,000 and 22 % for 100,000. A fast fuse and a time-lag fuse of the same rating differ in their melting I²t, so the type needs no check of its own.

A barrel jack, a USB port and a battery count as plugged in live. Any other connector counts with `hot_plug = true` under `[connectors.REF]`, and `hot_plug = false` takes one out. The check says nothing about a fuse without a melting I²t in the part database, about motors and relays, about a fuse in front of an output that another board is plugged into, or about a supply that limits its current.

**Fix.** A time-lag (Slo-Blo) fuse whose I²t covers the inrush pulse with margin, a soft-start or inrush limiter in front of the bulk capacitance (`SEQ-6`), or an eFuse with a set inrush slew.

**References.** Fuseology "Selection Factors" 6 (pulses, surge, inrush and start-up currents) and "Pulses" with the I²t worked example; SLVA862A §1 (fuse blowup during inrush), §3.1 (inrush current control).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PIN-2"]`, or for one run with `--set PIN-2.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PIN-2.loop_ohms` | 0.2 Ω | the resistance of the supply, the cable, the contacts and the capacitors that the inrush goes through |
| `PIN-2.pulse_share` | 0.38 | the most of its melting I²t that one inrush may put through a fuse, as a fraction: 0.38 for 1,000 pulses, 0.22 for 100,000 |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-2` reports on it.

### `pin-2_fuse_inrush`

<div class="berc-sheet" markdown>
![The test schematic pin-2_fuse_inrush](../../assets/schematics/pin-2_fuse_inrush.svg#only-light){ width="2762" }
![The test schematic pin-2_fuse_inrush](../../assets/schematics/pin-2_fuse_inrush-dark.svg#only-dark){ width="2762" }
</div>

```text
  warning    PIN-2 #kp0     Plugging in J1 charges C1 (100 µF) from +12V_A (12 V) through F1 (0466001.NR): about 0.036 A²s over 200 mΩ, and the fuse melts at 0.0423 A²s and lasts for 38 % of that (estimate)
                            part F1
                            related: net +12V_A, net /VIN1, part C1, part J1
                            +12V_A highest voltage = 12 V (derived voltage from the net name)
                            capacitance behind F1 = 100 µF (derived nominal values of C1)
                            F1 melting I²t = 0.0423 A²s (datasheet LITTELFUSE-466 p. 1, nominal)
                            resistance of the inrush loop = 200 mΩ (assumed PIN-2.loop_ohms)
                            pulse_share = 0.38 (derived PIN-2 default)
                            fix: a time-lag fuse whose melting I²t covers the pulse, a soft start in front of the capacitors, or an eFuse with a controlled slew rate
                            input in1:1af266d576a4fca6
```

<!-- berc:generated-end -->

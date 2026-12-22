# `GND-4` Net crossing an isolation barrier

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-5 |

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The two sides of isolators, isolated transceivers and converters, optocouplers and photorelays, and the ground each IC sits on.

**What it catches.** A net that is on both sides of an isolation barrier: a power symbol or label of one side used on the other, typically `GND` on a pin of the isolated side, or a non-isolated rail feeding an isolated part.

**Why it matters.** One wrong power symbol bridges the barrier in copper: the isolation is gone, the isolated DC/DC is shorted across, and the first ground-potential difference in the field (or the hipot test) flows through signal traces. Netlist-wise it looks perfect, the isolated part is "connected to ground".

**Example.** On an isolated CAN design, a sensor on the isolated side is given the plain `GND` power symbol in place of the isolated ground: its supply and its bus lines now run between a part on the USB ground and the isolator's CAN side.

**How to check.** Two cases:

- An isolator, isolated transceiver or converter whose ground pins name its sides (`GND1` and `GND2`, `GND` and `GND_ISO` or `0V`) has both on one net.
- Each IC takes its nets for the ground its pins are on, and each side of a barrier part, where the two rows of the package are its two sides, for the ground of that side. A net taken for two grounds that a barrier keeps apart is the finding, with the ICs on each side.

An optocoupler, photorelay or isolated gate driver with one ground on both sides is not reported: those also serve as switches and level shifters on a single ground. An IC with pins on both grounds that nothing describes as isolated is left out.

**Fix.** Give each side its own ground and rail symbols (`GND_ISO`, `+5V0_ISO`) and recheck every pin of the isolated parts.

**References.** TI SLLA284G "Digital Isolator Design Guide", 4.3 "Creepage Distance" (page 11: no traces, vias or pads under the isolator on any layer); Wikipedia, Galvanic isolation.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only GND-4` reports on it.

### `gnd-4_net_across_barrier`

<div class="berc-sheet" markdown>
![The test schematic gnd-4_net_across_barrier](../../assets/schematics/gnd-4_net_across_barrier.svg#only-light){ width="1870" }
![The test schematic gnd-4_net_across_barrier](../../assets/schematics/gnd-4_net_across_barrier-dark.svg#only-dark){ width="1870" }
</div>

```text
  error      GND-4 #jpb     +5V_ISO, /SCL_ISO and /SDA_ISO cross an isolation barrier: U4 on GND and U1 and U5 on GND_ISO
                            net +5V_ISO, net /SCL_ISO, net /SDA_ISO, part U4
                            related: net GND, net GND_ISO, part U1, part U5
                            fix: the ground and rail symbols of its own side on every part, and signals across only through an isolator
  error      GND-4 #c9x     GND is the ground on both sides of U3: the net bridges the isolation barrier
                            net GND, part U3
                            fix: a ground net of its own for the isolated side (GND_ISO), on every part of that side
```

<!-- berc:generated-end -->

# `PAS-26` Wirewound resistor where its inductance matters

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-23, NET-24 |

**Missing:** RF nets.

**Data it needs:** graph, part classes, values, pin roles, signal following, passive roles, passive technology.

<!-- berc:facts-end -->

**Looks at.** Each resistor's role, the technology and winding of its order codes.

**What it catches.** Wirewound resistors (not of a non-inductive, Ayrton-Perry winding) as gate resistors, in snubbers, as fast current-sense or pulse resistors, or in RF and high-speed paths.

**Why it matters.** A wirewound resistor is a coil: its inductance rings with the circuit's capacitance, slows edges and overshoots a snubber it was meant to damp. Non-inductive windings cancel most of it (at the cost of half the maximum resistance value, Vishay NS and GN types); film and metal-strip parts have nanohenries.

**Example.** A 10 Ω 2 W wirewound in an RC snubber across a MOSFET: the snubber rings instead of damping.

**How to check.** For resistors in roles `GateResistor`, `Snubber`, `Shunt` with a fast signal, or on nets of a high-speed class, report wirewound technology without the non-inductive flag.

better_erc (`erc_checks/src/pas/pas_26.rs`) reports a resistor of which an order code is wirewound and not known as non-inductive, in series with a gate or base, in a snubber or in the damping across a rail, at the end or in series of a fast line, and as the shunt that a switching converter reads. The order codes of Vishay's RS and NS series tell the two windings apart; for others the `Technology` field says wirewound and the winding counts as inductive. Nets of an RF path are not judged by themselves.

**Fix.** A non-inductive wirewound, a metal-film or thick-film pulse-rated part, or a metal-strip shunt.

**References.** V-RSNS; V-GGN; V-PULSE12.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-26` reports on it.

### `pas-26_wirewound`

<div class="berc-sheet" markdown>
![The test schematic pas-26_wirewound](../../assets/schematics/pas-26_wirewound.svg#only-light){ width="2809" }
![The test schematic pas-26_wirewound](../../assets/schematics/pas-26_wirewound-dark.svg#only-dark){ width="2809" }
</div>

```text
  warning    PAS-26 #w8v    R1 is a wirewound resistor (RS02C10R00FS70) and the gate resistor of Q1: its winding is an inductance that rings with the gate's capacitance and slows the edges
                            part R1
                            related: part Q1
                            technology = wirewound (datasheet Vishay Dale data sheet: RS, NS wirewound resistors, industrial, precision power, silicone coated, axial lead, document 30204 (27 Apr 2026), p. 1-3)
                            fix: a metal film or thick film resistor made for pulses, or a non-inductive (Ayrton-Perry) winding
                            input in1:1d8e0bcbb7008c7f
  warning    PAS-26 #r3y    R2 is a wirewound resistor and the snubber of U2: its winding is an inductance that rings with the capacitor instead of damping the node
                            part R2
                            related: part U2
                            technology = wirewound (sch pas-26_wirewound.kicad_sch)
                            fix: a metal film or thick film resistor made for pulses, or a non-inductive (Ayrton-Perry) winding
                            input in1:dc796c50ac83d7e1
```

<!-- berc:generated-end -->

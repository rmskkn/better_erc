# `ETH-5` Unused pairs and centre taps without Bob Smith termination

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-5 |

**Missing:** jacks with magnetics inside and PoE taps.

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** RJ45 jacks wired to a discrete transformer: the jack contacts that are on no winding, the centre taps of the transformer (a tap named after its winding, such as `TXCT` beside `TX+` and `TX-`), and the resistors and capacitors from them to a ground.

**What it catches.** Cable-side centre taps and unused pairs (4/5 and 7/8 on 10/100) left open, on resistors that lead to no ground through a capacitor (the capacitor missing or not fitted), or terminated wrongly: returned to signal ground on a board that has a chassis ground, placed on the PHY side of the transformer, or through a capacitor rated below 2 kV (`min_capacitor_voltage`).

**Why it matters.** The Bob Smith network (75 Ω per tap or pair into one 1 nF capacitor to chassis) gives the cable's common-mode currents a defined path to the shield and damps the resonance of unused pairs; without it they radiate and pick up noise (Ott, common-mode cable radiation). Returned to signal ground it carries that noise into the logic and defeats the transformer's isolation; a capacitor below 2 kV fails the 1500 V isolation test. TI notes it does not apply to PoE designs, where the pairs carry power.

**Example.** A 10/100 board with discrete Pulse H1102 magnetics: RJ45 pins 4/5 and 7/8 open, cable-side taps unconnected. It passes bring-up and fails radiated emissions around 100 MHz.

**How to check.** The windings on the contacts of the jack are the cable side. Each unused contact and each cable-side centre tap should reach a chassis or earth ground through a resistor and a capacitor. The rating of the capacitor comes from the parts snapshot, else from its `Voltage` field or its value; a capacitor that states none is not judged. A port is left out when one of these pins goes to anything other than resistors, ferrites, ties and capacitors, as with power over Ethernet. Jacks with integrated magnetics are not checked, nor is a tap whose name does not say which winding it belongs to.

**Fix.** 75 Ω per tap and pair into a 1 nF 2 kV capacitor to chassis ground; keep chassis and circuit ground separate except at the defined tie.

**References.** SNLA079 §2.3 (Bob Smith: 75 Ω, 1000 pF, at least 2 kV; not for PoE), §2.4 (EMI, chassis ground); DP83867 §9.2.1.1 (Figure 9-2: 75 Ω, 1 nF 2 kV); Ott, *Electromagnetic Compatibility Engineering*.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ETH-5"]`, or for one run with `--set ETH-5.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ETH-5.min_capacitor_voltage` | 2000 V | least rated voltage of the capacitor between the cable side and the chassis |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ETH-5` reports on it.

### `eth-5_bob_smith`

<div class="berc-sheet" markdown>
![The test schematic eth-5_bob_smith](../../assets/schematics/eth-5_bob_smith.svg#only-light){ width="3098" }
![The test schematic eth-5_bob_smith](../../assets/schematics/eth-5_bob_smith-dark.svg#only-dark){ width="3098" }
</div>

```text
  suggestion ETH-5 #qfh     termination of J3.4 (4), J3.5 (5), J3.7 (7), J3.8 (8), T3.9 (RXCT) and T3.12 (TXCT) returns through C3 to GND, not to the chassis ground
                            net GND, part C3
                            related: pin J3.4, pin J3.5, pin J3.7, pin J3.8, pin T3.9, pin T3.12
                            fix: the capacitor to the chassis ground
  suggestion ETH-5 #cz2     C4 terminates the cable side of an Ethernet port and is rated 500 V, below 2 kV
                            part C4
                            rated voltage = 500 V (sch eth-5_bob_smith.kicad_sch)
                            least rated voltage = 2 kV (derived ETH-5 default)
                            fix: a 1 nF capacitor rated for 2 kV or more
  suggestion ETH-5 #grx     T4.7 (RDCT) is a centre tap on the side of the PHY and is terminated to CHASSIS through C5: the Bob Smith network belongs on the side of the cable
                            part C5, pin T4.7
                            related: net CHASSIS
                            fix: the network on the cable-side centre tap; the PHY-side tap as the PHY's datasheet shows
  suggestion ETH-5 #9qm     Ethernet jack J2 with magnetics T2: J2.4 (4), J2.5 (5), J2.7 (7), J2.8 (8), T2.9 (RXCT) and T2.12 (TXCT) left open, without a Bob Smith termination
                            part J2, pin J2.4, pin J2.5, pin J2.7, pin J2.8, pin T2.9, pin T2.12
                            related: part T2
                            fix: 75 Ω from each cable-side centre tap and each unused pair to one 1 nF 2 kV capacitor to the chassis ground
  suggestion ETH-5 #t3j     Ethernet jack J7 with magnetics T6: J7.4 (4), J7.5 (5), J7.7 (7), J7.8 (8), T6.9 (RXCT) and T6.12 (TXCT) on resistors that lead to no ground through a capacitor, so the Bob Smith termination is not complete
                            part J7, pin J7.4, pin J7.5, pin J7.7, pin J7.8, pin T6.9, pin T6.12
                            related: part T6
                            fix: 75 Ω from each cable-side centre tap and each unused pair to one 1 nF 2 kV capacitor to the chassis ground
```

<!-- berc:generated-end -->

# `PAS-17` Large MLCC across a battery or unfused high-energy input with standard termination

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, NET-23, NET-24, CFG-7 |

**Missing:** primary cells, inputs whose source limits its own current; a lithium pack counts only if BAT-1 sees no protection.

**Data it needs:** graph, part classes, values, rail voltages, signal following, passive technology.

<!-- berc:facts-end -->

**Looks at.** Ceramic capacitors from the nets that a lithium battery or a power input reaches with no fuse on the way; the case and the termination of every order code.

**What it catches.** MLCCs of 1206 and larger (1210, 1812, 2220 especially) connected directly across a battery or a high-energy input with no fuse between, built with standard terminations.

**Why it matters.** Board flexure (depaneling, screws, connectors, a dropped device) cracks large ceramics (TDK: a standard 3216 part cracks at about 4 mm of board flex, a soft-termination part takes twice that); a crack through the electrodes is a resistive short. On a source that can deliver tens of amps the cracked capacitor heats until it burns the board. Flexible (soft) terminations absorb the bend, fail-open designs and series-stacked capacitors turn the crack into an open or a half capacitor.

**Example.** A 22 µF 1210 X7R directly across a 2S lithium pack: a crack after a drop test smoulders.

**How to check.** For capacitors with role `BatteryDirect` or on an input with no fuse or current limit between it and the source, report case 1206 and up without a soft, flex or fail-open termination (series table, `termination`). Distance to the board edge, V-scores, screws and connectors is a layout check (`LAY`).

better_erc (`erc_checks/src/pas/pas_17.rs`) takes the lithium cells and packs that nothing protects, and the power inputs of at least 9 V (`min_input_voltage`) on a connector other than USB or Ethernet. It follows each through ferrites, inductors, diodes, jumpers, 0 Ω resistors and current shunts up to 100 mΩ (a chosen value: they limit nothing). A fuse ends the way, and so does a transistor, which may be the switch of a current limit. On those nets it reports the capacitors to ground of case 1206 and up (`min_length`, 3.2 mm) with an order code whose series is known to have standard terminations; soft, fail-open and series-stacked parts are right, and an order code of an unknown series says nothing. One finding for a source. Two capacitors in series between the net and ground are not reported. A supply that limits its own current is not known to the check: waive the finding there.

The defaults of `min_length` and `min_input_voltage` are chosen values: no source states them.

**Fix.** A soft or flexible termination (KEMET FT-CAP, TDK soft termination) or open-mode part, two capacitors in series, a fuse, smaller cases, and placement away from flex points.

**References.** TDK, *Flex Crack Countermeasures in MLCCs*, critical bending of size 3216: about 4 mm for a standard part, twice that with soft termination ([PDF](https://www.mouser.com/pdfdocs/TDK-FlexCrack-Countermeasures.pdf)); KEMET, *Technical Overview of Flex Mitigation Solutions*, flexible termination, open mode and floating electrode designs ([PDF](https://www.mouser.com/pdfdocs/TechnicalOverviewofFlexMitigationSolutions.pdf)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-17"]`, or for one run with `--set PAS-17.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-17.min_length` | 3.2 mm | the body length from which a bent board cracks a ceramic capacitor: 3.2 mm is case 1206 |
| `PAS-17.min_input_voltage` | 9 V | an input of at least this counts as a source that can burn a cracked capacitor; a battery always does |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-17` reports on it.

### `pas-17_stiff_capacitors`

<div class="berc-sheet" markdown>
![The test schematic pas-17_stiff_capacitors](../../assets/schematics/pas-17_stiff_capacitors.svg#only-light){ width="2306" }
![The test schematic pas-17_stiff_capacitors](../../assets/schematics/pas-17_stiff_capacitors-dark.svg#only-dark){ width="2306" }
</div>

```text
  warning    PAS-17 #j17    C1 (CL32B106KBJNNNE) is a large ceramic capacitor with stiff terminations on +BATT, with no fuse to the battery BT1: a bent board cracks it, the crack is a short, and the current of the battery heats it until it burns
                            part C1
                            related: net +BATT, part BT1
                            C1 termination = standard (datasheet Samsung Electro-Mechanics, Multilayer Ceramic Capacitors catalog (Dec 2025), p. 8)
                            fix: a capacitor with soft (flexible) terminations or a fail-open design, two in series, smaller cases in parallel, or a fuse at the source; and none of them near a board edge, a screw or a connector
                            input in1:d5ab695af86952f2
  warning    PAS-17 #65k    C12 (CL32B106KBJNNNE) is a large ceramic capacitor with stiff terminations on +12V_S, with no fuse to the input J3: a bent board cracks it, the crack is a short, and the current of the input heats it until it burns
                            part C12
                            related: net +12V_S, part J3
                            C12 termination = standard (datasheet Samsung Electro-Mechanics, Multilayer Ceramic Capacitors catalog (Dec 2025), p. 8)
                            fix: a capacitor with soft (flexible) terminations or a fail-open design, two in series, smaller cases in parallel, or a fuse at the source; and none of them near a board edge, a screw or a connector
                            input in1:33f5c543cb54d3d2
  warning    PAS-17 #zde    C5 (CL32B106KBJNNNE) and C6 (GRM32ER71H106KA12L) are large ceramic capacitors with stiff terminations on +24V and +24V_D, with no fuse to the input J1: a bent board cracks one, the crack is a short, and the current of the input heats it until it burns
                            part C5, part C6
                            related: net +24V, net +24V_D, part J1
                            C5 termination = standard (datasheet Samsung Electro-Mechanics, Multilayer Ceramic Capacitors catalog (Dec 2025), p. 8)
                            C6 termination = standard (datasheet Murata, Chip Multilayer Ceramic Capacitors for General Purpose catalog (Cat.No.C02E), 18 Jan 2021, p. 5)
                            fix: a capacitor with soft (flexible) terminations or a fail-open design, two in series, smaller cases in parallel, or a fuse at the source; and none of them near a board edge, a screw or a connector
                            input in1:9f60a421b0a3a427
```

PAS-17 also fires on the test schematics of other checks: `pas-16_ceramic_bulk`.

<!-- berc:generated-end -->

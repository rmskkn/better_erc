# `PAS-21` Capacitor across mains or an isolation barrier that is not safety rated

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, NET-23, NET-24, CFG-2 |

**Missing:** Y1 against Y2.

**Data it needs:** graph, part classes, values, rails, signal following, passive technology. **Folds in:** [`GND-6`](../gnd/gnd-6.md).

<!-- berc:facts-end -->

**Looks at.** Capacitors between nets of the class `Mains`, from such a net to earth or the chassis, and between the grounds of two isolated sides; the safety class of every order code.

**What it catches.** A capacitor between mains conductors (line to line, line to neutral) that is not X-class, or between a mains or hazardous side and protective earth or the touchable side of an isolation barrier that is not Y-class (Y1 for reinforced isolation, Y2 for basic).

**Why it matters.** IEC 60384-14 defines X capacitors to survive mains surges and fail safely (open, self-healing film), and Y capacitors to never fail short, because a shorted Y capacitor puts mains on the user. An ordinary MLCC or film capacitor of a high enough voltage rating is neither; a crack or breakdown is a short. Isolation ratings of the barrier as a whole are `GND-6`'s; whether a Y capacitor should be there is `GND-2`'s.

**Example.** A 4.7 nF 3 kV general-purpose MLCC across an isolated converter's barrier as the EMI capacitor: it passes the voltage rating and is not a Y capacitor.

**How to check.** For capacitors with role `MainsX` (both nets mains, by project or net class) or `BarrierY` (nets on two isolation sides, `GND`), report a missing or wrong safety class.

better_erc (`erc_checks/src/pas/pas_21.rs`) takes the mains nets from the net class `Mains` and the two sides of a barrier from the isolators, isolated converters, transformers and optocouplers between them. A capacitor across the mains needs an order code of class X or Y, the others one of class Y. Each order code is judged on its own, and the finding names those that fail. A code counts as not rated when the document of its series was read and names no safety class; a code of an unknown series says nothing. The severity is a warning for a barrier when no net is mains and `isolation_voltage` under `[intent]` is not set: such a barrier may be there against noise alone. A capacitor that states less than 1 kV (`min_barrier_voltage`) in its Value or Voltage field is left to `GND-5`, and whether class Y2 or Y1 is needed is not judged.

The default of `min_barrier_voltage` is a chosen value: no source states it.

**Fix.** An X2 film capacitor across the line, a Y1 or Y2 ceramic or film capacitor (film, single-disc ceramic or safety-certified MLCC families) across the barrier.

**References.** IEC 60384-14 (classes X1 to X3 and Y1 to Y4); Vishay, *Safety Capacitors: Film, Ceramic Single Disc, and MLCC Technologies*, document 45023, approvals and the 8 kV impulse of class Y1 (p. 2, [vishay.com](https://www.vishay.com/docs/45023/vishaysafetycapacitors.pdf)); KEMET F881 data sheet, class Y2, 5 kV surge pulses of the flammability test; Murata reference sheet GA342QR7GD221KW01, 2.5 kV impulse test of class Y3.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-21"]`, or for one run with `--set PAS-21.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-21.min_barrier_voltage` | 1000 V | a capacitor between two isolated grounds that states less than this is GND-5's: it does not belong there at all |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-21` reports on it.

### `pas-21_barrier_without_mains`

<div class="berc-sheet" markdown>
![The test schematic pas-21_barrier_without_mains](../../assets/schematics/pas-21_barrier_without_mains.svg#only-light){ width="1398" }
![The test schematic pas-21_barrier_without_mains](../../assets/schematics/pas-21_barrier_without_mains-dark.svg#only-dark){ width="1398" }
</div>

```text
  warning    PAS-21 #dbm    C1 (GRM31BR73A102KW01L) is across the barrier of U1, from GND to GND_ISO, and not of class Y: when it fails short, the barrier is gone; nothing states the voltage that the barrier must hold
                            part C1
                            related: net GND, net GND_ISO, part U1
                            C1 safety class = none (datasheet Murata, Chip Multilayer Ceramic Capacitors for General Purpose catalog (Cat.No.C02E), 18 Jan 2021, p. 5)
                            fix: a capacitor of class Y2, or Y1 for reinforced isolation, in a footprint with the creepage distance of its class
                            input in1:f71e5e3fb47f45ad
```

### `pas-21_unrated_safety_capacitors`

<div class="berc-sheet" markdown>
![The test schematic pas-21_unrated_safety_capacitors](../../assets/schematics/pas-21_unrated_safety_capacitors.svg#only-light){ width="2410" }
![The test schematic pas-21_unrated_safety_capacitors](../../assets/schematics/pas-21_unrated_safety_capacitors-dark.svg#only-dark){ width="2410" }
</div>

```text
  error      PAS-21 #ag5    C1 (GRM55DR72J104KW01L) is across the mains, from /AC_L to /AC_N, and not of class X: a surge can break an ordinary capacitor down, and a short across the mains burns
                            part C1
                            related: net /AC_L, net /AC_N
                            C1 safety class = none (datasheet Murata, Chip Multilayer Ceramic Capacitors for General Purpose catalog (Cat.No.C02E), 18 Jan 2021, p. 5)
                            fix: a capacitor of class X2, or X1 where the standard of the product asks for it
                            input in1:f71e5e3fb47f45ad
  error      PAS-21 #crt    C3 (GA355DR7GB103KY02L) is between /AC_L and Earth_Protective, mains and what can be touched, and not of class Y: when it fails short, mains is on what can be touched
                            part C3
                            related: net /AC_L, net Earth_Protective
                            C3 safety class = X2 (datasheet Murata, Chip Multilayer Ceramic Capacitors for General Purpose catalog (Cat.No.C02E), 18 Jan 2021, p. 9)
                            fix: a capacitor of class Y2, or Y1 for reinforced isolation, in a footprint with the creepage distance of its class
                            input in1:7da58beacaaf08b1
  error      PAS-21 #vsp    C5 (GRM31BR73A102KW01L) and C6 (GRM31BR73A471KW01L) are across the barrier of U1, from GND to GND_ISO, and not of class Y: when one fails short, the barrier is gone
                            part C5, part C6
                            related: net GND, net GND_ISO, part U1
                            C5 safety class = none (datasheet Murata, Chip Multilayer Ceramic Capacitors for General Purpose catalog (Cat.No.C02E), 18 Jan 2021, p. 5)
                            C6 safety class = none (datasheet Murata, Chip Multilayer Ceramic Capacitors for General Purpose catalog (Cat.No.C02E), 18 Jan 2021, p. 5)
                            fix: a capacitor of class Y2, or Y1 for reinforced isolation, in a footprint with the creepage distance of its class
                            input in1:db967e6a7e779da2
```

<!-- berc:generated-end -->

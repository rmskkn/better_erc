# `LVL-13` Level shifter output enable floating, or enabled before both of its rails are up

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-8 |

**Data it needs:** graph, part classes, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The output enable (`OE`, `~{OE}`) of every level translator with supply pins on two different nets, what drives or pulls it, and which converters and load switches make the two supplies. Buffers with one supply are [IO-12](../io/io-12.md).

**What it catches.** An output enable that nothing drives or pulls, or that only controller pins drive without a pull; both are left out when the part data says that the pin may stay open or is pulled inside the part. And an output enable tied or pulled to its active level while one of the supplies comes from a converter or load switch that stays off until a controller turns it on, unless the enable is held to that same late rail.

**Why it matters.** With OE floating the outputs are enabled or not by chance, and a floating OE draws extra supply current (SCEA044 §5). Enabled while one rail is still ramping, a translator can glitch its outputs or pass the other side's state as a wrong level. TI asks for OE pulled to GND and enabled only once VCCA and VCCB are stable (TXS0102 §8.3).

**Example.** Done right, a TXS0102's OE is on an MCU GPIO with a 10 kΩ pull-down, so the shifter is off through reset and while the MCU is halted. The same part with OE tied to VCCA would enable the instant 3.3 V is up, before the supply of its B side is selected.

**How to check.** The output enable needs a pull to the disabled level or a driver valid at reset. For one held active, follow both supplies back through their converters: a converter whose enable a controller commands makes its rail come up later. This half reports only parts with an entry in the part database, and not those whose signal pins the entry calls safe without a supply. Two rails that both come up by themselves, in an unknown order, are not reported.

**Fix.** Pull OE to its disabled level; drive it from a GPIO after both rails are up, or from the later rail's power-good.

**References.** TXS0102 §8.3; SCEA044 §5; SCEA043 §4.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LVL-13` reports on it.

### `lvl-13_output_enables`

<div class="berc-sheet" markdown>
![The test schematic lvl-13_output_enables](../../assets/schematics/lvl-13_output_enables.svg#only-light){ width="2118" }
![The test schematic lvl-13_output_enables](../../assets/schematics/lvl-13_output_enables-dark.svg#only-dark){ width="2118" }
</div>

```text
  warning    LVL-13 #7n1    output enable U4.6 (OE) is tied to +1V8, so the outputs are on before +3V3_SW is up: a controller turns on U9, which feeds it
                            net +3V3_SW, pin U4.6
                            related: net +1V8, part U9
                            +3V3_SW comes up = when U9 is enabled (derived enable of the converters that feed the rail)
                            fix: a pull to the level that turns the outputs off, and a controller pin or the later rail's power-good to turn them on
  warning    LVL-13 #411    output enable U11.14 (2~{OE}) floats: nothing drives or pulls it (estimate)
                            pin U11.14
                            open output enable = not allowed (assumed no pull inside the part is known)
                            fix: a pull to the level that turns the outputs off
  warning    LVL-13 #4z9    output enable U2.6 (OE) floats: nothing drives or pulls it
                            pin U2.6
                            open output enable = not allowed (partdb builtin:ti/txs0102.toml TXS0102)
                            fix: a pull to the level that turns the outputs off
  warning    LVL-13 #vce    output enable U3.6 (OE) floats until firmware sets U1.3 (PA4): it has no pull
                            pin U3.6
                            related: pin U1.3
                            open output enable = not allowed (partdb builtin:ti/txs0102.toml TXS0102)
                            fix: a pull to the level that turns the outputs off
```

<!-- berc:generated-end -->

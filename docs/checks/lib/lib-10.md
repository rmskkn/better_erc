# `LIB-10` Exposed pad connected wrongly

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, CFG-5 |

**Data it needs:** graph, rails, pin roles, part data, signal following. **Folds in:** [`WIRE-8`](../wire/wire-8.md).

<!-- berc:facts-end -->

**Looks at.** The exposed pad pin of parts whose part data says where the pad goes, and the net it is on.

**What it catches.** An exposed pad (`EP`, `PAD`, the pin numbered one above the package's count) left unconnected although the part needs it on ground or another net, or connected to ground although the datasheet asks to leave it floating or tie it to another supply.

**Why it matters.** On many QFN and PowerPAD parts the exposed pad is a real electrical connection: the only ground, or the power ground, or the substrate. Unconnected, the part does not work or works with ground through its bond wires only, and overheats because the pad is also the thermal path. The opposite fault hurts too: on parts whose pad is the negative supply or a separate substrate, a ground connection shorts that supply.

**Example.** The TPS62130 (3 A buck in a 16-pin VQFN) requires the exposed thermal pad to be connected to AGND, PGND and the ground plane, and to be soldered for heat and mechanical strength. A symbol without pin 17 leaves the pad floating on the board: the converter switches its 3 A with no proper ground return and runs hot. The other way round: the TMP117 precision temperature sensor asks not to solder its thermal pad at all on a rigid board, and if it is soldered, to leave it floating or on ground, never on another net.

**How to check.** The part data states a tie (ground, a supply, or another pin) or that the pad must stay open; without either the check is quiet. The pad is the pin with the datasheet's name for it, a pin named like an exposed pad (`EP`, `PAD`), or the one numbered above the count in the footprint's name. A pad that must be tied and is open or on another net is a finding; 0 Ω links and net ties count as connected. A pad that must stay open and is on a net is one too. An open pad with a no-connect flag is `WIRE-9`, a symbol without a pin for the pad `LIB-5`, a pad named as a ground on another net `WIRE-14`.

**Fix.** Give the symbol a pin for the pad (KLC S3.7 numbers it one above the pin count) and connect it as the datasheet says; add thermal vias where the datasheet asks (KLC F4.4).

**References.** TPS6213x datasheet (SLVSAG7F) §6 "Pin Configuration and Functions" ([ti.com/lit/ds/symlink/tps62130](https://www.ti.com/lit/ds/symlink/tps62130.pdf)); TMP117 datasheet (SNOSD82D) §10.1 "Layout Guidelines" ([ti.com/lit/ds/symlink/tmp117](https://www.ti.com/lit/ds/symlink/tmp117.pdf)); SLUA271 §3.4 (exposed pad PCB design), §4.4 ("the exposed die must be soldered to the PCB"); SLMA002 §2; KLC S3.7, F4.4.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-10` reports on it.

### `lib-10_exposed_pads`

<div class="berc-sheet" markdown>
![The test schematic lib-10_exposed_pads](../../assets/schematics/lib-10_exposed_pads.svg#only-light){ width="2747" }
![The test schematic lib-10_exposed_pads](../../assets/schematics/lib-10_exposed_pads-dark.svg#only-dark){ width="2747" }
</div>

```text
  error      LIB-10 #ya4    U2.17 (PPAD) is on /PAD_NET; the datasheet requires the exposed pad on ground
                            net /PAD_NET, part U2, pin U2.17
                            exposed pad = tied to ground (SLVSAR1E p. 3) (partdb builtin:ti/drv8833.toml DRV8833)
                            fix: connect the pad where the datasheet asks, and solder it
  error      LIB-10 #mmf    U5.29 (EP) is on GND; the datasheet asks to leave the exposed pad open
                            net GND, part U5, pin U5.29
                            exposed pad = left open (SNAS521H p. 5) (partdb builtin:ti/lmp90080.toml LMP9007x/LMP90080)
                            fix: take the pad off the net and put a no-connect flag on it
  error      LIB-10 #1rt    U1.17 (PPAD) is not connected; the datasheet requires the exposed pad on ground (also WIRE-8)
                            part U1, pin U1.17
                            exposed pad = tied to ground (SLVSAR1E p. 3) (partdb builtin:ti/drv8833.toml DRV8833)
                            fix: connect the pad where the datasheet asks, and solder it
```

<!-- berc:generated-end -->

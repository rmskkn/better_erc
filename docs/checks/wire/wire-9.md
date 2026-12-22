# `WIRE-9` No-connect flag on a pin that must be tied

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, TOOL-3 |

**Data it needs:** graph, schematic drawing, rails, pin roles, part data.

<!-- berc:facts-end -->

**Looks at.** No-connect flags on pins with nothing else on their net, and what the part data says of those pins.

**What it catches.** A no-connect flag on a pin that the datasheet requires to be connected: an unused CMOS input, a mode or test pin that must be tied to GND, a second supply pin, an exposed pad that is the ground connection.

**Why it matters.** The flag makes ERC quiet, so the open pin passes every automated check. An unused logic input floats and draws shoot-through current or oscillates; a TEST pin left open may enter a factory mode; an exposed pad that carries ground (many QFN regulators and RF parts) leaves the part with no ground or no heat path.

**Example.** A 74LVC2G08 using one gate, the other gate's inputs flagged no-connect: they float, the unused gate toggles with noise and adds milliamps of supply current. A DRV8833 with its exposed pad flagged: it is the ground and thermal pad, the part overheats at a fraction of its rating.

**How to check.** A flagged pin is a finding when the part data ties it to a net (ground pins, exposed pads), names it as the supply of other pins, or forbids to leave it open and the part has no pull inside. One finding per part and reason. A flagged pin that is connected all the same is `WIRE-7`; an open control input that another check reports (a mode pin, a chip select, a strap) is left to that check.

**Fix.** Tie unused inputs to GND or VCC (the datasheet's recommendation), tie mode pins as specified, solder the pad to ground.

**References.** SDYA009 §3 "Unused Inputs"; SCBA004 §1 (floating CMOS inputs), §5 (pull-up or pull-down resistors); the device datasheets (pin descriptions, "thermal pad" notes).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only WIRE-9` reports on it.

### `wire-9_flagged_required_pins`

<div class="berc-sheet" markdown>
![The test schematic wire-9_flagged_required_pins](../../assets/schematics/wire-9_flagged_required_pins.svg#only-light){ width="3033" }
![The test schematic wire-9_flagged_required_pins](../../assets/schematics/wire-9_flagged_required_pins-dark.svg#only-dark){ width="3033" }
</div>

```text
  error      WIRE-9 #wn0    U1.5 (2A) and U1.6 (2B) have a no-connect flag, but the datasheet does not allow the input open
                            part U1, pin U1.5, pin U1.6
                            U1.5 = must be connected (SCES198N table 6.1 p. 4, table 6.3 p. 5) (partdb builtin:ti/sn74lvc2g08.toml SN74LVC2G08)
                            U1.6 = must be connected (SCES198N table 6.1 p. 4, table 6.3 p. 5) (partdb builtin:ti/sn74lvc2g08.toml SN74LVC2G08)
                            fix: remove the flag and tie an unused input to ground or the supply
  error      WIRE-9 #mbg    U2.17 (PPAD) has a no-connect flag, but the datasheet requires a connection to ground
                            part U2, pin U2.17
                            U2.17 = must be connected (SLVSAR1E p. 3) (partdb builtin:ti/drv8833.toml DRV8833)
                            fix: remove the flag and connect the pin to ground
  error      WIRE-9 #k92    U3.8 (VCC) has a no-connect flag, but the part takes its supply there
                            part U3, pin U3.8
                            U3.8 = must be connected (SCES198N table 6.1 p. 4, table 6.3 p. 5) (partdb builtin:ti/sn74lvc2g08.toml SN74LVC2G08)
                            fix: remove the flag and connect the pin to its supply
  error      WIRE-9 #r33    U4.13 (GND) has a no-connect flag, but the datasheet requires a connection to ground
                            part U4, pin U4.13
                            U4.13 = must be connected (SLVSAR1E p. 3) (partdb builtin:ti/drv8833.toml DRV8833)
                            fix: remove the flag and connect the pin to ground
```

WIRE-9 also fires on the test schematics of other checks: `lib-10_exposed_pads`.

<!-- berc:generated-end -->

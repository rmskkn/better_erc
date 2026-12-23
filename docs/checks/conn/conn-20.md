# `CONN-20` Exposed metal with no ESD path

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | judgement, depends on CFG-2 |

**Missing:** parts without a frame pin; display bezels.

**Data it needs:** graph, part classes, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** Switches, encoders, potentiometers and joysticks with pins for their frame, shield or mounting tabs (`SH`, `MP`, `MountPin`, `CASE`, `FRAME`), and what those pins connect to.

**What it catches.** The metal frame of a button, a switch, a rotary encoder or a potentiometer that has no path to chassis or ground for an ESD strike. The shells of connectors are `CONN-16`'s.

**Why it matters.** A finger at 8 kV discharges into the first metal it reaches. With no path from that metal to ground the discharge jumps across to the closest trace or pin inside, past all the TVS diodes that sit on the connector lines. Shafts and frames are the classic hole in an otherwise protected product, because they are not "connectors" in the schematic.

**Example.** An EC11 rotary encoder on a plastic front panel, its metal shaft and bushing touchable, the frame pins left unconnected in the schematic: the IEC 61000-4-2 test on the knob resets the MCU through the encoder's A/B lines. Grounding the frame pins (or the bushing to the panel's chassis) gives the strike its path.

**How to check.** List the controls whose frame pins are all unconnected, or only joined to each other. A path through a resistor, a capacitor or a clamp to a ground or a supply counts, and so does a mounting hole or a connector on the net. A net that is only named `CHASSIS` or `FRAME` does not. Each finding is a candidate: whether a user can touch the metal is the designer's knowledge, and a frame isolated on purpose is a waiver. A part whose symbol has no pin for its frame is not seen.

**Fix.** Tie the frame or shell to chassis or ground, close to where the strike enters; for a shaft through an insulated panel, a grounded bushing or a plastic knob.

**References.** Ott chapter 15 (§15.5 preventing ESD entry, §15.7 ESD grounding); SLVA680 §1, §2.4 (grounding schemes for ESD); IEC 61000-4-2.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CONN-20` reports on it.

### `conn-20_floating_frames`

<div class="berc-sheet" markdown>
![The test schematic conn-20_floating_frames](../../assets/schematics/conn-20_floating_frames.svg#only-light){ width="2282" }
![The test schematic conn-20_floating_frames](../../assets/schematics/conn-20_floating_frames-dark.svg#only-dark){ width="2282" }
</div>

```text
  warning    CONN-20 #wzb   RV2: the frame at RV2.MP1 (MountPin1) and RV2.MP2 (MountPin2) has no path to ground: where a user can touch it, a discharge jumps to the contacts or the nearest trace
                            part RV2, pin RV2.MP1, pin RV2.MP2
                            fix: tie the frame to the ground or the chassis, close to the part
  warning    CONN-20 #jbk   SW1: the frame at SW1.SH (B) has no path to ground: where a user can touch it, a discharge jumps to the contacts or the nearest trace
                            part SW1, pin SW1.SH
                            fix: tie the frame to the ground or the chassis, close to the part
  warning    CONN-20 #d83   SW3: the frame at SW3.MP1 (MP1) and SW3.MP2 (MP2) has no path to ground: where a user can touch it, a discharge jumps to the contacts or the nearest trace
                            part SW3, pin SW3.MP1, pin SW3.MP2
                            fix: tie the frame to the ground or the chassis, close to the part
```

<!-- berc:generated-end -->

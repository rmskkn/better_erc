# `WIRE-18` Wire joining two different net names

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry): labels and power symbols on each wire.

**What it catches.** A wire, with the pins and labels on it, that carries two or more different net names: a `+12V` power symbol wired straight to a `+12V_F1` label, two local labels of different text on one wire, two power symbols of different rails.

**Why it matters.** A net has one name. The netlist keeps one of the names by the tool's priority rules and drops the rest. A reader who follows `+12V_F1` to its other end finds the fused rail, not knowing it is now the unfused one; a power symbol on the wrong wire shorts two rails with nothing on the sheet to show it but the two names.

**Example.** `+12V` from the input connector and `+12V_F1` after the fuse, with a wire drawn between them while the fuse was moved: the fuse is bypassed and the `+12V_F1` name is gone from the netlist.

**How to check.** On each sheet, the wires joined by their ends, junctions, pins and labels, and the local and global labels and power symbols on them. Two different texts on one such wire are reported once. A `PWR_FLAG` names no net and is left out. A hierarchical label is left out: it names the sheet's port, and a sheet used several times keeps one port name while each use names its net. One name used twice on a wire is fine. Names that differ only in case or separators are reported here as different texts; `WIRE-2` looks for such near names across the board.

`WIRE-5` (a power symbol and a label of the same text) and `WIRE-12` (one text in two scopes) are about one name in two roles; this check is about two names on one net.

**Fix.** Keep one name per net. Where two nets are meant to join, join them through a part: a net tie, a 0 ohm resistor or a ferrite bead.

**References.** KiCad "More than one name given to this bus or net" (`multiple_net_names`); Altium ERC "Nets with multiple names"; catalogue `WIRE-2`, `WIRE-5`, `WIRE-12`, `SHORT-1`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only WIRE-18` reports on it.

### `wire-18_two_names`

<div class="berc-sheet" markdown>
![The test schematic wire-18_two_names](../../assets/schematics/wire-18_two_names.svg#only-light){ width="1083" }
![The test schematic wire-18_two_names](../../assets/schematics/wire-18_two_names-dark.svg#only-dark){ width="1083" }
</div>

```text
  warning    WIRE-18 #p2e   one wire carries `+12V` and `+12V_F1`: the netlist keeps one name and drops the rest
                            sheet /, item label +12V_F1, item power +12V
                            fix: keep one name per net; where two nets are meant to join, join them through a part (a net tie, a 0 ohm resistor, a ferrite)
  warning    WIRE-18 #tz3   one wire carries `SIG_A` and `SIG_B`: the netlist keeps one name and drops the rest
                            sheet /, item label SIG_A, item label SIG_B
                            fix: keep one name per net; where two nets are meant to join, join them through a part (a net tie, a 0 ohm resistor, a ferrite)
```

WIRE-18 also fires on the test schematics of other checks: `draw-28_label_off_wire`, `draw-41_pin_lead`, `short-12_pair_halves_tied`, `wire-3_dangling_labels`.

<!-- berc:generated-end -->

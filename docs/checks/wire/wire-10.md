# `WIRE-10` Hidden power pins connected by name

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3 |

**Data it needs:** drawing geometry, fitted parts. **Folds in:** [`LIB-19`](../lib/lib-19.md).

<!-- berc:facts-end -->

**Looks at.** The schematic drawing: the hidden power input pins of fitted parts, and what is drawn at their connection points.

**What it catches.** Symbols with hidden power-input pins, which connect to the net of the same name without a wire on the sheet (KiCad joins them as if a power symbol were there).

**Why it matters.** The connection exists but is invisible: a reader cannot see which rail a part runs from, and the pin goes to whatever net has that name, which for an old 74-series symbol is `VCC` and `GND`. A 3.3 V design with a `+5V` rail and a `VCC` net from some other sheet gets the gate powered from the wrong rail, or from a net nobody drives.

**Example.** A 74HC14 from an old library with hidden `VCC`/`GND` pins in a design whose 3.3 V rail is `+3V3`: the pins join a `VCC` net that only exists through these hidden pins, with no source. The inverter is unpowered, and the schematic shows nothing.

**How to check.** For each pin of type power input that is marked hidden, look at its connection point on the sheet. With no wire, label, no-connect flag or visible pin there, it is connected by its name alone: the finding names the net it joined, and says so when only hidden pins are on that net. A hidden pin stacked under a visible one, or with a wire on it, is not reported; [`LIB-19`](../lib/lib-19.md) looks at what is stacked under what.

**Fix.** Use symbols with visible power pins, or place a separate power unit and wire it.

**References.** KiCad section "Hidden power pins" ("not recommended in new designs"); Altium ERC "Mismatched Hidden Pin Connections".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only WIRE-10` reports on it.

### `wire-10_hidden_power_pins`

<div class="berc-sheet" markdown>
![The test schematic wire-10_hidden_power_pins](../../assets/schematics/wire-10_hidden_power_pins.svg#only-light){ width="1357" }
![The test schematic wire-10_hidden_power_pins](../../assets/schematics/wire-10_hidden_power_pins-dark.svg#only-dark){ width="1357" }
</div>

```text
  warning    WIRE-10 #ysq   U1.5 (VCC) is a hidden power pin that joins VCC by its name alone: the sheet does not show which net feeds it (also LIB-19)
                            net VCC, part U1, pin U1.5
                            fix: use a symbol with visible power pins, or a separate power unit, and wire them on the sheet
  warning    WIRE-10 #wbt   U2.5 (VDD) is a hidden power pin that joins VDD by its name alone: only hidden pins are on that net, so nothing supplies it, and the sheet does not show it (also LIB-19)
                            net VDD, part U2, pin U2.5
                            fix: use a symbol with visible power pins, or a separate power unit, and wire them on the sheet
```

WIRE-10 also fires on the test schematics of other checks: `lib-15_no_power_pins`, `lib-19_hidden_pins`.

<!-- berc:generated-end -->

# `WIRE-5` Power symbol and a signal label with the same name

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3, NET-5 |

**Data it needs:** graph, part classes, schematic drawing, drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (power symbols, labels and the pins on their wires), what kind each part is.

**What it catches.** A net that carries both a power symbol and an ordinary label of the same text, so a signal someone named like a rail is in fact joined to the rail.

**Why it matters.** In KiCad a power symbol is a global label: every net that touches a `VBUS` power symbol is one net project-wide. A designer who labels a sense line `VBUS` (meaning "the VBUS measurement") has just tied the ADC pin to the 5 V rail, or worse, to 20 V after USB PD. The netlist shows one large net and nothing odd about it.

**Example.** `VBAT` as the label of the divider output into the ADC, next to the `VBAT` power symbol of the battery: the ADC pin sits on the battery, 4.2 V into a 3.3 V MCU; the divider resistors are now shorted at one end (`SHORT-1`).

**How to check.** Take each local or global label whose text is also a power symbol's and whose net is that symbol's net. Report it when its own wires carry no such symbol and reach a signal pin: a GPIO, or an output or bidirectional pin of a microcontroller, logic, memory, transceiver or translator part.

Left out, as names used on purpose:

- a name that states a voltage or a ground (`+3V3`, `GND`), which nobody gives to a signal;
- a label on the same wires as its power symbol;
- a label that reaches only passive, supply, enable or sense pins;
- a pin whose name or chosen function names the rail (`PA9` as `OTG_FS_VBUS` on `VBUS`);
- a hierarchical label, which names the sheet's port.

A label with a power symbol's name that is not on its net is `WIRE-12`.

**Fix.** Name the signal for what it is (`VBAT_SENSE`) and keep rail names for power symbols only.

**References.** KiCad sections "Power symbols" and "Net name assignment rules" (power symbols are global; global labels outrank power symbols when one net has both); catalogue `SHORT-1`, `WIRE-12`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only WIRE-5` reports on it.

### `wire-5_signal_named_like_rail`

<div class="berc-sheet" markdown>
![The test schematic wire-5_signal_named_like_rail](../../assets/schematics/wire-5_signal_named_like_rail.svg#only-light){ width="1342" }
![The test schematic wire-5_signal_named_like_rail](../../assets/schematics/wire-5_signal_named_like_rail-dark.svg#only-dark){ width="1342" }
</div>

```text
  error      WIRE-5 #jm7    the label `VBAT` at U1.3 (PA0) has the name of a power symbol: the signal is on the rail VBAT
                            net VBAT, pin U1.3, label VBAT
                            fix: name the signal for what it is (`VBAT_SENSE`) and keep the rail's name for power symbols
```

### `wire-5_stacked_pin`

```text
  error      WIRE-5 #k3r    the label `VIO` at U1.1 (PA3) and U1.2 (PA3) has the name of a power symbol: the signal is on the rail VIO
                            net VIO, pin U1.1, pin U1.2, label VIO
                            fix: name the signal for what it is (`VIO_SENSE`) and keep the rail's name for power symbols
```

<!-- berc:generated-end -->

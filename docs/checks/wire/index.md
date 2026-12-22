# WIRE checks

The `WIRE` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

Most of these checks are about how a schematic is drawn rather than what it does: labels, flags, sheet pins and buses. A netlist has already resolved all of that into nets, so several checks here read the schematic itself (`.kicad_sch`, through the s-expression reader `berc textconv` uses, `TOOL-3`) instead of the netlist.

References used throughout:

- **KiCad** · KiCad, *Schematic Editor* manual, 10.0. ERC checks are named below as the manual lists them in "List of ERC checks" (`#list-of-erc-checks`), with the key that `.kicad_pro` uses in brackets. [docs.kicad.org/10.0/en/eeschema/eeschema.html](https://docs.kicad.org/10.0/en/eeschema/eeschema.html)
- **KiCad ERC keys** · KiCad source, `eeschema/erc/erc_item.cpp` (branch 10.0): the rule keys and texts; some exist only from 10.0 on (`ground_pin_not_ground`, `isolated_pin_label`). [gitlab.com/kicad/code/kicad](https://gitlab.com/kicad/code/kicad/-/raw/10.0/eeschema/erc/erc_item.cpp)
- **Altium ERC** · Altium, *Validating Your Design Project* (Altium Designer documentation): the same checks under Altium's names. [altium.com/documentation/altium-designer/schematic/design-validation](https://www.altium.com/documentation/altium-designer/schematic/design-validation)
- **SDYA009** · TI, *Designing With Logic*, SDYA009C (1997). [ti.com/lit/pdf/sdya009](https://www.ti.com/lit/pdf/sdya009)
- **SCBA004** · TI, *Implications of Slow or Floating CMOS Inputs*, SCBA004E (1994, rev. 2021). [ti.com/lit/pdf/scba004](https://www.ti.com/lit/pdf/scba004)

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`WIRE-1` Net with a single pin (a label with no partner, a typo in one of two labels)](wire-1.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`WIRE-2` Net names that differ only in case, separator or suffix (`RESET_N` and `RESET_n`, `3V3` and `+3V3`): almost always one net meant](wire-2.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`WIRE-3` Label not attached to a wire or pin (dangling, offset by a grid step)](wire-3.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`WIRE-4` Hierarchical sheet pin without a matching label inside the sheet, or unconnected on the parent](wire-4.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`WIRE-5` Power symbol and a signal label with the same name: the signal is silently on the rail](wire-5.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`WIRE-6` Global label used on one sheet only, where a local label was meant (or the other end is misspelled)](wire-6.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`WIRE-7` No-connect flag on a pin that also has a wire](wire-7.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`WIRE-8` Unconnected pin without a no-connect flag: not decided, or forgotten ≈ TEST-1](wire-8.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`WIRE-9` No-connect flag on a pin the datasheet says must be tied (an unused input, a mode pin, an exposed pad)](wire-9.md) | error | <span class="berc-dot berc-planned">○</span> planned |
| [`WIRE-10` Hidden power pins on a symbol connected implicitly by name: the connection is not visible on the sheet](wire-10.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`WIRE-11` Unnamed (auto-named) net with many pins or crossing sheets: give it a name](wire-11.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`WIRE-12` Same label text in different scopes (a local and a global label, a sheet pin and a global label): joined in one tool, separate in another, and the designer assumes one of the two](wire-12.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`WIRE-13` Output pin whose net reaches no input (an output into nothing but passives or a test point)](wire-13.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`WIRE-14` Ground-named pin (GND, VSS, AGND, PGND) on a net that is not a ground](wire-14.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`WIRE-15` Four-way wire junction, or a label placed over several wires: the connection is ambiguous to a reader](wire-15.md) | suggestion | <span class="berc-dot berc-planned">○</span> planned |
| [`WIRE-16` Bus mismatch: a member net not in the bus it joins, bus widths that differ, indices out of range](wire-16.md) | error | <span class="berc-dot berc-planned">○</span> planned |
| [`WIRE-17` ERC or DRC rules silenced in the project file: list them in the report, they hide findings](wire-17.md) | suggestion | <span class="berc-dot berc-planned">○</span> planned |
| [`WIRE-18` Wire joining two different net names (`+12V` wired to `+12V_F1`): one name silently vanishes](wire-18.md) | warning | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->

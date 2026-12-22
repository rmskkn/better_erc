# `LIB-17` Symbol or footprint link out of date

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The schematic's embedded symbols, the libraries, footprint filters.

**What it catches.** A symbol in the schematic that is no longer the same as the symbol in its library (the library was fixed, the schematic still has the old copy), a footprint field pointing to a footprint that does not exist, or a footprint that the symbol's own footprint filter would not offer.

**Why it matters.** KiCad embeds a copy of each symbol in the schematic. When a library symbol is corrected (a pin type, a pin number, the `PF2-NRST` name of `LIB-7`), older schematics keep the wrong copy until someone updates them. A broken footprint link means the board was laid out with whatever footprint happened to be loaded, and the next update may swap it; a footprint outside the filter is a strong hint that the package does not match (`LIB-6`).

**Example.** An MCU symbol's pin name is corrected in the library from `PF2` to `PF2-NRST`; any board that placed the old symbol keeps `PF2` until its symbols are updated from the library. ERC reports "Symbol doesn't match copy in library" only when the library is installed on the reviewer's PC.

**How to check.** Compare the embedded symbol in the `.kicad_sch` with the library version, resolve each footprint link against the footprint libraries, and match the footprint name against the symbol's filter patterns. KiCad's ERC has all three ("Symbol doesn't match copy in library", "Footprint link issue", "Assigned footprint doesn't match footprint filters"); better_erc runs them in batch and in CI where the GUI does not.

**Fix.** Update symbols from the library (and review the changes), fix the footprint link, or widen the filter when the footprint is really right.

**References.** KiCad ERC "Miscellaneous ERC checks"; KLC S5.1 (default footprint links to a valid footprint), S5.2 (footprint filters).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

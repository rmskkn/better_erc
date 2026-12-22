# `MEM-11` EEPROM or flash write-protect pin floating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The write-protect pin of a memory by name, what is on its net, and part data: whether the pin may be left open and whether the part pulls it.

**What it catches.** The WP pin of an EEPROM, or of a memory other than an SPI flash (`MEM-4`), that must not be left open and is unconnected, or is wired to a GPIO with no pull to its intended default.

**Why it matters.** A floating WP reads as whatever leakage makes it: writes work on the bench and fail on some boards, or a "protected" calibration EEPROM gets overwritten by a firmware bug. Some parts pull WP to "write enabled" internally and may float; others do not, and the datasheet asks for a tie. The difference is per part, which is why the check needs part data, not just an open pin.

**Example.** A board ID EEPROM on an add-on card (24LC256 or CAT24C256 footprint, both sourced), with WP not connected. On the CAT24C256 WP has an on-chip pull-down and floating is harmless; the 24LC256 datasheet asks for WP to be tied to VSS or VCC, so the same layout is a gamble. The intent (read-only after production) is met only if WP is pulled high with a test-point to pull it low at programming.

**How to check.** Pins named WP or /WP on memory parts: no connection, or only a GPIO, counts as floating. Reported only for a part whose data says that the pin must not be left open; a part without data, or with a pull inside, is not reported. The GPIO case assumes that the pin is an input in reset, unless part data gives its reset state.

**Fix.** Tie WP to the intended default with a resistor (to VCC for protected, to GND for writable), add a pad or GPIO to override it at programming.

**References.** 24AA256/24LC256/24FC256 DS20001203W §2.4 (WP must be connected to VSS or VCC); CAT24C256 "Pin Description" (WP with on-chip pull-down) and "Hardware Write Protection" (floating or grounded WP has no impact).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MEM-11` reports on it.

### `mem-11_eeprom_write_protect`

<div class="berc-sheet" markdown>
![The test schematic mem-11_eeprom_write_protect](../../assets/schematics/mem-11_eeprom_write_protect.svg#only-light){ width="2520" }
![The test schematic mem-11_eeprom_write_protect](../../assets/schematics/mem-11_eeprom_write_protect-dark.svg#only-dark){ width="2520" }
</div>

```text
  warning    MEM-11 #drz    U2.7 (WP) floats: whether the memory takes writes is left to chance
                            part U2, pin U2.7
                            U2.7 = may not be left open (DS20001203 section 1.0 p. 3, open pin section 2.4 p. 7) (partdb builtin:microchip/24lc256.toml 24LC256)
                            fix: a resistor to the wanted default: to the supply for protected, to ground for writable
  warning    MEM-11 #2kh    U3.7 (WP) has no pull: only U1.18 (PA8) drives it, so it floats until firmware runs and the memory may take writes (estimate)
                            part U3, pin U3.7
                            related: pin U1.18
                            U3.7 = may not be left open (DS20001203 section 1.0 p. 3, open pin section 2.4 p. 7) (partdb builtin:microchip/24lc256.toml 24LC256)
                            U1.18 = not driven in reset (assumed a GPIO is an input from reset until firmware sets it)
                            fix: a resistor to the wanted default: to the supply for protected, to ground for writable
```

<!-- berc:generated-end -->

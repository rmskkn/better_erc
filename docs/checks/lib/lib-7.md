# `LIB-7` Pin name hides a shared special function

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-12, IMP-9 |

**Missing:** MCUs other than STM32 and RP2350.

**Data it needs:** graph, pin functions.

<!-- berc:facts-end -->

**Looks at.** The vendor's pin data of STM32 MCUs, and at each connected pin the symbol's pin name, the pin's alternate functions and the net's name.

**What it catches.** A pin whose name shows only one of the functions it has when the others are not optional alternate functions but are always there or there by default: a reset input, a boot strap, a debug pin after reset.

**Why it matters.** The schematic is what the reviewer reads. If the symbol says `PF2`, nobody suspects that pulling the pin low resets the MCU. The check `MUX-4` (shared functions in conflict) cannot work either if the name carries no hint and no pin data is loaded. This class of bug passes every review and shows up at bring-up as "the board resets itself" or "the hub never comes out of reset".

**Example.** An STM32G0B1's pin 10 is drawn as `PF2` and drives a USB hub's reset with a 10 kΩ pull-down; but on this package the pin is `PF2-NRST`, the MCU's reset. The pull-down holds the MCU in reset, and the board needs a rework: cut the trace and move the hub reset to another pin. A symbol that names the pin `PF2-NRST` shows the mistake in the schematic.

**How to check.** better_erc (`erc_checks/src/lib/lib_7.rs`) takes from the vendor's data (`NET-12`) the GPIOs that are the reset input, a BOOT0 pin that is read, SWDIO or SWCLK with the option bytes as delivered. A connected one is reported when neither the symbol's pin name, one of its alternate functions nor the net's name says so (`NRST`, `BOOT`, `SWD` or `TMS`, `SWCLK` or `TCK`). A net called `HUB_RESET` does not count: it names another part's reset. The pins of one MCU make one finding.

Unconnected pins, JTAG pins beside SWD, oscillator pins and a BOOT0 pin that is ignored as delivered are not reported.

**Fix.** Name the pin with all its fixed functions (`PF2-NRST`, `PA14-BOOT0`), or use KiCad alternate pin functions so the special one is visible.

**References.** KLC S4.1; KiCad 9 Schematic Editor manual, "Alternate pin functions" ([docs.kicad.org/9.0/en/eeschema](https://docs.kicad.org/9.0/en/eeschema/eeschema.html#alternate_pin_functions)).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-7` reports on it.

### `lib-7_hidden_reset_function`

<div class="berc-sheet" markdown>
![The test schematic lib-7_hidden_reset_function](../../assets/schematics/lib-7_hidden_reset_function.svg#only-light){ width="1901" }
![The test schematic lib-7_hidden_reset_function](../../assets/schematics/lib-7_hidden_reset_function-dark.svg#only-dark){ width="1901" }
</div>

```text
  warning    LIB-7 #417     U1.10 (PF2) is NRST and U1.35 (PA13) is SWDIO from reset on, which its symbol does not say
                            part U1, pin U1.10, pin U1.35
                            U1.10 at reset = NRST (vendor MCU pin data)
                            U1.35 at reset = SWDIO (vendor MCU pin data)
                            fix: name the symbol's pins PF2-NRST and PA13-SWDIO
  warning    LIB-7 #9z1     U2.61 (PB8) is BOOT0 from reset on, which its symbol does not say
                            part U2, pin U2.61
                            U2.61 at reset = BOOT0 (vendor MCU pin data)
                            fix: name the symbol's pins PB8-BOOT0
```

LIB-7 also fires on the test schematics of other checks: `boot-11_late_straps`, `boot-3_wrong_boot_level`, `boot-4_ignored_boot_pin`, `mux-4_reset_pin_as_gpio`, `mux-5_debug_pins_reused`.

<!-- berc:generated-end -->

# `DBG-14` No UART console reachable on a header or test points

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist (`NET-12` for pins named by port only |

**Data it needs:** graph, part classes.

<!-- berc:facts-end -->

**Looks at.** UART pins of the MCU (pin names, `NET-12`), connectors with their kind and pad pitch, and test points.

**What it catches.** A board whose MCU or SoC has no UART TX/RX pair reaching a header, connector or test points.

**Why it matters.** A console is the debug channel that works without a probe, in the field and on a production tester: boot logs, a shell, crash dumps. SoCs running Linux print their boot loader and kernel messages there; MCUs use it for logs when SWO or RTT is not available. Adding one later means a respin or wires on QFN pins.

**Example.** A Linux SoM carrier board without its debug UART on a header: when U-Boot stops before the network comes up, nothing at all is visible.

**How to check.** UART TX/RX pins of each programmable part (by name or alternate function) whose nets reach a connector or a pair of test points; none is a finding. A connector counts by the rule of [`berc probe-access`](../../probe-access.md): not a USB, HDMI, RJ45, card, FPC or coaxial one, and not one with a pad pitch below `min_connector_pitch`, read from the board file or the footprint name. A connector of unknown pitch counts.

**Fix.** Three pads or a 3-pin header (TX, RX, GND) at the IO level, ideally the pinout of a common USB-UART cable; on SoCs the UART the ROM and boot loader use.

**References.** AN4989 §7.2 (printf via UART); Linux kernel documentation, *Linux Serial Console* ([docs.kernel.org/admin-guide/serial-console.html](https://docs.kernel.org/admin-guide/serial-console.html)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DBG-14"]`, or for one run with `--set DBG-14.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DBG-14.min_connector_pitch` | 1.27 mm | the narrowest pad pitch of a connector that a probe or a soldered wire still goes to |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-14` reports on it.

### `dbg-14_fine_pitch_console`

<div class="berc-sheet" markdown>
![The test schematic dbg-14_fine_pitch_console](../../assets/schematics/dbg-14_fine_pitch_console.svg#only-light){ width="896" }
![The test schematic dbg-14_fine_pitch_console](../../assets/schematics/dbg-14_fine_pitch_console-dark.svg#only-dark){ width="896" }
</div>

```text
  suggestion DBG-14 #thg    no UART of U1 reaches a header or test points: no console for boot logs and a shell; no probe goes to J2 (0.5 mm pitch)
                            part U1
                            related: part J2
                            J2 pitch = 0.5 mm (sch dbg-14_fine_pitch_console.kicad_sch)
                            min_connector_pitch = 1.27 mm (derived DBG-14 default)
                            fix: three pads or a 3-pin header (TX, RX, GND) at the IO level, ideally a USB-UART cable's pinout
```

### `dbg-14_uart_console`

<div class="berc-sheet" markdown>
![The test schematic dbg-14_uart_console](../../assets/schematics/dbg-14_uart_console.svg#only-light){ width="899" }
![The test schematic dbg-14_uart_console](../../assets/schematics/dbg-14_uart_console-dark.svg#only-dark){ width="899" }
</div>

```text
  suggestion DBG-14 #7gh    no UART of U1 reaches a header or test points: no console for boot logs and a shell
                            part U1
                            fix: three pads or a 3-pin header (TX, RX, GND) at the IO level, ideally a USB-UART cable's pinout
```

DBG-14 also fires on the test schematics of other checks: `bom-4_placement`, `dbg-11_uart_spi_resistors`, `mux-1_swapped_signals`, `name-4_uart_names`, `ser-7_can_lines_crossed`, `ser-8_flow_control_not_crossed`, `wire-1_single_pin_nets`.

<!-- berc:generated-end -->

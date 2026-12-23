# `CONN-15` Debug header pinout against the standard it claims

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on CFG-2 |

**Data it needs:** graph, part classes, rails. **Folds in:** [`LIB-2`](../lib/lib-2.md).

<!-- berc:facts-end -->

**Looks at.** The nets of a connector that claims a debug standard, against that standard's pin table. A claim is the `Internals` name `swd-10`, `jtag-20` or `tc2030`, KiCad's `Conn_ARM_JTAG_SWD` and Tag-Connect TC2030 symbols, or a footprint of a standard's size (2×5 or 2×10 at 1.27 mm, 2×10 at 2.54 mm, TC2030) that carries SWDIO/TMS and SWCLK/TCK and otherwise only power and debug lines.

**What it catches.** A debug header (ARM 10-pin Cortex Debug, 20-pin Cortex Debug+ETM, legacy 20-pin IDC JTAG, Tag-Connect) whose pins do not match the standard pinout, or a custom pinout on a footprint that looks like a standard one.

**Why it matters.** The probe's cable assumes the standard: on the 10-pin Cortex Debug connector pin 1 is VCC (the probe's VTref), 2 SWDIO/TMS, 4 SWCLK/TCK, 6 SWO/TDO, 8 TDI, 10 nRESET, 3 and 5 ground, 7 the key and 9 GNDDetect; on the legacy 20-pin IDC, 1 is VCC, 3 TRST, 5 TDI, 7 TMS/SWDIO, 9 TCK/SWCLK, 11 RTCK, 13 TDO/SWO, 15 nRESET and every even pin from 4 to 20 ground. A pinout off by one row puts the probe's ground on a signal, or VTref on SWDIO; at best the probe sees "no target", at worst it drives a rail.

**Example.** A 2×3 header at 2.54 mm with a pinout of its own (1 SWDIO, 3 SWCLK, 5 RST, 6 +3V3, 2 and 4 GND) claims no standard and is not reported. The same signals in the same order on a 2×5 header at 1.27 mm are: a Cortex Debug cable fits it, and puts the probe's VTref on SWDIO.

**How to check.** Read what each pin carries: a rail, a ground, or a debug line by its net name (also behind one series part), else by the MCU's pin name. Report a pin that carries a supply, a ground or another line than the standard has there, and any other named signal on a ground pin. A missing line is `DBG-1` and `DBG-17`, a VTref pin that is on no rail `DBG-19`; the key, RTCK, DBGRQ, DBGACK, a net named VTREF and the trace pins of the 20-pin Cortex connector are not judged. A connector with its own pin roles under `[parts.REF.pins]` in the project file, or with another `Internals` name, is a declared custom pinout and is accepted.

**Fix.** The standard pinout of the probe you use; if a custom one is needed, a different connector type so no standard cable fits, and the pinout in silk.

**References.** Cortex-M Debug Connectors (10-pin, 20-pin and legacy pin tables); J-Link interface (20-pin JTAG and SWD pinouts); catalogue `LIB-2`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CONN-15` reports on it.

### `conn-15_debug_pinouts`

<div class="berc-sheet" markdown>
![The test schematic conn-15_debug_pinouts](../../assets/schematics/conn-15_debug_pinouts.svg#only-light){ width="2221" }
![The test schematic conn-15_debug_pinouts](../../assets/schematics/conn-15_debug_pinouts-dark.svg#only-dark){ width="2221" }
</div>

```text
  warning    CONN-15 #29p   debug header J11 looks like the ARM JTAG 20-pin connector but is wired differently: pin 7 is /JTCK, not TMS/SWDIO, pin 9 is /JTMS, not TCK/SWCLK; a standard probe cable connects the wrong lines
                            part J11
                            related: net /JTCK, net /JTMS, pin J11.7, pin J11.9
                            standard = ARM JTAG 20-pin (derived footprint Connector_PinHeader_2.54mm:PinHeader_2x10_P2.54mm_Vertical)
                            fix: the standard pinout; for a custom one, a connector no standard probe cable fits, and its pin roles under [parts.REF.pins] in the project file
  warning    CONN-15 #2bh   debug header J2 looks like the ARM Cortex Debug 10-pin connector but is wired differently: pin 1 is /SWDIO, not VTref, pin 2 is +3V3, not SWDIO/TMS, pin 3 is /SWCLK, not GND, pin 4 is GND, not SWCLK/TCK, pin 5 is /SWO, not GND, pin 6 is GND, not SWO/TDO, pin 10 is GND, not nRESET; a standard probe cable connects the wrong lines
                            part J2
                            related: net +3V3, net /SWCLK, net /SWDIO, net /SWO, net GND, pin J2.1, pin J2.2, pin J2.3, pin J2.4, pin J2.5, pin J2.6, pin J2.10
                            standard = ARM Cortex Debug 10-pin (derived footprint Connector_PinHeader_1.27mm:PinHeader_2x05_P1.27mm_Vertical_SMD)
                            fix: the standard pinout; for a custom one, a connector no standard probe cable fits, and its pin roles under [parts.REF.pins] in the project file
  warning    CONN-15 #cwp   debug header J3 looks like the ARM Cortex Debug 10-pin connector but is wired differently: pin 6 is /NRST, not SWO/TDO, pin 10 is /SWO, not nRESET; a standard probe cable connects the wrong lines
                            part J3
                            related: net /NRST, net /SWO, pin J3.6, pin J3.10
                            standard = ARM Cortex Debug 10-pin (derived symbol Conn_ARM_JTAG_SWD_10)
                            fix: the standard pinout; for a custom one, a connector no standard probe cable fits, and its pin roles under [parts.REF.pins] in the project file
  warning    CONN-15 #665   debug header J4 looks like the Tag-Connect TC2030 (SWD) connector but is wired differently: pin 1 is /SWDIO, not VCC, pin 2 is +3V3, not SWDIO/TMS, pin 3 is /SWCLK, not nRESET, pin 4 is GND, not SWCLK/TCK, pin 5 is /NRST, not GND; a standard probe cable connects the wrong lines
                            part J4
                            related: net +3V3, net /NRST, net /SWCLK, net /SWDIO, net GND, pin J4.1, pin J4.2, pin J4.3, pin J4.4, pin J4.5
                            standard = Tag-Connect TC2030 (SWD) (derived footprint Connector:Tag-Connect_TC2030-IDC-NL_2x03_P1.27mm_Vertical)
                            fix: the standard pinout; for a custom one, a connector no standard probe cable fits, and its pin roles under [parts.REF.pins] in the project file
  warning    CONN-15 #wps   debug header J8 looks like the ARM JTAG 20-pin connector but is wired differently: pin 3 is GND, not nTRST, pin 5 is GND, not TDI, pin 7 is GND, not TMS/SWDIO, pin 8 is /SWDIO, not GND, pin 9 is GND, not TCK/SWCLK, pin 10 is /SWCLK, not GND, pin 13 is GND, not TDO/SWO, pin 14 is /SWO, not GND, pin 15 is GND, not nSRST, pin 16 is /NRST, not GND; a standard probe cable connects the wrong lines
                            part J8
                            related: net /NRST, net /SWCLK, net /SWDIO, net /SWO, net GND, pin J8.3, pin J8.5, pin J8.7, pin J8.8, pin J8.9, pin J8.10, pin J8.13, pin J8.14, pin J8.15, pin J8.16
                            standard = ARM JTAG 20-pin (derived footprint Connector_PinHeader_2.54mm:PinHeader_2x10_P2.54mm_Vertical)
                            fix: the standard pinout; for a custom one, a connector no standard probe cable fits, and its pin roles under [parts.REF.pins] in the project file
```

<!-- berc:generated-end -->

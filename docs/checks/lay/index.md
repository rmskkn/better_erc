# LAY checks

The `LAY` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **KiCad PCB** · KiCad 9 PCB Editor manual: forward annotation, design rules checking, rule areas, zones, board stackup, fabrication outputs. [docs.kicad.org/9.0/en/pcbnew](https://docs.kicad.org/9.0/en/pcbnew/pcbnew.html)
- **KLC** · KiCad Library Conventions, rules F5.1 (silkscreen) and F5.3 (courtyard). Read from the source repository (klc.kicad.org sits behind a bot check). [gitlab.com/kicad/libraries/klc](https://gitlab.com/kicad/libraries/klc)
- **JLCPCB capabilities** · a typical low-cost fab's published limits: edge clearances, V-cut, silkscreen, panel rails and fiducials (fetched 22 Oct 2026). [jlcpcb.com/capabilities/pcb-capabilities](https://jlcpcb.com/capabilities/pcb-capabilities)
- **SLUA271** · TI, *QFN and SON PCB Attachment*, Rev. C (2023): land patterns, stencil design for exposed pads. [ti.com/lit/an/slua271](https://www.ti.com/lit/an/slua271/slua271.pdf)
- **MT-101** · Analog Devices, *Decoupling Techniques*, tutorial MT-101 (fetched through a headless browser, analog.com refuses plain HTTP clients). [analog.com/.../MT-101.pdf](https://www.analog.com/media/en/training-seminars/tutorials/MT-101.pdf)
- **AN2867** · ST, *Guidelines for oscillator design on STM8AF/AL/S and STM32 MCUs/MPUs*, Rev. 24 (February 2026), fetched through a headless browser. [st.com AN2867](https://www.st.com/resource/en/application_note/an2867-guidelines-for-oscillator-design-on-stm8afals-and-stm32-mcusmpus-stmicroelectronics.pdf)
- **ESP32 HW guide** · Espressif, *ESP32 Hardware Design Guidelines*, "PCB Layout Design". [docs.espressif.com/.../pcb-layout-design.html](https://docs.espressif.com/projects/esp-hardware-design-guidelines/en/latest/esp32/pcb-layout-design.html)
- **IPC-2221B** · IPC, *Generic Standard on Printed Board Design*: conductor spacing by voltage, conductor sizing. **IPC-2152** · IPC, *Standard for Determining Current Carrying Capacity in Printed Board Design*. **IPC-D-356A** · IPC, *Bare Substrate Electrical Test Data Format*. **IEC 62368-1** · *Audio/video, information and communication technology equipment, Part 1: Safety requirements* (creepage and clearance for insulation). By title.
- **Ott** · Henry W. Ott, *Electromagnetic Compatibility Engineering* (Wiley, 2009), chapter 11 (digital circuit power distribution) and chapter 16 (PCB layout and stackup).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`LAY-1` Schematic and layout match](lay-1.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-2` Parts in component areas, test points in designated areas, nothing in forbidden areas](lay-2.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LAY-3` Auto courtyard check and fix](lay-3.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LAY-4` Check stackup](lay-4.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-5` Stitching vias](lay-5.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-6` Polarized part or IC without a pin-1 / polarity mark on the silk](lay-6.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-7` Test points without their net name on the silk](lay-7.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`LAY-8` No fiducials (three global, local ones at fine-pitch parts) on a machine-assembled board](lay-8.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LAY-9` No tooling holes or panel rails planned](lay-9.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-10` Large pads (exposed pads, screw pads, big THT) with a full paste aperture: window-pane it](lay-10.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`LAY-11` Small parts (0402 and under) packed too closely for hand assembly where hand assembly is planned](lay-11.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-12` Big THT pads or connector pins into a plane without thermal relief: hard to solder](lay-12.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-13` Track barely touching a via or pad it should connect to (DRC passes, the connection is a sliver)](lay-13.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-14` Creepage and clearance below the requirement across high voltage and isolation barriers](lay-14.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-15` Mounting holes without a decision (grounded, chassis, or isolated with a keepout), or without clearance for the screw head and washer](lay-15.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-16` Trace width below the current it carries (per net current, from the project data)](lay-16.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-17` Decoupling capacitor far from the pin it serves](lay-17.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-18` No keepout under the antenna or around the crystal](lay-18.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-19` Assembly drawing without the marking codes of parts that are hard to tell apart](lay-19.md) | suggestion | <span class="berc-dot berc-planned">○</span> planned |
| [`LAY-20` Pin-1 orientation differs between connectors of one type on the board](lay-20.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`LAY-21` Silk without revision, date code or a blank for serial and assembly revision](lay-21.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-22` Copper or parts too close to the board edge or a V-score line (copper under 0.5 mm, parts under 3 mm)](lay-22.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-23` Silk over pads or vias, text too small for the fab, bottom text not mirrored](lay-23.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-24` Fab notes without the stackup, controlled-impedance nets and targets, or an IPC-356 netlist (catches inverted inner layers)](lay-24.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-25` Hot parts next to oscillators, references, ADCs or temperature sensors](lay-25.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |

<!-- berc:checks-end -->

# DRV checks

The `DRV` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

Most checks here need two facts the netlist does not carry: the transistor's type and ratings (N or P channel, VGS(th), VGS(max), RDS(on) and the gate voltage it is specified at), and the voltage that drives it. The first comes from the MPN or the library, the second from the power structure and the pin model.

References used throughout:

- **SLUA618** · TI (L. Balogh), *Fundamentals of MOSFET and IGBT Gate Driver Circuits*, SLUA618A (2017, rev. 2018). [ti.com/lit/an/slua618a](https://www.ti.com/lit/an/slua618a/slua618a.pdf)
- **SLUA887** · TI, *Bootstrap Circuitry Selection for Half-Bridge Configurations*, SLUA887A (2018, rev. 2023). [ti.com/lit/an/slua887](https://www.ti.com/lit/an/slua887/slua887.pdf)
- **AN11158** · Nexperia, *Understanding power MOSFET data sheet parameters*, Rev. 7.0 (2025; fetched through a headless browser). [assets.nexperia.com/documents/application-note/AN11158.pdf](https://assets.nexperia.com/documents/application-note/AN11158.pdf)
- **AN11160** · Nexperia, *Designing RC snubbers*, Rev. 3.1 (2024; fetched through a headless browser). [assets.nexperia.com/documents/application-note/AN11160.pdf](https://assets.nexperia.com/documents/application-note/AN11160.pdf)
- **Toshiba gate drive** · Toshiba, *MOSFET Gate Drive Circuit*, application note (2018; fetched through a headless browser). [toshiba.semicon-storage.com](https://toshiba.semicon-storage.com/info/docget.jsp?did=59460)
- **AN2007-04** · Infineon, *How to calculate and minimize the dead time requirement for IGBTs properly*, AN2007-04 V1.0 (2007; Mouser's copy of the English edition). [mouser.com/pdfDocs](https://www.mouser.com/pdfDocs/Infineon-Deadtime_calculation_for_IGBT_modules-ApplicationNotes-v01_00-EN.pdf)
- **SLVAE57** · TI, *Basics of Ideal Diodes*, SLVAE57B (2021). [ti.com/lit/an/slvae57](https://www.ti.com/lit/an/slvae57/slvae57.pdf)
- **SLVA716** · TI, *Integrated Load Switches Versus Discrete MOSFETs*, SLVA716A (2015, rev. 2019). [ti.com/lit/an/slva716](https://www.ti.com/lit/an/slva716/slva716.pdf)
- **SLVA139** · TI, *Reverse Current/Battery Protection Circuits*, SLVA139 (2003). [ti.com/lit/an/slva139](https://www.ti.com/lit/an/slva139/slva139.pdf)
- **AN10909** · Nexperia, *Low VCEsat transistors in medium power load switch applications*, Rev. 2 (2013; fetched through a headless browser). [assets.nexperia.com/documents/application-note/AN10909.pdf](https://assets.nexperia.com/documents/application-note/AN10909.pdf)
- **SN6501** · TI, *SN6501 Transformer Driver for Isolated Power Supplies*, SLLSEA0I (2012, rev. 2021). [ti.com/lit/ds/symlink/sn6501.pdf](https://www.ti.com/lit/ds/symlink/sn6501.pdf)
- **TE coil suppression** · TE Connectivity, *Relay Coil Suppression with DC Relays* (application note, web page; fetched through a headless browser). [te.com](https://www.te.com/en/products/relays-and-contactors/electromechanical-relays/intersection/relay-coil-suppression-dc-relays.html)
- **Wikipedia** · *Flyback diode*, *Snubber*, *H-bridge*, *Flyback converter*, *LED circuit*: readable overviews. [en.wikipedia.org/wiki/Flyback_diode](https://en.wikipedia.org/wiki/Flyback_diode)
- **AoE3** · Horowitz & Hill, *The Art of Electronics*, 3rd ed. (Cambridge, 2015), chapter 2 (bipolar transistors), chapter 3 (field-effect transistors).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`DRV-1` MOSFET gate threshold vs driving level](drv-1.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-2` High side MOSFETs driven incorrectly](drv-2.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-3` PWM from MCU or SoC pins driving transistors directly: suggest a driver to protect the pin](drv-3.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`DRV-4` Several gates on one driver: check charge pump capacity](drv-4.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`DRV-5` MOSFET as inverter: gate resistor to stop Cgd pulling the output below ground](drv-5.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`DRV-6` Q-Q chain not back to back, e.g. pogo-pin VBUS protection; double check thresholds](drv-6.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-7` No snubbers on half bridge output](drv-7.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`DRV-8` Flyback without feedback and no resistive or zener load on output](drv-8.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`DRV-9` Relays without flyback diode](drv-9.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-10` Gate drive beyond Vgs(max): a high-side PMOS on a 24 V rail with its gate pulled to ground sees −24 V on a ±20 V gate](drv-10.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-11` MOSFET body diode conducting in the off state: source and drain swapped, or a load switch oriented so the load is fed through the diode](drv-11.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-12` BJT base driven from a logic pin without a base resistor](drv-12.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-13` Low-side switch under a load whose signals are ground-referenced elsewhere: the load's ground floats when off](drv-13.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`DRV-14` Inductive load (solenoid, motor, coil, transformer) switched without a freewheel diode, TVS or snubber ≈ DRV-9](drv-14.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`DRV-15` Half bridge driven by one signal and its inverter with no dead time: both transistors on during the edge](drv-15.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`DRV-16` Gate driver bootstrap diode or capacitor missing](drv-16.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-17` LED driven from a GPIO or a rail without a series resistor or current limit](drv-17.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-18` LED forward voltage above its rail (a white or blue LED on 1.8 V, two in series on 3.3 V): never lights](drv-18.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-19` No gate resistor between a gate driver and a MOSFET: ringing and EMI](drv-19.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DRV-20` Rds(on) only specified at a gate voltage above the drive available (a 10 V-rated FET driven at 3.3 V) ≈ DRV-1](drv-20.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`DRV-21` MOSFET gate held near its threshold in a steady state (a divider or a weak pull-down behind a switch): neither off nor on, it leaks into the strap or enable it drives](drv-21.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |

<!-- berc:checks-end -->

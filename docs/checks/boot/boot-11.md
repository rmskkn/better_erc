# `BOOT-11` Strapping pin that settles only after the reset releases

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-12, CFG-5 |

**Missing:** straps of parts other than STM32 BOOT0, bipolar transistors, slow supply ramps, an IC on the strap's net.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, pin functions, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The BOOT0 pins of STM32 MCUs (vendor pin data) and the capacitors and resistors on their nets, or on the gate of a MOSFET that ties the pin to a rail or ground. The end of the power-on reset comes from the part data, as `reset_delay`, and from the capacitor at the reset pin. An MCU without that figure is not judged.

**What it catches.** A strap that has not reached its level when the chip reads it. A capacitor starts at 0 V, so its other end starts at the rail or ground the capacitor leads to, and its resistor takes a few time constants to move it from there. If the reset ends first, the chip reads the starting level. The capacitor may sit on the strap itself, or on the gate of a transistor that pulls the strap.

**Why it matters.** The schematic shows the right pull and the right level, and a meter confirms both. The chip still starts its ROM bootloader at each power-on, and starts normally after a press of the reset button, when the strap has long settled. An STM32G4 leaves its power-on reset 250 µs after the supply is up; 10 kΩ with 100 nF needs about 1.2 ms to fall to a low level.

**Example.** A button pulls the gate of a P-channel MOSFET low, and the MOSFET pulls BOOT0 high. The gate has a 10 kΩ pull-up and a 100 nF debounce capacitor to ground. At power-on the capacitor holds the gate at 0 V, so the MOSFET is on and BOOT0 is high for the first milliseconds, as if the button were pressed. With the capacitor to the rail instead, the gate starts high and the MOSFET stays off.

**How to check.** The rails are taken to rise at once. The capacitors on the net divide the supply and give the starting voltage, the resistors give the voltage it settles at and the time constant.

- The end of the reset is the shortest delay the datasheet gives. A capacitor to ground at the reset pin adds the time that the pull-up inside the chip, at its highest value, and an external one need to charge it to the pin's high level. Where a supervisor or a transistor may hold the reset, nothing is reported. The 100 nF that ST recommends at NRST add several milliseconds, which most straps settle in.
- A strap reads high from `high_share` (70 %) of its supply and low up to `low_share` (30 %). These are the input levels of the STM32 (DS12110, Table 50). A finding needs one level at the end of the reset and the other after it.
- A MOSFET counts as on above the highest VGS(th) of the part data and as off below the lowest. Between the two nothing is reported.
- Buttons are taken as open and connectors as unplugged. A network with a diode, a driving output or a part with no value is not judged.
- BOOT0 of a chip that ignores the pin as delivered (STM32G0) is judged only when a MOSFET sets it. The finding then holds once the option bytes let the chip read the pin.

A supply that rises slowly gives the strap more time, so measure the strap and the supply at power-on before a respin.

**Fix.** Connect the capacitor to the rail or ground at which the net rests, so that it starts there. Otherwise make the time constant much shorter than the reset delay, or hold the reset longer than the strap needs.

**References.** DS12589 table 19 (tRSTTEMPO) and table 57 (NRST pull-up and levels); DS12992 tables 23 and 56; AO3401A data sheet p. 2 (VGS(th)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BOOT-11"]`, or for one run with `--set BOOT-11.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BOOT-11.high_share` | 0.7 | share of the pin's supply from which a strap reads high |
| `BOOT-11.low_share` | 0.3 | share of the pin's supply up to which a strap reads low |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOOT-11` reports on it.

### `boot-11_late_straps`

<div class="berc-sheet" markdown>
![The test schematic boot-11_late_straps](../../assets/schematics/boot-11_late_straps.svg#only-light){ width="2639" }
![The test schematic boot-11_late_straps](../../assets/schematics/boot-11_late_straps-dark.svg#only-dark){ width="2639" }
</div>

```text
  warning    BOOT-11 #ekq   U1.45 PB8-BOOT0 is still high when the chip leaves its power-on reset, 250 µs after the supply is up: C1 holds it for 1.2 ms
                            pin U1.45
                            related: part C1, part R1
                            U1.45 PB8-BOOT0 at reset = BOOT0, read with the option bytes as delivered (vendor MCU pin data)
                            power-on reset = 250 µs (DS12589 table 19 p. 72, tRSTTEMPO) (partdb builtin:st/stm32g431.toml STM32G431)
                            C1 = 100 nF (sch boot-11_late_straps.kicad_sch)
                            R1 = 10 kΩ (sch boot-11_late_straps.kicad_sch)
                            fix: the capacitor to the rail or ground that the net rests at, so that it starts there, or a time constant well below the reset delay
                            input in1:8b885c8ac74fe80b
  warning    BOOT-11 #4g2   U4.45 PB8-BOOT0 is still low when the chip leaves its power-on reset, 250 µs after the supply is up: C4 holds it for 1.2 ms
                            pin U4.45
                            related: part C4, part R4
                            U4.45 PB8-BOOT0 at reset = BOOT0, read with the option bytes as delivered (vendor MCU pin data)
                            power-on reset = 250 µs (DS12589 table 19 p. 72, tRSTTEMPO) (partdb builtin:st/stm32g431.toml STM32G431)
                            C4 = 100 nF (sch boot-11_late_straps.kicad_sch)
                            R4 = 10 kΩ (sch boot-11_late_straps.kicad_sch)
                            fix: the capacitor to the rail or ground that the net rests at, so that it starts there, or a time constant well below the reset delay
                            input in1:6f01270dda37fcf3
  warning    BOOT-11 #g6w   U5.45 PB8-BOOT0 is still high when the chip leaves its power-on reset, 250 µs after the supply is up: C5 delays the gate of Q1, which turns off only after 1.9 ms
                            pin U5.45
                            related: part C5, part Q1, part R5
                            U5.45 PB8-BOOT0 at reset = BOOT0, read with the option bytes as delivered (vendor MCU pin data)
                            power-on reset = 250 µs (DS12589 table 19 p. 72, tRSTTEMPO) (partdb builtin:st/stm32g431.toml STM32G431)
                            C5 = 100 nF (sch boot-11_late_straps.kicad_sch)
                            R5 = 10 kΩ (sch boot-11_late_straps.kicad_sch)
                            Q1 VGS(th) min = 500 mV (AO3401A p. 2) (partdb builtin:aos/ao3401a.toml AO3401A)
                            fix: the capacitor to the rail or ground that the net rests at, so that it starts there, or a time constant well below the reset delay
                            input in1:a44a401cbfabee4f
  warning    BOOT-11 #tba   U7.25 PA14-BOOT0 is still high when the chip leaves its power-on reset, 250 µs after the supply is up, once its option bytes let it read the pin: C7 delays the gate of Q3, which turns off only after 1.9 ms
                            pin U7.25
                            related: part C7, part Q3, part R11
                            U7.25 PA14-BOOT0 at reset = BOOT0, read once an option byte says so (vendor MCU pin data)
                            power-on reset = 250 µs (DS12992 table 23 p. 47, tRSTTEMPO) (partdb builtin:st/stm32g031.toml STM32G031)
                            C7 = 100 nF (sch boot-11_late_straps.kicad_sch)
                            R11 = 10 kΩ (sch boot-11_late_straps.kicad_sch)
                            Q3 VGS(th) min = 500 mV (AO3401A p. 2) (partdb builtin:aos/ao3401a.toml AO3401A)
                            fix: the capacitor to the rail or ground that the net rests at, so that it starts there, or a time constant well below the reset delay
                            input in1:e3e3593c19218993
```

<!-- berc:generated-end -->

# The check catalogue

This page lists every check better_erc has or plans, by category: one line per check with its ID, severity and title. Use it to see what better_erc looks for, or to find the check behind an ID in a report. Each line links to the check's own page, which explains what it catches, why it matters, an example, the fix and references.

## How to read a line

A line looks like this:

- <a class="berc-done"></a>⚠️ `I2C-9` Pull-up value outside the recommended range (2.2k-10k): too strong for the sink current (3 mA, 20 mA in Fm+), too weak for the edges ≈ I2C-8 · impl: easy (NET-4, IMP-6) · 📖

Read it from left to right:

1. **Status.** The line's bullet tells how far better_erc implements the check. A check counts as done only when a test schematic proves it, because a check without one can break unnoticed:

    | Bullet | Status | Meaning |
    |---|---|---|
    | <span class="berc-dot berc-done">●</span> green, filled | done | better_erc runs the check, and a test schematic shows what it finds |
    | <span class="berc-dot berc-in-progress">◐</span> yellow, half | in progress | the code exists but lacks part of the check, or has no test schematic yet; the check's page says what is missing |
    | <span class="berc-dot berc-planned">○</span> red, hollow | planned | better_erc has no code for the check yet |

2. **Severity.** What a finding of this check means for the board:

    | Mark | Severity | Meaning |
    |---|---|---|
    | 🛑 | error | the board will not work or gets damaged |
    | ⚠️ | warning | a risk or a thin margin, depending on the design |
    | 💡 | suggestion | debug aids, tidiness, conventions |
    | ℹ️ | info | worth knowing, not a fix to make |

3. **ID.** The category and a number. An ID is never renumbered or reused, so a waiver, a baseline or a CI rule that names it stays valid.
4. **Title.** The one thing the check finds wrong. A `≈` after it names a check that overlaps; better_erc reports one finding where both would fire.
5. **Tier.** How hard the check is to implement without an LLM, with the [FEATURES.md](https://github.com/romixlab/better_erc/blob/main/FEATURES.md) items it depends on in parentheses:

    | Tier | What the check needs |
    |---|---|
    | `easy` | the netlist alone: connectivity, pin types, part classes and values |
    | `mid` | part data built or read first (pin roles, MPN decoding, thresholds, packages), or a project setting |
    | `hard` | analysis better_erc does not have yet: power states, signals through FETs and translators, per-family datasheet rules, layout geometry |
    | `judgement` | not a rule: a person or an LLM reads intent or a datasheet's prose, and better_erc lists candidates |

6. **📖** opens the check's page.

`berc checks list --project PATH` shows which of these checks run on a design. A planned check, or one whose data a design lacks, is listed as not run in the report; the [review checklist](review-checklist.md) covers it by hand.

## How far the catalogue is implemented

The catalogue lists the checks better_erc plans, not only the ones it has, so the counts below show how much of it runs today. The checks arrive tier by tier: each tier has the release that plans to finish it as its goal. The Done column is the share of a row's checks that are done.

<!-- berc:status (written by `just book` from the check registry, the test schematics and features/) -->

Of the 650 checks in the catalogue, better_erc runs 630. By status: 410 done, 220 in progress and 20 planned.

| Tier | Goal | <span class="berc-dot berc-done">●</span> done | <span class="berc-dot berc-in-progress">◐</span> in progress | <span class="berc-dot berc-planned">○</span> planned | Total | Done |
|---|---|---|---|---|---|---|
| `easy` | v0.5 | 144 | 11 | 1 | 156 | 92 % |
| `mid` | v0.6 | 252 | 139 | 3 | 394 | 63 % |
| `hard` | v0.7 | 13 | 57 | 7 | 77 | 16 % |
| `judgement` | v0.7 | 1 | 13 | 9 | 23 | 4 % |
| all | | 410 | 220 | 20 | 650 | 63 % |

| Category | <span class="berc-dot berc-done">●</span> done | <span class="berc-dot berc-in-progress">◐</span> in progress | <span class="berc-dot berc-planned">○</span> planned | Total | Done |
|---|---|---|---|---|---|
| [PIN - Power input and output protection](checks/pin/index.md) | 12 | 5 | 0 | 17 | 70 % |
| [RAIL - Rails and regulators](checks/rail/index.md) | 20 | 6 | 0 | 26 | 76 % |
| [DEC - Decoupling and datasheet passives](checks/dec/index.md) | 12 | 1 | 0 | 13 | 92 % |
| [SEQ - Sequencing, enables, inrush, discharge](checks/seq/index.md) | 4 | 4 | 1 | 9 | 44 % |
| [GND - Grounds and isolation](checks/gnd/index.md) | 5 | 2 | 0 | 7 | 71 % |
| [DRV - MOSFETs, switches and drivers](checks/drv/index.md) | 17 | 4 | 0 | 21 | 80 % |
| [BAT - Batteries and chargers](checks/bat/index.md) | 6 | 1 | 0 | 7 | 85 % |
| [SHORT - Shorts and net collisions](checks/short/index.md) | 9 | 3 | 0 | 12 | 75 % |
| [WIRE - Connectivity hygiene](checks/wire/index.md) | 18 | 0 | 0 | 18 | 100 % |
| [BKF - Backfeed between power domains](checks/bkf/index.md) | 4 | 7 | 1 | 12 | 33 % |
| [LEAK - Leakage and low power](checks/leak/index.md) | 5 | 2 | 0 | 7 | 71 % |
| [LVL - Logic levels and IO banks](checks/lvl/index.md) | 11 | 3 | 1 | 15 | 73 % |
| [IO - Default states and pulls](checks/io/index.md) | 14 | 2 | 2 | 18 | 77 % |
| [LOGIC - Pin logic and fan-out](checks/logic/index.md) | 4 | 3 | 1 | 8 | 50 % |
| [MUX - Pin functions](checks/mux/index.md) | 4 | 3 | 1 | 8 | 50 % |
| [BOOT - Boot modes and strapping pins](checks/boot/index.md) | 1 | 10 | 0 | 11 | 9 % |
| [CLK - Clocks and reset](checks/clk/index.md) | 17 | 2 | 0 | 19 | 89 % |
| [I2C - I2C](checks/i2c/index.md) | 17 | 5 | 0 | 22 | 77 % |
| [SER - UART, SPI, CAN, RS-485, LVDS and whole-bus checks](checks/ser/index.md) | 19 | 6 | 0 | 25 | 76 % |
| [ETH - Ethernet](checks/eth/index.md) | 5 | 9 | 0 | 14 | 35 % |
| [MEM - Memory (DDR, eMMC, SD, flash)](checks/mem/index.md) | 5 | 7 | 0 | 12 | 41 % |
| [HS - High speed](checks/hs/index.md) | 5 | 11 | 0 | 16 | 31 % |
| [RF - RF](checks/rf/index.md) | 4 | 5 | 0 | 9 | 44 % |
| [USB - USB and Type-C](checks/usb/index.md) | 16 | 4 | 0 | 20 | 80 % |
| [CONN - Connector protection and pinout](checks/conn/index.md) | 16 | 4 | 0 | 20 | 80 % |
| [ANA - Analog and sensing](checks/ana/index.md) | 16 | 8 | 2 | 26 | 61 % |
| [RATE - Ratings and derating](checks/rate/index.md) | 15 | 16 | 0 | 31 | 48 % |
| [PAS - Passive selection: technology vs where it sits](checks/pas/index.md) | 2 | 36 | 3 | 41 | 4 % |
| [ERR - Known errata](checks/err/index.md) | 0 | 1 | 0 | 1 | 0 % |
| [DBG - Debug access, indicators, rework options](checks/dbg/index.md) | 18 | 4 | 2 | 24 | 75 % |
| [TEST - Test points and testability](checks/test/index.md) | 10 | 1 | 0 | 11 | 90 % |
| [BOM - BOM hygiene](checks/bom/index.md) | 16 | 5 | 2 | 23 | 69 % |
| [NAME - Naming and conventions](checks/name/index.md) | 9 | 4 | 0 | 13 | 69 % |
| [DRAW - Drawing style](checks/draw/index.md) | 52 | 6 | 0 | 58 | 89 % |
| [LIB - Library, symbols and footprints](checks/lib/index.md) | 18 | 12 | 1 | 31 | 58 % |
| [LAY - Layout, placement and fabrication](checks/lay/index.md) | 4 | 18 | 3 | 25 | 16 % |

<!-- berc:status-end -->

## Adding a check to the catalogue

- One check names one concern, so a finding, a waiver, a test schematic and the code each map to one ID. An entry that grows several concerns is split: the old ID keeps its first concern, the others get new numbers, and a `<!-- split ... -->` comment on the old entry names them.
- A new check takes the next free number of its category.
- A mistake that a review missed and assembly or bring-up found becomes a new check, so the list grows from real failures.
- [Developing better_erc](development.md#adding-a-check) covers the code, the page and the test schematic.

## Power

### 🛡️ PIN - Power input and output protection
- <a id="pin-1" class="berc-done"></a>⚠️ `PIN-1` No reverse polarity protection on a power input · impl: mid (NET-5, NET-7) · [📖](checks/pin/pin-1.md) <!-- CHK-59; split 21 Oct 2026: PIN-4, PIN-5, PIN-6 -->
- <a id="pin-2" class="berc-in-progress"></a>⚠️ `PIN-2` Fast blow fuse where inrush is expected (bulk capacitance, motors, hot-plug): nuisance trips · impl: mid (NET-5, RPT-1) · [📖](checks/pin/pin-2.md) <!-- CHK-136; split 21 Oct 2026: PIN-7 -->
- <a id="pin-3" class="berc-done"></a>⚠️ `PIN-3` Power outputs on connectors from nets used on board: suggest an eFuse or switch with short and overload protection · impl: easy (NET-5) · [📖](checks/pin/pin-3.md) <!-- CHK-111 -->
- <a id="pin-4" class="berc-done"></a>⚠️ `PIN-4` No overcurrent protection (fuse, polyfuse, eFuse) on a power input · impl: easy (NET-5) · [📖](checks/pin/pin-4.md) <!-- from PIN-1 -->
- <a id="pin-5" class="berc-done"></a>⚠️ `PIN-5` No overvoltage protection (TVS, clamp, OVP switch) on a power input · impl: mid (NET-5, NET-7) · [📖](checks/pin/pin-5.md) <!-- from PIN-1 -->
- <a id="pin-6" class="berc-done"></a>💡 `PIN-6` No input filter (bulk capacitor, ferrite or LC) on a power input · impl: easy (NET-5) · [📖](checks/pin/pin-6.md) <!-- from PIN-1 -->
- <a id="pin-7" class="berc-in-progress"></a>⚠️ `PIN-7` Fuse rating vs the expected current: holds the worst-case normal load, blows on the fault it is there for · impl: hard (NET-8, RPT-2, CFG-2) · [📖](checks/pin/pin-7.md) <!-- from PIN-2 -->
- <a id="pin-8" class="berc-done"></a>🛑 `PIN-8` TVS standoff voltage below the input's operating maximum: it conducts in normal operation and burns · impl: mid (NET-5, CFG-2) · [📖](checks/pin/pin-8.md) <!-- 21 Oct 2026 -->
- <a id="pin-9" class="berc-done"></a>⚠️ `PIN-9` TVS clamping voltage above the absolute maximum of what it protects (the regulator or part behind it) · impl: mid (NET-5, NET-7) · [📖](checks/pin/pin-9.md) <!-- 21 Oct 2026 -->
- <a id="pin-10" class="berc-in-progress"></a>⚠️ `PIN-10` Polyfuse hold current below the load, or its resistance in series with a supply that needs to be accurate · impl: mid (CFG-2, RPT-2) · [📖](checks/pin/pin-10.md) <!-- 21 Oct 2026 -->
- <a id="pin-11" class="berc-in-progress"></a>⚠️ `PIN-11` Fuse or polyfuse rated above the connector, cable or trace it protects · impl: mid (CFG-2) · [📖](checks/pin/pin-11.md) <!-- 21 Oct 2026 -->
- <a id="pin-12" class="berc-done"></a>🛑 `PIN-12` Two power sources on one net (battery and USB, two inputs, two connectors) without ORing diodes, an ideal-diode controller or a switch · impl: mid (NET-5, NET-7) · [📖](checks/pin/pin-12.md) <!-- 21 Oct 2026 -->
- <a id="pin-13" class="berc-done"></a>💡 `PIN-13` Reverse protection by a series diode on an input over about 1 A: suggest a PMOS ideal diode (dissipation, dropout) · impl: mid (CFG-2, RPT-2) · [📖](checks/pin/pin-13.md) <!-- 21 Oct 2026 -->
- <a id="pin-14" class="berc-done"></a>⚠️ `PIN-14` No bulk capacitance where a supply arrives through a long cable or is hot-plugged: inductive overshoot on connection can exceed ratings · impl: mid (CFG-2, RPT-1) · [📖](checks/pin/pin-14.md) <!-- 21 Oct 2026 -->
- <a id="pin-15" class="berc-done"></a>⚠️ `PIN-15` Fuse voltage rating below the supply voltage (32 V DC fuses on a 48 V input) · impl: mid (NET-5, CFG-2) · [📖](checks/pin/pin-15.md) <!-- 21 Oct 2026 -->
- <a id="pin-16" class="berc-in-progress"></a>⚠️ `PIN-16` No undervoltage lockout on a power input whose source can sag (battery, long cable): regulators restart in a loop and loads see a brown-out · impl: mid (CFG-2, NET-7) · [📖](checks/pin/pin-16.md) <!-- 21 Oct 2026 -->
- <a id="pin-17" class="berc-done"></a>🛑 `PIN-17` PMOS reverse-polarity switch with |Vin| above its Vgs(max) and no gate zener or divider, or a standard-threshold FET on an input of 5 V or less that never turns fully on ≈ DRV-10 · impl: mid (NET-5, NET-7) · [📖](checks/pin/pin-17.md) <!-- 21 Oct 2026 -->

### 🔋 RAIL - Rails and regulators
- <a id="rail-1" class="berc-done"></a>🛑 `RAIL-1` Power input pins of parts not powered · impl: easy (NET-5) · [📖](checks/rail/rail-1.md) <!-- CHK-69 -->
- <a id="rail-2" class="berc-done"></a>🛑 `RAIL-2` DC-DC or LDO ref voltage known: find the divider, calculate output, compare with net name or specified voltage ≈ RAIL-3 · impl: mid (NET-5, NET-7, RPT-6) · [📖](checks/rail/rail-2.md) <!-- CHK-87 -->
- <a id="rail-3" class="berc-done"></a>⚠️ `RAIL-3` Net name carries a voltage (e.g. `_3V3`) that is wrong · impl: mid (NET-5, RPT-6) · [📖](checks/rail/rail-3.md) <!-- CHK-142 -->
- <a id="rail-4" class="berc-in-progress"></a>🛑 `RAIL-4` Fixed-output regulator whose output differs from the voltage stated for the rail it feeds, where the part data or the project file states it (RAIL-3 has the rail name against the part number) ≈ RAIL-3 · impl: mid (NET-5, NET-7) · [📖](checks/rail/rail-4.md) <!-- 21 Oct 2026 -->
- <a id="rail-5" class="berc-done"></a>🛑 `RAIL-5` Power net with loads but no source: no regulator output, connector, switch, ferrite or 0R from a sourced net (`+5V_F` with nothing feeding it) ≈ RAIL-1 · impl: easy (NET-5) · [📖](checks/rail/rail-5.md) <!-- 21 Oct 2026 -->
- <a id="rail-6" class="berc-in-progress"></a>⚠️ `RAIL-6` Current-limit resistor (ILIM, ISET, RLIM) vs the limit the design states: recompute from the datasheet formula · impl: hard (NET-7, CFG-2) · [📖](checks/rail/rail-6.md) <!-- 21 Oct 2026 -->
- <a id="rail-7" class="berc-done"></a>⚠️ `RAIL-7` Feedback divider impedance outside the datasheet range: too high for the FB bias current and noise, too low for the quiescent budget · impl: mid (NET-7, RPT-6) · [📖](checks/rail/rail-7.md) <!-- 21 Oct 2026 -->
- <a id="rail-8" class="berc-done"></a>⚠️ `RAIL-8` LDO output capacitor not what the part needs for stability: value below the minimum, ceramic on a part that needs ESR, or the other way round · impl: mid (NET-7, RPT-1) · [📖](checks/rail/rail-8.md) <!-- 21 Oct 2026 -->
- <a id="rail-9" class="berc-done"></a>🛑 `RAIL-9` LDO headroom below its dropout at load (3.3 V from a 3.6 V battery through a 0.5 V dropout part) · impl: mid (NET-5, NET-7, CFG-2, RPT-5) · [📖](checks/rail/rail-9.md) <!-- 21 Oct 2026 -->
- <a id="rail-10" class="berc-done"></a>🛑 `RAIL-10` Switching regulator bootstrap (BST, BOOT) capacitor missing or far from the datasheet value · impl: mid (NET-7) · [📖](checks/rail/rail-10.md) <!-- 21 Oct 2026 -->
- <a id="rail-11" class="berc-done"></a>⚠️ `RAIL-11` Feedback divider sensing the wrong node: before a ferrite, filter or switch, so the regulated voltage is not the one the load sees · impl: mid (NET-5, NET-7) · [📖](checks/rail/rail-11.md) <!-- 21 Oct 2026 -->
- <a id="rail-12" class="berc-done"></a>⚠️ `RAIL-12` Conversion ratio vs switching frequency: minimum on-time or maximum duty cycle violated (24 V to 1 V at 2 MHz, 3.3 V from 3.6 V on a buck without 100 % mode) · impl: mid (NET-7, CFG-2) · [📖](checks/rail/rail-12.md) <!-- 21 Oct 2026 -->
- <a id="rail-13" class="berc-in-progress"></a>⚠️ `RAIL-13` Boost converter output not isolated when disabled: the input reaches the output through the inductor and diode, so "off" is Vin · impl: hard (NET-6, NET-7, NET-8) · [📖](checks/rail/rail-13.md) <!-- 21 Oct 2026 -->
- <a id="rail-14" class="berc-in-progress"></a>⚠️ `RAIL-14` PGOOD / PG open-drain output without a pull-up, or pulled to a rail that is not up when it is read · impl: mid (NET-7, NET-8) · [📖](checks/rail/rail-14.md) <!-- 21 Oct 2026 -->
- <a id="rail-15" class="berc-done"></a>🛑 `RAIL-15` Enable pin tied or driven above its maximum (EN rated 6 V tied to a 12 V Vin), or driven from a rail below its high threshold · impl: mid (NET-5, NET-7) · [📖](checks/rail/rail-15.md) <!-- 21 Oct 2026 -->
- <a id="rail-16" class="berc-done"></a>🛑 `RAIL-16` Soft-start, compensation or timing pins (SS, COMP, RT, CT) without the parts the datasheet requires · impl: mid (NET-7) · [📖](checks/rail/rail-16.md) <!-- 21 Oct 2026 -->
- <a id="rail-17" class="berc-done"></a>🛑 `RAIL-17` Regulator configuration pins (MODE, SYNC, FREQ, FPWM, VSEL) floating where the datasheet says tie them · impl: mid (NET-7) · [📖](checks/rail/rail-17.md) <!-- 21 Oct 2026 -->
- <a id="rail-18" class="berc-done"></a>🛑 `RAIL-18` Two regulator outputs tied together without a part that allows it (parallel LDOs fight, one sinks) · impl: easy (NET-5) · [📖](checks/rail/rail-18.md) <!-- 21 Oct 2026 -->
- <a id="rail-19" class="berc-done"></a>💡 `RAIL-19` Analog supply (VDDA, AVDD, VREF+) fed straight from the digital rail without a filter · impl: easy (NET-5) · [📖](checks/rail/rail-19.md) <!-- 21 Oct 2026 -->
- <a id="rail-20" class="berc-done"></a>⚠️ `RAIL-20` Reference input (VREF+, REF, VREFIN) without its own decoupling, or sourced from a noisy rail · impl: mid (NET-5, NET-7, RPT-1) · [📖](checks/rail/rail-20.md) <!-- 21 Oct 2026 -->
- <a id="rail-21" class="berc-in-progress"></a>⚠️ `RAIL-21` Total output capacitance of a regulator outside its stable range after ceramic DC-bias derating (a 10 µF 0603 at 5 V is about 4 µF), or more than its soft-start and current limit can charge · impl: mid (NET-7, RPT-1) · [📖](checks/rail/rail-21.md) <!-- 21 Oct 2026 -->
- <a id="rail-22" class="berc-done"></a>⚠️ `RAIL-22` Inductor value outside the datasheet range for the switching frequency and current · impl: mid (NET-7, RPT-3) · [📖](checks/rail/rail-22.md) <!-- 21 Oct 2026 -->
- <a id="rail-23" class="berc-in-progress"></a>⚠️ `RAIL-23` Regulator symbol shared by orderable siblings with different VFB or Vout (0.6 / 0.8 V, 1.8 / 3.3 V): the divider or the net was computed for the other sibling, the MPN decides ≈ RAIL-2, RAIL-4 · impl: mid (NET-5, NET-7, RPT-6) · [📖](checks/rail/rail-23.md) <!-- 21 Oct 2026 -->
- <a id="rail-24" class="berc-done"></a>🛑 `RAIL-24` Regulator EN pin floating on a part without an internal pull: never starts, or starts at random · impl: mid (NET-7, NET-9) · [📖](checks/rail/rail-24.md) <!-- 21 Oct 2026 -->
- <a id="rail-25" class="berc-done"></a>⚠️ `RAIL-25` Input range below the regulator's minimum Vin or UVLO at the low end (a 4.5 V-minimum buck on a 3-cell battery) ≈ RATE-12 · impl: mid (NET-5, NET-7, CFG-2) · [📖](checks/rail/rail-25.md) <!-- 21 Oct 2026 -->
- <a id="rail-26" class="berc-done"></a>⚠️ `RAIL-26` Asynchronous converter rectifying through a slow diode or a MOSFET body diode instead of a Schottky: losses and reverse recovery · impl: mid (NET-6, NET-7) · [📖](checks/rail/rail-26.md) <!-- 21 Oct 2026 -->

### 🧱 DEC - Decoupling and datasheet passives
- <a id="dec-1" class="berc-done"></a>⚠️ `DEC-1` No decoupling capacitors on power nets · impl: easy (NET-5) · [📖](checks/dec/dec-1.md) <!-- CHK-26 -->
- <a id="dec-2" class="berc-done"></a>💡 `DEC-2` Recommended decoupling values · impl: mid (NET-7, RPT-1) · [📖](checks/dec/dec-2.md) <!-- CHK-184 -->
- <a id="dec-3" class="berc-done"></a>🛑 `DEC-3` STM32 VCAP pins need 2.2 µF ceramic caps · impl: mid (NET-7) · [📖](checks/dec/dec-3.md) <!-- CHK-196 -->
- <a id="dec-4" class="berc-done"></a>💡 `DEC-4` Caution against ferrite beads without measurements · impl: easy (NET-5) · [📖](checks/dec/dec-4.md) <!-- CHK-82 -->
- <a id="dec-5" class="berc-done"></a>🛑 `DEC-5` Datasheet-specified filter or bypass capacitors (PLL, CRFILT, VCORE, VCAP, VDDA filter) missing or at a different value than the datasheet gives · impl: mid (NET-7) · [📖](checks/dec/dec-5.md) <!-- 21 Oct 2026 -->
- <a id="dec-6" class="berc-in-progress"></a>⚠️ `DEC-6` Bulk capacitance on a rail below what its regulator or load needs (sum per rail, derated) · impl: mid (RPT-1, NET-5, CFG-2) · [📖](checks/dec/dec-6.md) <!-- 21 Oct 2026 -->
- <a id="dec-7" class="berc-done"></a>⚠️ `DEC-7` Fewer decoupling capacitors than power pins on a part that wants one per pin · impl: easy (NET-5) · [📖](checks/dec/dec-7.md) <!-- 21 Oct 2026 -->
- <a id="dec-8" class="berc-done"></a>⚠️ `DEC-8` Decoupling only on the source side of a ferrite, filter or series resistor: nothing at the pin it serves · impl: easy (NET-5) · [📖](checks/dec/dec-8.md) <!-- 21 Oct 2026 -->
- <a id="dec-9" class="berc-done"></a>⚠️ `DEC-9` Ferrite bead in series with a high-current rail: saturates, and its DC resistance drops the rail · impl: mid (CFG-2, RPT-2) · [📖](checks/dec/dec-9.md) <!-- 21 Oct 2026 -->
- <a id="dec-10" class="berc-done"></a>🛑 `DEC-10` Bypass capacitor on the IC's power pin but not on the rail: a two-pin net of one passive and one power pin passes every ERC and powers nothing · impl: easy (netlist) · [📖](checks/dec/dec-10.md) <!-- 21 Oct 2026 -->
- <a id="dec-11" class="berc-done"></a>💡 `DEC-11` Parallel ceramics a decade apart (10 µF with 10 nF): anti-resonance between them; prefer multiples of one value or a graded set · impl: easy (IMP-6, NET-5) · [📖](checks/dec/dec-11.md) <!-- 21 Oct 2026 -->
- <a id="dec-12" class="berc-done"></a>🛑 `DEC-12` Polarized capacitor (electrolytic, tantalum) with its negative terminal on the higher-potential net · impl: easy (NET-5) · [📖](checks/dec/dec-12.md) <!-- 21 Oct 2026 -->
- <a id="dec-13" class="berc-done"></a>⚠️ `DEC-13` Datasheet-specified bias or set resistors (RBIAS, ISET, RZQ, RREF, EXTRES) missing, off value, or looser than the tolerance asked (240 Ω 1 %, 4.87k 1 %) ≈ DEC-5 · impl: mid (NET-7) · [📖](checks/dec/dec-13.md) <!-- 21 Oct 2026 -->

### ⏯️ SEQ - Sequencing, enables, inrush, discharge
- <a id="seq-1" class="berc-planned"></a>⚠️ `SEQ-1` Power sequencing: intermittent problems on power on or off · impl: judgement (NET-8) · [📖](checks/seq/seq-1.md) <!-- CHK-135 -->
- <a id="seq-2" class="berc-done"></a>🛑 `SEQ-2` Feedback or bootstrap loops, e.g. EN set by a divider powered by the device's own output, never starts · impl: mid (NET-7, NET-5) · [📖](checks/seq/seq-2.md) <!-- CHK-199 -->
- <a id="seq-3" class="berc-done"></a>⚠️ `SEQ-3` SD card insertion inrush: no power switch or resistor; decoupling after that switch or resistor ≈ SEQ-6 · impl: mid (NET-7, NET-5) · [📖](checks/seq/seq-3.md) <!-- CHK-76 -->
- <a id="seq-4" class="berc-in-progress"></a>⚠️ `SEQ-4` Soft start circuits with a MOSFET or resistor as load; if load is specified, report performance · impl: hard (NET-10, CFG-2) · [📖](checks/seq/seq-4.md) <!-- CHK-131 -->
- <a id="seq-5" class="berc-done"></a>⚠️ `SEQ-5` High voltage net without self-discharge resistors · impl: easy (NET-5) · [📖](checks/seq/seq-5.md) <!-- CHK-137 -->
- <a id="seq-6" class="berc-in-progress"></a>⚠️ `SEQ-6` Power switch turning hard on into a capacitive load (a downstream board, a hot-plug port): the inrush dips the source and resets the board's own parts. Slow turn-on, fast turn-off (gate RC with a diode, or a load switch with soft start) · impl: hard (NET-10, CFG-2) · [📖](checks/seq/seq-6.md) <!-- 21 Oct 2026 -->
- <a id="seq-7" class="berc-in-progress"></a>⚠️ `SEQ-7` Multi-rail part (SoC, FPGA, DDR) whose datasheet orders its supplies, with nothing on the board enforcing the order · impl: hard (NET-8, NET-7) · [📖](checks/seq/seq-7.md) <!-- 21 Oct 2026 -->
- <a id="seq-8" class="berc-done"></a>⚠️ `SEQ-8` Reset of a multi-rail part released by an RC alone, not gated by its rails being valid: no supervisor or PGOOD chain · impl: mid (NET-7) · [📖](checks/seq/seq-8.md) <!-- 21 Oct 2026 -->
- <a id="seq-9" class="berc-in-progress"></a>💡 `SEQ-9` Output capacitors not discharged at power-off for a part that needs a full power-on reset: a quick off-on leaves it half powered · impl: judgement (NET-8) · [📖](checks/seq/seq-9.md) <!-- 21 Oct 2026 -->

### 🌐 GND - Grounds and isolation
- <a id="gnd-1" class="berc-done"></a>⚠️ `GND-1` Split grounds without an isolated circuit, except the local ground of a single regulator: warn, point to books and pages · impl: mid (NET-5, NET-7) · [📖](checks/gnd/gnd-1.md) <!-- CHK-60 -->
- <a id="gnd-2" class="berc-in-progress"></a>💡 `GND-2` Suggest a Y cap between isolated grounds · impl: mid (NET-5, NET-7) · [📖](checks/gnd/gnd-2.md) <!-- CHK-92 -->
- <a id="gnd-3" class="berc-done"></a>⚠️ `GND-3` Analog and digital grounds joined at more than one point, or not joined at all, except the local ground of a single regulator · impl: easy (NET-5) · [📖](checks/gnd/gnd-3.md) <!-- 21 Oct 2026 -->
- <a id="gnd-4" class="berc-done"></a>🛑 `GND-4` Net crossing an isolation barrier: a label or power symbol of one side used on the other (`GND` on the isolated side) · impl: mid (NET-7, NET-5) · [📖](checks/gnd/gnd-4.md) <!-- 21 Oct 2026 -->
- <a id="gnd-5" class="berc-done"></a>🛑 `GND-5` Non-isolated part or structure spanning the barrier: a pull-up, capacitor, resistor or protection diode between the two sides, a debug header ground, a shield or a mounting hole bonded on both · impl: mid (NET-7, NET-5) · [📖](checks/gnd/gnd-5.md) <!-- 21 Oct 2026 -->
- <a id="gnd-6" class="berc-in-progress"></a>💡 `GND-6` Isolation rating of the isolators, transformers and Y capacitors vs the voltage the barrier must hold · impl: mid (CFG-2, NET-7) · [📖](checks/gnd/gnd-6.md) <!-- 21 Oct 2026 -->
- <a id="gnd-7" class="berc-done"></a>⚠️ `GND-7` Connector shield or case bond not straight on the ground the enclosure asks for (`grounds.enclosure`), or a floating chassis net ≈ USB-4 · impl: easy (NET-5) · [📖](checks/gnd/gnd-7.md) <!-- 21 Oct 2026 -->

### 🎚️ DRV - MOSFETs, switches and drivers
- <a id="drv-1" class="berc-done"></a>🛑 `DRV-1` MOSFET gate threshold vs driving level · impl: mid (NET-7, NET-5) · [📖](checks/drv/drv-1.md) <!-- CHK-30 -->
- <a id="drv-2" class="berc-done"></a>🛑 `DRV-2` High side MOSFETs driven incorrectly · impl: mid (NET-5, NET-7) · [📖](checks/drv/drv-2.md) <!-- CHK-126 -->
- <a id="drv-3" class="berc-done"></a>⚠️ `DRV-3` PWM from MCU or SoC pins driving transistors directly: suggest a driver to protect the pin · impl: mid (NET-7, NET-12) · [📖](checks/drv/drv-3.md) <!-- CHK-61 -->
- <a id="drv-4" class="berc-in-progress"></a>⚠️ `DRV-4` Several gates on one driver: check charge pump capacity · impl: mid (NET-7, CFG-5) · [📖](checks/drv/drv-4.md) <!-- CHK-132 -->
- <a id="drv-5" class="berc-done"></a>⚠️ `DRV-5` MOSFET as inverter: gate resistor to stop Cgd pulling the output below ground · impl: easy (netlist) · [📖](checks/drv/drv-5.md) <!-- CHK-215 -->

    Glitches possible on turn off, Miller capacitance, rM

- <a id="drv-6" class="berc-done"></a>🛑 `DRV-6` Q-Q chain not back to back, e.g. pogo-pin VBUS protection; double check thresholds · impl: easy (netlist (FET pin names, channel type from the symbol)) · [📖](checks/drv/drv-6.md) <!-- CHK-178 -->
- <a id="drv-7" class="berc-done"></a>⚠️ `DRV-7` No snubbers on half bridge output · impl: easy (NET-6) · [📖](checks/drv/drv-7.md) <!-- CHK-127 -->
- <a id="drv-8" class="berc-in-progress"></a>🛑 `DRV-8` Flyback without feedback and no resistive or zener load on output · impl: mid (NET-5, CFG-5) · [📖](checks/drv/drv-8.md) <!-- CHK-140 -->
- <a id="drv-9" class="berc-done"></a>🛑 `DRV-9` Relays without flyback diode · impl: easy (netlist) · [📖](checks/drv/drv-9.md) <!-- CHK-103 -->
- <a id="drv-10" class="berc-done"></a>🛑 `DRV-10` Gate drive beyond Vgs(max): a high-side PMOS on a 24 V rail with its gate pulled to ground sees −24 V on a ±20 V gate · impl: mid (NET-5, NET-7) · [📖](checks/drv/drv-10.md) <!-- 21 Oct 2026 -->
- <a id="drv-11" class="berc-done"></a>🛑 `DRV-11` MOSFET body diode conducting in the off state: source and drain swapped, or a load switch oriented so the load is fed through the diode · impl: mid (NET-5, NET-7) · [📖](checks/drv/drv-11.md) <!-- 21 Oct 2026 -->
- <a id="drv-12" class="berc-done"></a>🛑 `DRV-12` BJT base driven from a logic pin without a base resistor · impl: easy (netlist) · [📖](checks/drv/drv-12.md) <!-- 21 Oct 2026 -->
- <a id="drv-13" class="berc-done"></a>⚠️ `DRV-13` Low-side switch under a load whose signals are ground-referenced elsewhere: the load's ground floats when off · impl: mid (NET-5, NET-7) · [📖](checks/drv/drv-13.md) <!-- 21 Oct 2026 -->
- <a id="drv-14" class="berc-done"></a>⚠️ `DRV-14` Inductive load (solenoid, motor, coil, transformer) switched without a freewheel diode, TVS or snubber ≈ DRV-9 · impl: easy (netlist (CFG-2 for loads behind connectors)) · [📖](checks/drv/drv-14.md) <!-- 21 Oct 2026 -->
- <a id="drv-15" class="berc-in-progress"></a>⚠️ `DRV-15` Half bridge driven by one signal and its inverter with no dead time: both transistors on during the edge · impl: hard (NET-6, NET-10, RPT-14) · [📖](checks/drv/drv-15.md) <!-- 21 Oct 2026 -->
- <a id="drv-16" class="berc-done"></a>🛑 `DRV-16` Gate driver bootstrap diode or capacitor missing · impl: mid (NET-7, CFG-5) · [📖](checks/drv/drv-16.md) <!-- 21 Oct 2026 -->
- <a id="drv-17" class="berc-done"></a>🛑 `DRV-17` LED driven from a GPIO or a rail without a series resistor or current limit · impl: easy (NET-5) · [📖](checks/drv/drv-17.md) <!-- 21 Oct 2026 -->
- <a id="drv-18" class="berc-done"></a>🛑 `DRV-18` LED forward voltage above its rail (a white or blue LED on 1.8 V, two in series on 3.3 V): never lights · impl: mid (NET-5, CFG-5) · [📖](checks/drv/drv-18.md) <!-- 21 Oct 2026 -->
- <a id="drv-19" class="berc-done"></a>💡 `DRV-19` No gate resistor between a gate driver and a MOSFET: ringing and EMI · impl: mid (NET-7) · [📖](checks/drv/drv-19.md) <!-- 21 Oct 2026 -->
- <a id="drv-20" class="berc-done"></a>⚠️ `DRV-20` Rds(on) only specified at a gate voltage above the drive available (a 10 V-rated FET driven at 3.3 V) ≈ DRV-1 · impl: mid (NET-7, NET-5) · [📖](checks/drv/drv-20.md) <!-- 21 Oct 2026 -->
- <a id="drv-21" class="berc-in-progress"></a>⚠️ `DRV-21` MOSFET gate held near its threshold in a steady state (a divider or a weak pull-down behind a switch): neither off nor on, it leaks into the strap or enable it drives · impl: mid (NET-5, NET-7, CFG-5) · [📖](checks/drv/drv-21.md) <!-- 23 Dec 2026 -->

### 🔋 BAT - Batteries and chargers
- <a id="bat-1" class="berc-done"></a>🛑 `BAT-1` Rechargeable lithium cell without protection (overvoltage, undervoltage, overcurrent), on the pack or the board · impl: mid (NET-7, CFG-2) · [📖](checks/bat/bat-1.md) <!-- 21 Oct 2026 -->
- <a id="bat-2" class="berc-done"></a>⚠️ `BAT-2` Charger thermistor pin (TS, NTC) floating or tied in a way that disables charging, instead of a thermistor or the documented fixed divider · impl: mid (NET-7) · [📖](checks/bat/bat-2.md) <!-- 21 Oct 2026 -->
- <a id="bat-3" class="berc-done"></a>⚠️ `BAT-3` Charger without power path while the system load sits on the battery: the load defeats termination and the cell never finishes charging · impl: mid (NET-5, NET-7) · [📖](checks/bat/bat-3.md) <!-- 21 Oct 2026 -->
- <a id="bat-4" class="berc-done"></a>🛑 `BAT-4` Primary cell (coin cell, alkaline) with a path that can charge it (a diode-less connection to a rail, a charger) · impl: mid (NET-5, NET-10, CFG-2) · [📖](checks/bat/bat-4.md) <!-- 21 Oct 2026 -->
- <a id="bat-5" class="berc-done"></a>💡 `BAT-5` Battery connector polarity vs the common convention for that connector (JST PH packs, barrel jacks) · impl: judgement (netlist) · [📖](checks/bat/bat-5.md) <!-- 21 Oct 2026 -->
- <a id="bat-6" class="berc-done"></a>⚠️ `BAT-6` Regulator or boost running from a battery without undervoltage lockout: drains the cell to zero · impl: mid (NET-5, NET-7, CFG-2) · [📖](checks/bat/bat-6.md) <!-- 21 Oct 2026 -->
- <a id="bat-7" class="berc-in-progress"></a>💡 `BAT-7` Fuel gauge sense resistor not in the leg the gauge expects (low side vs high side) · impl: mid (NET-5, NET-7) · [📖](checks/bat/bat-7.md) <!-- 21 Oct 2026 -->

## Shorts, leakage and wiring

### 💥 SHORT - Shorts and net collisions
- <a id="short-1" class="berc-done"></a>🛑 `SHORT-1` Net shunting a known part (R, C, L, transistor...): most likely a net label collision, or a port and net label with the same name ≈ SHORT-2 · impl: easy (netlist) · [📖](checks/short/short-1.md) <!-- CHK-1 -->
- <a id="short-2" class="berc-done"></a>🛑 `SHORT-2` Accidental net name collision, e.g. on I2C: VCCa-R-R-VCCa/b, or two 0R leading to the same net · impl: easy (netlist (NET-2 chains)) · [📖](checks/short/short-2.md) <!-- CHK-158 -->
- <a id="short-3" class="berc-done"></a>🛑 `SHORT-3` Non-DNM part shunting another mounted part · impl: easy (netlist (DNP flags per variant)) · [📖](checks/short/short-3.md) <!-- CHK-152 -->
- <a id="short-4" class="berc-in-progress"></a>🛑 `SHORT-4` Short circuit between power and ground through low value resistor(s) · impl: easy (NET-5, IMP-6) · [📖](checks/short/short-4.md) <!-- CHK-5; split 21 Oct 2026: SHORT-9, SHORT-10 -->
- <a id="short-5" class="berc-done"></a>🛑 `SHORT-5` VDD/VCC pins shorted to GND, or GND/VEE to power nets · impl: easy (NET-5) · [📖](checks/short/short-5.md) <!-- CHK-179 -->
- <a id="short-6" class="berc-in-progress"></a>🛑 `SHORT-6` Inputs shorted to ground or power without a resistor · impl: easy (netlist (NET-7 to tell configurable pins)) · [📖](checks/short/short-6.md) <!-- CHK-189 -->
- <a id="short-7" class="berc-done"></a>⚠️ `SHORT-7` Shorted IOs: warn that they must be driven together · impl: easy (netlist) · [📖](checks/short/short-7.md) <!-- CHK-160 -->
- <a id="short-8" class="berc-in-progress"></a>⚠️ `SHORT-8` Direct connections to battery and other high energy nets · impl: mid (NET-5, CFG-2) · [📖](checks/short/short-8.md) <!-- CHK-12 -->
- <a id="short-9" class="berc-done"></a>🛑 `SHORT-9` Power to ground through a forward-biased diode or a MOSFET body diode · impl: mid (NET-5, NET-7) · [📖](checks/short/short-9.md) <!-- from SHORT-4 -->
- <a id="short-10" class="berc-done"></a>🛑 `SHORT-10` Power to ground through a TVS or zener whose standoff voltage is below the net voltage · impl: mid (NET-5, CFG-2) · [📖](checks/short/short-10.md) <!-- from SHORT-4 -->
- <a id="short-11" class="berc-done"></a>🛑 `SHORT-11` Two push-pull outputs on one net (output-output conflict) · impl: easy (netlist (NET-7 for pins whose type the symbol gets wrong)) · [📖](checks/short/short-11.md) <!-- 21 Oct 2026 -->
- <a id="short-12" class="berc-done"></a>🛑 `SHORT-12` Differential pair with P tied to N: a label typo or a wrong bus entry · impl: easy (netlist) · [📖](checks/short/short-12.md) <!-- 21 Oct 2026 -->

### 🧵 WIRE - Connectivity hygiene
- <a id="wire-1" class="berc-done"></a>⚠️ `WIRE-1` Net with a single pin (a label with no partner, a typo in one of two labels) · impl: easy (netlist) · [📖](checks/wire/wire-1.md) <!-- 21 Oct 2026 -->
- <a id="wire-2" class="berc-done"></a>🛑 `WIRE-2` Net names that differ only in case, separator or suffix (`RESET_N` and `RESET_n`, `3V3` and `+3V3`): almost always one net meant · impl: easy (netlist) · [📖](checks/wire/wire-2.md) <!-- 21 Oct 2026 -->
- <a id="wire-3" class="berc-done"></a>⚠️ `WIRE-3` Label not attached to a wire or pin (dangling, offset by a grid step) · impl: mid (TOOL-3) · [📖](checks/wire/wire-3.md) <!-- 21 Oct 2026 -->
- <a id="wire-4" class="berc-done"></a>🛑 `WIRE-4` Hierarchical sheet pin without a matching label inside the sheet, or unconnected on the parent · impl: mid (TOOL-3) · [📖](checks/wire/wire-4.md) <!-- 21 Oct 2026 -->
- <a id="wire-5" class="berc-done"></a>🛑 `WIRE-5` Power symbol and a signal label with the same name: the signal is silently on the rail · impl: mid (TOOL-3, NET-5) · [📖](checks/wire/wire-5.md) <!-- 21 Oct 2026 -->
- <a id="wire-6" class="berc-done"></a>⚠️ `WIRE-6` Global label used on one sheet only, where a local label was meant (or the other end is misspelled) · impl: mid (TOOL-3) · [📖](checks/wire/wire-6.md) <!-- 21 Oct 2026 -->
- <a id="wire-7" class="berc-done"></a>🛑 `WIRE-7` No-connect flag on a pin that also has a wire · impl: mid (TOOL-3) · [📖](checks/wire/wire-7.md) <!-- 21 Oct 2026 -->
- <a id="wire-8" class="berc-done"></a>⚠️ `WIRE-8` Unconnected pin without a no-connect flag: not decided, or forgotten ≈ TEST-1 · impl: mid (TOOL-3) · [📖](checks/wire/wire-8.md) <!-- 21 Oct 2026 -->
- <a id="wire-9" class="berc-done"></a>🛑 `WIRE-9` No-connect flag on a pin the datasheet says must be tied (an unused input, a mode pin, an exposed pad) · impl: mid (NET-7, TOOL-3) · [📖](checks/wire/wire-9.md) <!-- 21 Oct 2026 -->
- <a id="wire-10" class="berc-done"></a>⚠️ `WIRE-10` Hidden power pins on a symbol connected implicitly by name: the connection is not visible on the sheet · impl: mid (TOOL-3) · [📖](checks/wire/wire-10.md) <!-- 21 Oct 2026 -->
- <a id="wire-11" class="berc-done"></a>💡 `WIRE-11` Unnamed (auto-named) net with many pins or crossing sheets: give it a name · impl: easy (netlist) · [📖](checks/wire/wire-11.md) <!-- 21 Oct 2026 -->
- <a id="wire-12" class="berc-done"></a>🛑 `WIRE-12` Same label text in different scopes (a local and a global label, a sheet pin and a global label): joined in one tool, separate in another, and the designer assumes one of the two · impl: mid (TOOL-3) · [📖](checks/wire/wire-12.md) <!-- 21 Oct 2026; KiCad sameLocalGlobalLabel -->
- <a id="wire-13" class="berc-done"></a>⚠️ `WIRE-13` Output pin whose net reaches no input (an output into nothing but passives or a test point) · impl: easy (netlist (NET-10 to look through series resistors)) · [📖](checks/wire/wire-13.md) <!-- 21 Oct 2026 -->
- <a id="wire-14" class="berc-done"></a>🛑 `WIRE-14` Ground-named pin (GND, VSS, AGND, PGND) on a net that is not a ground · impl: easy (NET-5) · [📖](checks/wire/wire-14.md) <!-- 21 Oct 2026; KiCad groundPinNotGround -->
- <a id="wire-15" class="berc-done"></a>💡 `WIRE-15` Four-way wire junction, or a label placed over several wires: the connection is ambiguous to a reader · impl: mid (TOOL-3) · [📖](checks/wire/wire-15.md) <!-- 21 Oct 2026 -->
- <a id="wire-16" class="berc-done"></a>🛑 `WIRE-16` Bus mismatch: a member net not in the bus it joins, bus widths that differ, indices out of range · impl: mid (TOOL-3) · [📖](checks/wire/wire-16.md) <!-- 21 Oct 2026 -->
- <a id="wire-17" class="berc-done"></a>💡 `WIRE-17` ERC or DRC rules silenced in the project file: list them in the report, they hide findings · impl: mid (TOOL-3) · [📖](checks/wire/wire-17.md) <!-- 21 Oct 2026 -->
- <a id="wire-18" class="berc-done"></a>⚠️ `WIRE-18` Wire joining two different net names (`+12V` wired to `+12V_F1`): one name silently vanishes · impl: mid (NET-26) · [📖](checks/wire/wire-18.md) <!-- 30 Nov 2026 -->

### ↩️ BKF - Backfeed between power domains
- <a id="bkf-1" class="berc-in-progress"></a>🛑 `BKF-1` Power backfeed through IO, suggest Ioff capable buffers · impl: hard (NET-8, NET-7) · [📖](checks/bkf/bkf-1.md) <!-- CHK-2 -->
- <a id="bkf-2" class="berc-in-progress"></a>🛑 `BKF-2` General case: two power domains, IO across, one domain goes off, IO powers it through protection diodes ≈ BKF-1 · impl: hard (NET-8, NET-7) · [📖](checks/bkf/bkf-2.md) <!-- CHK-3 -->
- <a id="bkf-3" class="berc-in-progress"></a>🛑 `BKF-3` Same through a MOSFET body diode, e.g. in an I2C voltage translator · impl: hard (NET-8, NET-4, NET-10) · [📖](checks/bkf/bkf-3.md) <!-- CHK-4 -->
- <a id="bkf-4" class="berc-in-progress"></a>🛑 `BKF-4` Backfeed through MOSFETs, e.g. in DC-DC converters · impl: hard (NET-8, NET-5) · [📖](checks/bkf/bkf-4.md) <!-- CHK-123 -->
- <a id="bkf-5" class="berc-in-progress"></a>⚠️ `BKF-5` Backfeed through LDOs · impl: hard (NET-8, NET-5) · [📖](checks/bkf/bkf-5.md) <!-- CHK-124 -->
- <a id="bkf-6" class="berc-planned"></a>⚠️ `BKF-6` Backfeed through internal IC structure where known (beyond IO protection diodes) · impl: judgement (CFG-5) · [📖](checks/bkf/bkf-6.md) <!-- CHK-125 -->
- <a id="bkf-7" class="berc-done"></a>⚠️ `BKF-7` Power through IO or I2C lines; also spots 1-Wire, can exclude · impl: hard (NET-8, NET-10) · [📖](checks/bkf/bkf-7.md) <!-- CHK-177 -->
- <a id="bkf-8" class="berc-done"></a>⚠️ `BKF-8` I2C device on a rail that can be off (backfeed should catch this) · impl: hard (NET-8, NET-4) · [📖](checks/bkf/bkf-8.md) <!-- CHK-19 -->
- <a id="bkf-9" class="berc-in-progress"></a>🛑 `BKF-9` Pins on a connector that an external device can drive while this board is unpowered: op-amp and MCU input clamps, pull-up PMOS body diodes and ESD diodes feed the rails. Needs powered-off-safe inputs, large series resistance or back-to-back switches · impl: hard (NET-10, NET-7, CFG-2) · [📖](checks/bkf/bkf-9.md) <!-- 21 Oct 2026 -->
- <a id="bkf-10" class="berc-done"></a>⚠️ `BKF-10` Level shifter or buffer whose own pull-ups feed an unpowered target through its outputs · impl: mid (NET-4, NET-7, CFG-2) · [📖](checks/bkf/bkf-10.md) <!-- 21 Oct 2026 -->
- <a id="bkf-11" class="berc-done"></a>⚠️ `BKF-11` USB VBUS joined to a system rail without a diode or switch on a board that can also be externally powered or act as host · impl: mid (NET-5, CFG-2) · [📖](checks/bkf/bkf-11.md) <!-- 21 Oct 2026 -->
- <a id="bkf-12" class="berc-in-progress"></a>⚠️ `BKF-12` Pull-up from a rail that can be off onto a bus that stays on: the bus feeds the off rail through the resistor and drags low ≈ BKF-7 · impl: hard (NET-8) · [📖](checks/bkf/bkf-12.md) <!-- 21 Oct 2026 -->

### 🪫 LEAK - Leakage and low power
- <a id="leak-1" class="berc-done"></a>⚠️ `LEAK-1` Resistor divider straight on a power rail, draining power all the time · impl: easy (NET-5, IMP-6) · [📖](checks/leak/leak-1.md) <!-- CHK-44; split 21 Oct 2026: LEAK-4 -->
- <a id="leak-2" class="berc-done"></a>💡 `LEAK-2` Pins that can't be high in some power states (go to another domain): list them even if the warning is suppressed ≈ BKF-1, ≈ BKF-2 · impl: hard (NET-8, NET-7) · [📖](checks/leak/leak-2.md) <!-- CHK-147 -->
- <a id="leak-3" class="berc-in-progress"></a>💡 `LEAK-3` NC pins: suggest setting them to analog or pulling them to cut power draw · impl: mid (NET-7) · [📖](checks/leak/leak-3.md) <!-- CHK-143 -->
- <a id="leak-4" class="berc-done"></a>⚠️ `LEAK-4` Resistor divider or pull through a normally closed button or switch: current flows in the rest state · impl: mid (NET-5, NET-7) · [📖](checks/leak/leak-4.md) <!-- from LEAK-1 -->
- <a id="leak-5" class="berc-done"></a>💡 `LEAK-5` Indicator LED permanently on a battery rail · impl: mid (NET-5, CFG-2) · [📖](checks/leak/leak-5.md) <!-- 21 Oct 2026 -->
- <a id="leak-6" class="berc-in-progress"></a>💡 `LEAK-6` Pull-up on a line that is held low in sleep (or pull-down on one held high): steady current in the low power state · impl: hard (NET-8, NET-7) · [📖](checks/leak/leak-6.md) <!-- 21 Oct 2026 -->
- <a id="leak-7" class="berc-done"></a>💡 `LEAK-7` Battery measurement divider always connected: suggest a switched divider or a high-side switch ≈ LEAK-1 · impl: mid (NET-5, CFG-2) · [📖](checks/leak/leak-7.md) <!-- 21 Oct 2026 -->

## Logic and IO

### 📶 LVL - Logic levels and IO banks
- <a id="lvl-1" class="berc-done"></a>🛑 `LVL-1` Pull-up, divider or other circuitry to a different voltage level (needs IO bank voltage; easy for single supply parts) · impl: mid (NET-5, NET-7, IMP-10) · [📖](checks/lvl/lvl-1.md) <!-- CHK-9 -->
- <a id="lvl-2" class="berc-done"></a>🛑 `LVL-2` 1V8 output to 3V3 input and similar: compare thresholds · impl: mid (NET-5, NET-7) · [📖](checks/lvl/lvl-2.md) <!-- CHK-67 -->
- <a id="lvl-3" class="berc-in-progress"></a>💡 `LVL-3` I2C thresholds may allow skipping a translator, e.g. 1V8 into a 3V3 device with Vth 1.4 V · impl: mid (NET-4, NET-7) · [📖](checks/lvl/lvl-3.md) <!-- CHK-24 -->
- <a id="lvl-4" class="berc-done"></a>🛑 `LVL-4` I2C discrete translator pull-up to the wrong voltage · impl: easy (NET-4, NET-5) · [📖](checks/lvl/lvl-4.md) <!-- CHK-161; split 21 Oct 2026: LVL-9 -->
- <a id="lvl-5" class="berc-in-progress"></a>⚠️ `LVL-5` Bidirectional level shifter used for unidirectional signals (e.g. USART + boot mode) · impl: mid (NET-7, NET-12) · [📖](checks/lvl/lvl-5.md) <!-- CHK-206 -->
- <a id="lvl-6" class="berc-planned"></a>💡 `LVL-6` A better suited bank exists for the net voltage or target bank voltage · impl: hard (NET-7, NET-12, IMP-10) · [📖](checks/lvl/lvl-6.md) <!-- CHK-156 -->

    For example on SPLD +3V3 side used, but +1V8 is the same side were net goes

- <a id="lvl-7" class="berc-done"></a>⚠️ `LVL-7` Several power rails on a part and no banks defined: warn · impl: easy (NET-5) · [📖](checks/lvl/lvl-7.md) <!-- CHK-186 -->
- <a id="lvl-8" class="berc-in-progress"></a>🛑 `LVL-8` Signal not referenced to GND, e.g. an inverting buck and its enable signal · impl: mid (NET-5, NET-7) · [📖](checks/lvl/lvl-8.md) <!-- CHK-213 -->
- <a id="lvl-9" class="berc-done"></a>🛑 `LVL-9` Discrete translator (BSS138 pair) with a gate reference that gives the wrong threshold for one side · impl: easy (NET-4, NET-5) · [📖](checks/lvl/lvl-9.md) <!-- from LVL-4 -->
- <a id="lvl-10" class="berc-done"></a>🛑 `LVL-10` Higher-voltage output into a lower-voltage input above its absolute maximum (5 V into a 3.3 V pin that is not 5 V tolerant) · impl: mid (NET-5, NET-7) · [📖](checks/lvl/lvl-10.md) <!-- 21 Oct 2026 -->
- <a id="lvl-11" class="berc-done"></a>⚠️ `LVL-11` Edge-accelerated auto-direction shifter (TXS01xx class) driving push-pull signals into a pull-down, a long line or capacitance: the high is held only by its weak pull-up, so SWD, UART and SPI come out slow and low. Use a direction-controlled translator (2T45 class) · impl: mid (NET-7, NET-10) · [📖](checks/lvl/lvl-11.md) <!-- 21 Oct 2026 -->
- <a id="lvl-12" class="berc-done"></a>🛑 `LVL-12` Level shifter direction pin (DIR) floating, or fixed against the signal's direction · impl: mid (NET-7, NET-12) · [📖](checks/lvl/lvl-12.md) <!-- 21 Oct 2026 -->
- <a id="lvl-13" class="berc-done"></a>⚠️ `LVL-13` Level shifter output enable floating, or enabled before both of its rails are up · impl: mid (NET-7, NET-8) · [📖](checks/lvl/lvl-13.md) <!-- 21 Oct 2026 -->
- <a id="lvl-14" class="berc-done"></a>🛑 `LVL-14` Digital isolator or transceiver channel direction against the signal (TX into an input channel) · impl: mid (NET-7, NET-12) · [📖](checks/lvl/lvl-14.md) <!-- 21 Oct 2026 -->
- <a id="lvl-15" class="berc-done"></a>⚠️ `LVL-15` Single-MOSFET open-drain shifter (BSS138 pair) on a fast push-pull line (SPI over a few MHz, WS2812 data): too slow, use a buffer or a direction-controlled translator · impl: mid (NET-10, NET-12) · [📖](checks/lvl/lvl-15.md) <!-- 21 Oct 2026 -->

### 🎛️ IO - Default states and pulls
- <a id="io-1" class="berc-done"></a>⚠️ `IO-1` Input pin without a drive source, smart about resistors, FETs etc. ≈ IO-2 · impl: easy (IMP-1, NET-10) · [📖](checks/io/io-1.md) <!-- CHK-14; split 21 Oct 2026: IO-10 -->
- <a id="io-2" class="berc-done"></a>⚠️ `IO-2` IO to an input without pull-up/down: High-Z gives an undefined state · impl: mid (NET-7, NET-9) · [📖](checks/io/io-2.md) <!-- CHK-201 -->
- <a id="io-3" class="berc-done"></a>🛑 `IO-3` Enable driven by an MCU or SoC GPIO without a pull: think of uninit and reboot state; `default_gpio_state` part property overrides · impl: mid (NET-7, NET-9) · [📖](checks/io/io-3.md) <!-- CHK-62; split 21 Oct 2026: IO-11 -->
- <a id="io-4" class="berc-planned"></a>⚠️ `IO-4` Assume IO pins are high/low/Z by default and look for bugs ≈ IO-5 · impl: hard (NET-8, NET-9, NET-10) · [📖](checks/io/io-4.md) <!-- CHK-168 -->
- <a id="io-5" class="berc-planned"></a>⚠️ `IO-5` If IO pin default states are known, derive checks · impl: hard (NET-9, NET-10, CFG-2) · [📖](checks/io/io-5.md) <!-- CHK-167 -->
- <a id="io-6" class="berc-done"></a>⚠️ `IO-6` High impedance nets acting as touch buttons ≈ IO-1 · impl: easy (IMP-1) · [📖](checks/io/io-6.md) <!-- CHK-130 -->
- <a id="io-7" class="berc-done"></a>🛑 `IO-7` Button to ground with a pull-down, or button to power with a pull-up ≈ IO-8 · impl: easy (NET-5) · [📖](checks/io/io-7.md) <!-- CHK-175 -->
- <a id="io-8" class="berc-done"></a>💡 `IO-8` Mention a needed pull-up or down where it applies, e.g. buttons · impl: easy (NET-5, RPT-13) · [📖](checks/io/io-8.md) <!-- CHK-145 -->
- <a id="io-9" class="berc-in-progress"></a>🛑 `IO-9` Pins a part drives in its non-firmware modes: ROM bootloader, factory test, reset and fault states. A ROM bootloader configures its interfaces (UART, I2C, SPI, CAN, USB) and may drive or toggle those pins while it scans for a host, with no firmware to keep anything else safe; check what each such pin controls (switches, enables, buses, resets) and what that level does there. Example: an STM32 ROM bootloader drives its USART TX pin high while it scans for a host; if that pin also selects a USB data switch, a firmware update over the ROM cuts the downstream device's data ≈ IO-3, IO-4 · impl: hard (NET-10, NET-12, CFG-2) · [📖](checks/io/io-9.md)
- <a id="io-10" class="berc-done"></a>⚠️ `IO-10` Input driven only from a connector: floats when nothing is plugged in ≈ IO-6 · impl: easy (IMP-1) · [📖](checks/io/io-10.md) <!-- from IO-1 -->
- <a id="io-11" class="berc-done"></a>🛑 `IO-11` MOSFET gate without a pull: floats while its driver is in reset or unpowered · impl: easy (IMP-1) · [📖](checks/io/io-11.md) <!-- from IO-3 -->
- <a id="io-12" class="berc-done"></a>🛑 `IO-12` Output enable (`~OE`, `~G`, `EN`) of a shift register, driver, mux or buffer without a pull to its disabled state: outputs do whatever until firmware loads them · impl: mid (NET-7, NET-9) · [📖](checks/io/io-12.md) <!-- 21 Oct 2026 -->
- <a id="io-13" class="berc-done"></a>⚠️ `IO-13` Peripheral reset pin pulled into reset by default, driven by a controller that resets: every controller reset (also into its ROM bootloader) takes the peripheral down with it. Decide on purpose: a pull-up with the controller able to drive low keeps the peripheral configured ≈ LOGIC-5 · impl: mid (NET-7, NET-9) · [📖](checks/io/io-13.md) <!-- 21 Oct 2026 -->
- <a id="io-14" class="berc-done"></a>🛑 `IO-14` Configuration, mode or address straps of a non-MCU part (PHY, hub, codec, sensor) floating where the datasheet requires a level · impl: mid (NET-7, CFG-5) · [📖](checks/io/io-14.md) <!-- 21 Oct 2026 -->
- <a id="io-15" class="berc-done"></a>🛑 `IO-15` Open-drain interrupt or fault output without a pull-up · impl: easy (IMP-1, NET-7) · [📖](checks/io/io-15.md) <!-- 21 Oct 2026 -->
- <a id="io-16" class="berc-done"></a>🛑 `IO-16` Pull-up and pull-down both on one net: an accidental divider, neither level clean · impl: easy (NET-5) · [📖](checks/io/io-16.md) <!-- 21 Oct 2026 -->
- <a id="io-17" class="berc-done"></a>⚠️ `IO-17` Pull value too weak for the leakage on the net (1 MΩ against ESD diode and input leakage) or too strong for the driver (1 kΩ on an open-drain output) · impl: mid (NET-7) · [📖](checks/io/io-17.md) <!-- 21 Oct 2026 -->
- <a id="io-18" class="berc-in-progress"></a>💡 `IO-18` Button without a debounce capacitor where the firmware assumes an RC filter · impl: mid (CFG-2, RPT-13) · [📖](checks/io/io-18.md) <!-- 21 Oct 2026 -->

### 🧩 LOGIC - Pin logic and fan-out
- <a id="logic-1" class="berc-planned"></a>🛑 `LOGIC-1` Logical contradictions in GPIO or GPIO expander connections · AI prompt: check that GPIOs that drive multiple things have no logical contradictions, table of each occurrence · impl: judgement (NET-10, RPT-14) · [📖](checks/logic/logic-1.md) <!-- CHK-222 -->
- <a id="logic-2" class="berc-in-progress"></a>⚠️ `LOGIC-2` IO going to two MCUs or SoCs: odd requirements likely, esp. IRQs and buttons not going to reset inputs ≈ SHORT-7 · impl: mid (NET-7, NET-9) · [📖](checks/logic/logic-2.md) <!-- CHK-174 -->
- <a id="logic-3" class="berc-done"></a>💡 `LOGIC-3` Suggest buffering high fan-out signals · impl: easy (IMP-1) · [📖](checks/logic/logic-3.md) <!-- CHK-83 -->
- <a id="logic-4" class="berc-in-progress"></a>⚠️ `LOGIC-4` Total IO current per IC or bank · impl: hard (NET-7, NET-8, IMP-10) · [📖](checks/logic/logic-4.md) <!-- CHK-112 -->
- <a id="logic-5" class="berc-in-progress"></a>🛑 `LOGIC-5` Dependency loops in bring-up, update or recovery: part A only works once part B has set it up, while B needs A to start, update or recover. Then the board works while the firmware runs and fails exactly when it is needed (dead or half-written firmware, reset, ROM bootloader). Walk every boot, update and recovery path with each programmable part in its reset or unconfigured state. Example: an MCU whose only update path (its USB ROM bootloader) goes through a USB hub that the MCU itself must release from reset and configure over I2C: after a reset the bootloader never reaches the host. Same shape elsewhere: a sequencer or supervisor powered or configured by what it controls, a clock or PHY configured by the chip it serves, a config memory written through the bus it configures, a mux or level shifter on the programming path driven by the target ≈ SEQ-2 · impl: judgement (NET-8, NET-10, NET-12) · [📖](checks/logic/logic-5.md)
- <a id="logic-6" class="berc-done"></a>🛑 `LOGIC-6` Current through one pin above its maximum (an LED without resistor, a relay coil, a long pull chain) ≈ LOGIC-4 · impl: mid (NET-7) · [📖](checks/logic/logic-6.md) <!-- 21 Oct 2026 -->
- <a id="logic-7" class="berc-done"></a>🛑 `LOGIC-7` Open-drain or open-collector output as the only driver of a net with no pull-up: never goes high · impl: easy (IMP-1, NET-7) · [📖](checks/logic/logic-7.md) <!-- 21 Oct 2026 -->
- <a id="logic-8" class="berc-done"></a>⚠️ `LOGIC-8` Polarity mismatch by name: an active-low output (`_N`, `#`, `~`) into an active-high input or the reverse (`PGOOD` into `~EN`, `INT_N` into a rising-edge IRQ) with no inverter · impl: easy (IMP-1) · [📖](checks/logic/logic-8.md) <!-- 21 Oct 2026 -->

### 🔀 MUX - Pin functions
- <a id="mux-1" class="berc-done"></a>🛑 `MUX-1` SCL goes to a pin named SCL, MISO to MISO etc · impl: easy (IMP-1) · [📖](checks/mux/mux-1.md) <!-- CHK-159 -->
- <a id="mux-2" class="berc-done"></a>🛑 `MUX-2` MCUs with SVD/pin data: check the alternate function actually supports the mode used · impl: mid (NET-12, IMP-9) · [📖](checks/mux/mux-2.md) <!-- CHK-108 -->

    - Load alternate modes CSV for SoCs

    [https://github.com/embassy-rs/stm32-data/blob/d828c292da3dfb6679e7b126db5b1c4408dc6ec6/stm32-data-gen/src/gpio_af.rs#L48](https://github.com/embassy-rs/stm32-data/blob/d828c292da3dfb6679e7b126db5b1c4408dc6ec6/stm32-data-gen/src/gpio_af.rs#L48)

- <a id="mux-3" class="berc-planned"></a>💡 `MUX-3` SLG* (GreenPAK): suggest using all pins, e.g. to monitor things, connect to ENs, route EN through if inverting or delay is needed · impl: judgement (netlist) · [📖](checks/mux/mux-3.md) <!-- CHK-198 -->
- <a id="mux-4" class="berc-in-progress"></a>🛑 `MUX-4` GPIO on a pin that is NRST, BOOT or another reset-time function by default (STM32G0 PF2-NRST, option-byte controlled): the firmware never gets the pin, or a low resets the chip · impl: mid (NET-12, IMP-9) · [📖](checks/mux/mux-4.md) <!-- 21 Oct 2026 -->
- <a id="mux-5" class="berc-done"></a>🛑 `MUX-5` Debug pins (SWDIO, SWCLK, JTAG) reused as GPIO: debugging and flashing lost once the firmware runs ≈ DBG-1 · impl: mid (NET-12) · [📖](checks/mux/mux-5.md) <!-- 21 Oct 2026 -->
- <a id="mux-6" class="berc-done"></a>🛑 `MUX-6` Analog signal (ADC, DAC, comparator) on a pin without that analog function · impl: mid (NET-7, NET-12) · [📖](checks/mux/mux-6.md) <!-- 21 Oct 2026 -->
- <a id="mux-7" class="berc-in-progress"></a>🛑 `MUX-7` One peripheral signal on two pins, or two uses of a shared peripheral (USB and CAN on an STM32F103 share one SRAM block) · impl: mid (NET-12, CFG-2) · [📖](checks/mux/mux-7.md) <!-- 21 Oct 2026 -->
- <a id="mux-8" class="berc-in-progress"></a>🛑 `MUX-8` 5 V net on a pin that is not 5 V tolerant where the part has tolerant (FT) pins to choose from ≈ LVL-10 · impl: mid (NET-5, NET-12) · [📖](checks/mux/mux-8.md) <!-- 21 Oct 2026 -->

### 🥾 BOOT - Boot modes and strapping pins
- <a id="boot-1" class="berc-in-progress"></a>🛑 `BOOT-1` Boot or strapping pin with no defined level at reset (no pull, no driver that is up at that moment) · impl: mid (NET-7, NET-9, NET-12) · [📖](checks/boot/boot-1.md) <!-- 21 Oct 2026 -->
- <a id="boot-2" class="berc-in-progress"></a>🛑 `BOOT-2` Strapping pin shared with a signal that another device may drive at reset: a UART bridge on ESP32 GPIO0, a card or display on an i.MX boot config pin, a PHY LED with a pull that changes its mode strap · impl: hard (NET-8, NET-9, NET-10) · [📖](checks/boot/boot-2.md) <!-- 21 Oct 2026 -->
- <a id="boot-3" class="berc-in-progress"></a>🛑 `BOOT-3` Strapping pin pulled to a mode the design does not want (STM32 BOOT0 high boots the ROM, ESP32 GPIO12 high selects 1.8 V flash) · impl: mid (NET-12, CFG-2) · [📖](checks/boot/boot-3.md) <!-- 21 Oct 2026 -->
- <a id="boot-4" class="berc-in-progress"></a>⚠️ `BOOT-4` Boot pin wired but ignored by the factory option bytes or fuses (STM32G0 nBOOT_SEL): a programming step must enable it, say so in the bring-up notes · impl: mid (NET-12, CFG-2) · [📖](checks/boot/boot-4.md) <!-- 21 Oct 2026 -->
- <a id="boot-5" class="berc-in-progress"></a>💡 `BOOT-5` No way to force the ROM bootloader (button, jumper, header pin) on a board updated in the field · impl: mid (NET-12) · [📖](checks/boot/boot-5.md) <!-- 21 Oct 2026 -->
- <a id="boot-6" class="berc-in-progress"></a>🛑 `BOOT-6` ROM bootloader interface not reachable from outside with the firmware dead: behind a hub, mux or shifter that only firmware configures ≈ LOGIC-5 · impl: hard (NET-8, NET-10, NET-12, NET-13) · [📖](checks/boot/boot-6.md) <!-- 21 Oct 2026 -->
- <a id="boot-7" class="berc-in-progress"></a>🛑 `BOOT-7` Boot memory on pins or a bus the ROM cannot boot from (QSPI flash on a non-boot CS, SD on a non-boot SDIO instance), or a flash whose command set the ROM's loader does not support · impl: mid (NET-12) · [📖](checks/boot/boot-7.md) <!-- 21 Oct 2026 -->
- <a id="boot-8" class="berc-done"></a>⚠️ `BOOT-8` Part strapped for a configuration that assumes a controller (a hub strapped for SMBus config powers up with every register at zero): fine only if that controller is always there first · impl: mid (NET-7, CFG-5) · [📖](checks/boot/boot-8.md) <!-- 21 Oct 2026 -->
- <a id="boot-9" class="berc-in-progress"></a>⚠️ `BOOT-9` Strapping pin shared with a peripheral signal without a series resistor between them: the peripheral loads the strap during the latch window, the strap must win · impl: mid (NET-12, IMP-1) · [📖](checks/boot/boot-9.md) <!-- 21 Oct 2026 -->
- <a id="boot-10" class="berc-in-progress"></a>🛑 `BOOT-10` FPGA configuration pins (mode select MSEL/CFG, nCONFIG/PROGRAM_B, nSTATUS/INIT_B, CONF_DONE/DONE, PUDC_B, nCE/nCEO) floating or without the pull-ups and pull-downs the configuration guide requires · impl: mid (NET-7, IMP-10) · [📖](checks/boot/boot-10.md) <!-- 21 Oct 2026 -->
- <a id="boot-11" class="berc-in-progress"></a>⚠️ `BOOT-11` Strapping pin that settles only after the reset releases: a capacitor on it, or on the gate of the transistor that sets it, still holds the other level when the chip reads it · impl: mid (NET-7, NET-12, CFG-5) · [📖](checks/boot/boot-11.md) <!-- 23 Dec 2026 -->

### ⏱️ CLK - Clocks and reset
- <a id="clk-1" class="berc-done"></a>🛑 `CLK-1` MCU with CAN or USB and no crystal · impl: mid (NET-12) · [📖](checks/clk/clk-1.md) <!-- CHK-100 -->
- <a id="clk-2" class="berc-done"></a>⚠️ `CLK-2` HS crystal capacitors should be high frequency rated · impl: mid (netlist (MPN field)) · [📖](checks/clk/clk-2.md) <!-- CHK-79 -->
- <a id="clk-3" class="berc-done"></a>⚠️ `CLK-3` Crystal NC pins may need to go to ground · impl: easy (IMP-1) · [📖](checks/clk/clk-3.md) <!-- CHK-33 -->
- <a id="clk-4" class="berc-done"></a>⚠️ `CLK-4` Crystal pins used as IO: warn about low drive strength · impl: mid (NET-12) · [📖](checks/clk/clk-4.md) <!-- CHK-173 -->
- <a id="clk-5" class="berc-done"></a>⚠️ `CLK-5` No pull-up on a reset_n input · impl: easy (IMP-1, NET-7) · [📖](checks/clk/clk-5.md) <!-- CHK-70; split 21 Oct 2026: CLK-7 -->
- <a id="clk-6" class="berc-done"></a>💡 `CLK-6` Suggest a cap on buttons to reset inputs; note hw debounce in the programmer report · impl: easy (IMP-1, RPT-13) · [📖](checks/clk/clk-6.md) <!-- CHK-133 -->
- <a id="clk-7" class="berc-done"></a>⚠️ `CLK-7` No capacitor on a reset_n input: noise and brown-outs reach it ≈ CLK-6 · impl: easy (IMP-1) · [📖](checks/clk/clk-7.md) <!-- from CLK-5 -->
- <a id="clk-8" class="berc-done"></a>⚠️ `CLK-8` Crystal load capacitors vs the crystal's CL: C1 = C2 ≈ 2·CL − Cstray; far off means the frequency is off or it does not start · impl: mid (NET-7) · [📖](checks/clk/clk-8.md) <!-- 21 Oct 2026 -->
- <a id="clk-9" class="berc-in-progress"></a>⚠️ `CLK-9` Crystal ESR and drive level vs the oscillator: gain margin (gm / gm_crit) under 5, or no series resistor where the drive level is exceeded (ST AN2867) · impl: mid (NET-7) · [📖](checks/clk/clk-9.md) <!-- 21 Oct 2026 -->
- <a id="clk-10" class="berc-done"></a>🛑 `CLK-10` Crystal frequency outside the range the part's oscillator supports · impl: mid (NET-7) · [📖](checks/clk/clk-10.md) <!-- 21 Oct 2026 -->
- <a id="clk-11" class="berc-done"></a>⚠️ `CLK-11` 32.768 kHz crystal with a CL or ESR the low-power oscillator cannot drive · impl: mid (NET-7) · [📖](checks/clk/clk-11.md) <!-- 21 Oct 2026 -->
- <a id="clk-12" class="berc-done"></a>⚠️ `CLK-12` Active oscillator output into a crystal pin without bypass mode or the attenuation the datasheet asks for · impl: mid (NET-7, CFG-2) · [📖](checks/clk/clk-12.md) <!-- 21 Oct 2026 -->
- <a id="clk-13" class="berc-done"></a>🛑 `CLK-13` Oscillator or clock buffer output-enable / standby pin floating · impl: mid (NET-7) · [📖](checks/clk/clk-13.md) <!-- 21 Oct 2026 -->
- <a id="clk-14" class="berc-done"></a>⚠️ `CLK-14` Reset input driven by a push-pull output: fights the debugger, supervisor or button that also drives it; reset lines are open-drain · impl: easy (IMP-1, NET-7) · [📖](checks/clk/clk-14.md) <!-- 21 Oct 2026 -->
- <a id="clk-15" class="berc-done"></a>⚠️ `CLK-15` One reset net shared by the MCU and its peripherals: a debugger reset (or a watchdog) resets the whole board, and peripherals lose configuration on every firmware restart ≈ IO-13 · impl: easy (IMP-1) · [📖](checks/clk/clk-15.md) <!-- 21 Oct 2026 -->
- <a id="clk-16" class="berc-done"></a>⚠️ `CLK-16` RTC in use with VBAT floating, no backup source, or no 32 kHz crystal · impl: mid (NET-12, CFG-2) · [📖](checks/clk/clk-16.md) <!-- 21 Oct 2026 -->
- <a id="clk-17" class="berc-done"></a>💡 `CLK-17` External watchdog with no way to disable it for debugging (jumper, DNM resistor) · impl: mid (NET-7) · [📖](checks/clk/clk-17.md) <!-- 21 Oct 2026 -->
- <a id="clk-18" class="berc-done"></a>💡 `CLK-18` Clock output fanned out to several loads without a buffer or series termination · impl: easy (IMP-1, NET-12) · [📖](checks/clk/clk-18.md) <!-- 21 Oct 2026 -->
- <a id="clk-19" class="berc-in-progress"></a>⚠️ `CLK-19` Crystal tolerance vs the interface that uses it: USB HS ±500 ppm, Ethernet ±50 ppm, BLE ±50 ppm or tighter, CAN FD per bit rate · impl: mid (NET-12, CFG-2) · [📖](checks/clk/clk-19.md) <!-- 21 Oct 2026 -->

## Interfaces

### 🚌 I2C - I2C
- <a id="i2c-1" class="berc-done"></a>🛑 `I2C-1` No pull-ups on an I2C bus · impl: easy (NET-4, NET-5) · [📖](checks/i2c/i2c-1.md) <!-- CHK-20; split 21 Oct 2026: I2C-9, I2C-10 -->
- <a id="i2c-2" class="berc-done"></a>⚠️ `I2C-2` I2C multiple pull-ups · impl: easy (NET-4) · [📖](checks/i2c/i2c-2.md) <!-- CHK-107 -->
- <a id="i2c-3" class="berc-done"></a>🛑 `I2C-3` Pull-up from two series resistors to nowhere (part of I2C-1) · impl: easy (NET-4, NET-10) · [📖](checks/i2c/i2c-3.md) <!-- CHK-162 -->
- <a id="i2c-4" class="berc-done"></a>🛑 `I2C-4` Pull-up to a non-rail net (resistor with only two pins connected)? · impl: easy (NET-4, NET-5) · [📖](checks/i2c/i2c-4.md) <!-- CHK-163 -->
- <a id="i2c-5" class="berc-in-progress"></a>🛑 `I2C-5` I2C address collision (needs addresses in the library, maybe AI can pull them out) · impl: mid (NET-11) · [📖](checks/i2c/i2c-5.md) <!-- CHK-15 -->
- <a id="i2c-6" class="berc-done"></a>💡 `I2C-6` I2C going to a connector that isn't FPC or fine pitch B2B: suggest another interface, keep I2C on board? · impl: mid (NET-4, LIB-2) · [📖](checks/i2c/i2c-6.md) <!-- CHK-99 -->
- <a id="i2c-7" class="berc-done"></a>⚠️ `I2C-7` Series tie resistor on an I2C line too high (over 100 Ω) · impl: easy (NET-4, NET-10) · [📖](checks/i2c/i2c-7.md) <!-- new 5 Oct 2026, found in code -->
- <a id="i2c-8" class="berc-done"></a>⚠️ `I2C-8` Pull-up too weak for the bus speed: Rp > tr_max / (0.847 · Cb), tr (30-70 %) max 1000 ns at 100k, 300 ns at 400k, 120 ns at 1M; Cb estimated from the pins on the net (or a project setting). Measured on a bench: ~135 pF per line, 10k gives 1170 ns (fails 100k), 2.2k 277 ns (meets 400k), 1M needs ≤ 1.05k · impl: mid (NET-4, CFG-2) · [📖](checks/i2c/i2c-8.md) <!-- new 10 Oct 2026 -->
- <a id="i2c-9" class="berc-done"></a>⚠️ `I2C-9` Pull-up value outside the recommended range (2.2k-10k): too strong for the sink current (3 mA, 20 mA in Fm+), too weak for the edges ≈ I2C-8 · impl: easy (NET-4, IMP-6) · [📖](checks/i2c/i2c-9.md) <!-- from I2C-1 -->
- <a id="i2c-10" class="berc-done"></a>⚠️ `I2C-10` SCL and SDA pull-ups of different value · impl: easy (NET-4) · [📖](checks/i2c/i2c-10.md) <!-- from I2C-1 -->
- <a id="i2c-11" class="berc-done"></a>🛑 `I2C-11` I2C device whose supply can be off while the bus is on, without fail-safe (Ioff) inputs: it feeds itself through its ESD diodes and clamps both lines to ~0.6 V, the whole bus is dead ≈ BKF-8 · impl: hard (NET-7, NET-8) · [📖](checks/i2c/i2c-11.md) <!-- 21 Oct 2026 -->
- <a id="i2c-12" class="berc-in-progress"></a>⚠️ `I2C-12` SMBus device on an I2C bus: it times out when the clock drops under 10 kHz or a transfer stalls over 25-35 ms, and its fixed thresholds (0.8 / 2.1 V in SMBus 2.0, 0.8 / 1.35 V in 3.0) do not match I2C's 0.3 / 0.7 VDD on 5 V and 1.8 V buses · impl: mid (CFG-5, CFG-2) · [📖](checks/i2c/i2c-12.md) <!-- 21 Oct 2026 -->
- <a id="i2c-13" class="berc-done"></a>🛑 `I2C-13` Static-offset bus buffers (P82B96, PCA9600, PCA9515 class) in series, or one facing a device with a low VIL: the buffer's ~0.5 V low is never seen as low, the bus locks · impl: mid (CFG-5) · [📖](checks/i2c/i2c-13.md) <!-- 21 Oct 2026 -->
- <a id="i2c-14" class="berc-done"></a>⚠️ `I2C-14` Push-pull auto-direction shifter (TXB010x class) on I2C: its direction sensing fails on open-drain lines and with pull-ups under ~50k. Edge-accelerated open-drain parts (TXS01xx) work but their one-shots can glitch slow edges; a plain open-drain shifter (PCA9306, BSS138 pair) is the safe choice ≈ LVL-11 · impl: mid (CFG-5) · [📖](checks/i2c/i2c-14.md) <!-- 21 Oct 2026 -->
- <a id="i2c-15" class="berc-done"></a>⚠️ `I2C-15` I2C mux or switch whose channels, joined by firmware, carry devices with the same address, or whose summed capacitance exceeds the limit · impl: mid (NET-11, CFG-5) · [📖](checks/i2c/i2c-15.md) <!-- 21 Oct 2026 -->
- <a id="i2c-16" class="berc-done"></a>⚠️ `I2C-16` Device at a reserved address: 0x00-0x07 (general call, CBUS, Hs master codes) or 0x78-0x7F (10-bit prefix, device ID) · impl: mid (NET-11) · [📖](checks/i2c/i2c-16.md) <!-- 21 Oct 2026 -->
- <a id="i2c-17" class="berc-done"></a>🛑 `I2C-17` Address straps (A0-A2, ADDR, SA0) floating: the address is undefined, or read at power-up only · impl: mid (NET-7) · [📖](checks/i2c/i2c-17.md) <!-- 21 Oct 2026 -->
- <a id="i2c-18" class="berc-done"></a>🛑 `I2C-18` Bus segment behind a translator, isolator, buffer or mux with no pull-ups of its own ≈ I2C-1 · impl: easy (NET-4) · [📖](checks/i2c/i2c-18.md) <!-- 21 Oct 2026 -->
- <a id="i2c-19" class="berc-in-progress"></a>⚠️ `I2C-19` Pull-ups of a segment to a rail that can be off while the rest of the bus is on ≈ BKF-12 · impl: hard (NET-4, NET-8) · [📖](checks/i2c/i2c-19.md) <!-- 21 Oct 2026 -->
- <a id="i2c-20" class="berc-in-progress"></a>💡 `I2C-20` Device that stretches the clock for its conversions on a master known not to support stretching (BCM2835 and its errata) · impl: judgement (CFG-5) · [📖](checks/i2c/i2c-20.md) <!-- 21 Oct 2026 -->
- <a id="i2c-21" class="berc-done"></a>⚠️ `I2C-21` Estimated bus capacitance over 400 pF (long cable, many devices): needs a buffer or a slower mode ≈ I2C-8 · impl: mid (NET-4, CFG-2) · [📖](checks/i2c/i2c-21.md) <!-- 21 Oct 2026 -->
- <a id="i2c-22" class="berc-in-progress"></a>💡 `I2C-22` Several masters on one bus: all controllers must support multi-master arbitration, and the firmware must handle bus-busy · impl: mid (NET-7, CFG-5) · [📖](checks/i2c/i2c-22.md) <!-- 21 Oct 2026 -->

### 🔁 SER - UART, SPI, CAN, RS-485, LVDS and whole-bus checks
- <a id="ser-1" class="berc-done"></a>🛑 `SER-1` USART TX connected to TX (not crossed) ≈ MUX-1 · impl: mid (NET-7, NET-12) · [📖](checks/ser/ser-1.md) <!-- CHK-115; split 21 Oct 2026: SER-7, SER-8 -->
- <a id="ser-2" class="berc-done"></a>🛑 `SER-2` SPI CS line grounded: some ICs need it to work · impl: mid (NET-7) · [📖](checks/ser/ser-2.md) <!-- CHK-27 -->
- <a id="ser-3" class="berc-done"></a>⚠️ `SER-3` CAN or RS-485 terminator based on MOSFETs or SSRs · impl: mid (NET-7, NET-10) · [📖](checks/ser/ser-3.md) <!-- CHK-122 -->
- <a id="ser-4" class="berc-in-progress"></a>🛑 `SER-4` LVDS without terminators · impl: mid (NET-7, IMP-10) · [📖](checks/ser/ser-4.md) <!-- CHK-138 -->
- <a id="ser-5" class="berc-done"></a>🛑 `SER-5` Not the whole bus is present, maybe nets shorted out ≈ SER-6 · impl: mid (NET-7, NET-12) · [📖](checks/ser/ser-5.md) <!-- CHK-166 -->
- <a id="ser-6" class="berc-done"></a>🛑 `SER-6` Not the whole bus is connected to a device · impl: mid (NET-7, NET-12) · [📖](checks/ser/ser-6.md) <!-- CHK-164 -->
- <a id="ser-7" class="berc-done"></a>🛑 `SER-7` CAN TX and RX crossed between MCU and transceiver (they are not crossed, unlike UART) · impl: mid (NET-7, NET-12) · [📖](checks/ser/ser-7.md) <!-- from SER-1 -->
- <a id="ser-8" class="berc-done"></a>🛑 `SER-8` UART flow control mis-paired: CTS to CTS, or RTS of one side not to CTS of the other · impl: mid (NET-7, NET-12) · [📖](checks/ser/ser-8.md) <!-- from SER-1 -->
- <a id="ser-9" class="berc-done"></a>🛑 `SER-9` RS-485 bus without termination at both ends (120 Ω) where this board is an end node, or a 120 Ω on a node in the middle; on a bus that leaves the board a single 60 Ω, or a fixed 120 Ω with no stated place · impl: mid (NET-7, CFG-2) · [📖](checks/ser/ser-9.md) <!-- 21 Oct 2026 -->
- <a id="ser-10" class="berc-done"></a>⚠️ `SER-10` RS-485 without fail-safe biasing (A pulled up, B pulled down) on a transceiver without built-in fail-safe: idle bus reads noise · impl: mid (NET-7) · [📖](checks/ser/ser-10.md) <!-- 21 Oct 2026 -->
- <a id="ser-11" class="berc-done"></a>🛑 `SER-11` RS-485 DE / ~RE without a pull to the receive state: the transceiver may drive the bus while the MCU is in reset · impl: mid (NET-7, NET-9) · [📖](checks/ser/ser-11.md) <!-- 21 Oct 2026 -->
- <a id="ser-12" class="berc-in-progress"></a>🛑 `SER-12` RS-485 A/B or CAN H/L swapped against the connector's documented pinout · impl: mid (NET-7, CFG-2) · [📖](checks/ser/ser-12.md) <!-- 21 Oct 2026 -->
- <a id="ser-13" class="berc-done"></a>⚠️ `SER-13` CAN termination wrong for the node's place: none at a bus end, or a 120 Ω on a node in the middle; on a bus that leaves the board a single 60 Ω, or a fixed 120 Ω with no stated place · impl: mid (NET-7, CFG-2) · [📖](checks/ser/ser-13.md) <!-- 21 Oct 2026 -->
- <a id="ser-14" class="berc-done"></a>⚠️ `SER-14` CAN split termination (2 × 60 Ω) without the centre capacitor to ground · impl: easy (netlist) · [📖](checks/ser/ser-14.md) <!-- 21 Oct 2026 -->
- <a id="ser-15" class="berc-done"></a>🛑 `SER-15` CAN transceiver STB, S or EN pin floating: it stays in standby or silent mode · impl: mid (NET-7, NET-9) · [📖](checks/ser/ser-15.md) <!-- 21 Oct 2026 -->
- <a id="ser-16" class="berc-done"></a>⚠️ `SER-16` CAN FD data rate above the transceiver's class (a classic 1 Mbit/s transceiver on a 5 Mbit/s FD bus) · impl: mid (CFG-2) · [📖](checks/ser/ser-16.md) <!-- 21 Oct 2026 -->
- <a id="ser-17" class="berc-done"></a>🛑 `SER-17` Transceiver logic side (VIO) on a different rail than the MCU pins it talks to · impl: mid (NET-5, NET-7) · [📖](checks/ser/ser-17.md) <!-- 21 Oct 2026 -->
- <a id="ser-18" class="berc-in-progress"></a>🛑 `SER-18` SPI chip select shared by two slaves, or a slave whose MISO does not tri-state when deselected on a shared MISO · impl: mid (NET-7) · [📖](checks/ser/ser-18.md) <!-- 21 Oct 2026 -->
- <a id="ser-19" class="berc-done"></a>⚠️ `SER-19` SPI slave CS without a pull-up (flash, sensor, any slave): floats during the host's reset, the slave sees commands in the noise and a second slave answers on a shared MISO · impl: mid (NET-7, NET-9) · [📖](checks/ser/ser-19.md) <!-- 21 Oct 2026 -->
- <a id="ser-20" class="berc-done"></a>🛑 `SER-20` RS-232 levels (±12 V) straight into MCU pins, no transceiver · impl: mid (NET-7, NET-10) · [📖](checks/ser/ser-20.md) <!-- 21 Oct 2026 -->
- <a id="ser-21" class="berc-in-progress"></a>💡 `SER-21` USB-UART bridge RTS / DTR wired to boot and reset for auto-programming, or deliberately not: say which · impl: judgement (NET-7) · [📖](checks/ser/ser-21.md) <!-- 21 Oct 2026 -->
- <a id="ser-22" class="berc-in-progress"></a>💡 `SER-22` 1-Wire with parasitically powered devices and only a weak pull-up: suggest a strong pull-up switch · impl: mid (NET-7, NET-10) · [📖](checks/ser/ser-22.md) <!-- 21 Oct 2026 -->
- <a id="ser-23" class="berc-in-progress"></a>⚠️ `SER-23` RS-485 or CAN node with no ground reference to the bus (no ground wire, no isolation), or its ground tied straight to the remote ground (loop): the standards want a resistor-separated ground or an isolated node ≈ CONN-4 · impl: hard (NET-5) · [📖](checks/ser/ser-23.md) <!-- 21 Oct 2026 -->
- <a id="ser-24" class="berc-done"></a>⚠️ `SER-24` RS-485 unit-load budget exceeded: nodes plus the bias network over 32 UL (256 with 1/8-UL transceivers) · impl: mid (NET-7, CFG-2) · [📖](checks/ser/ser-24.md) <!-- 21 Oct 2026 -->
- <a id="ser-25" class="berc-done"></a>ℹ️ `SER-25` CAN or RS-485 termination on the open contact of a relay that does not latch: it is absent until the board has power · impl: mid (NET-7, NET-10) · [📖](checks/ser/ser-25.md) <!-- 23 Dec 2026 -->

### 🌐 ETH - Ethernet
- <a id="eth-1" class="berc-in-progress"></a>🛑 `ETH-1` Magnetics centre taps terminated for the wrong PHY type (current-mode PHYs want the taps tied to the supply, voltage-mode PHYs want separate taps to ground through capacitors; DP83848C §7.2, KSZ9031 §12), or only two of the four taps terminated on a gigabit design copied from 10/100 · impl: mid (NET-7, NET-5) · [📖](checks/eth/eth-1.md) <!-- 21 Oct 2026 -->
- <a id="eth-2" class="berc-in-progress"></a>⚠️ `ETH-2` RGMII delay: neither the PHY's internal delay strap nor the MAC provides the 2 ns skew, or both do · impl: hard (NET-7, CFG-2) · [📖](checks/eth/eth-2.md) <!-- 21 Oct 2026 -->
- <a id="eth-3" class="berc-done"></a>🛑 `ETH-3` MDIO without a pull-up (1.5k-10k) · impl: easy (NET-5) · [📖](checks/eth/eth-3.md) <!-- 21 Oct 2026 -->
- <a id="eth-4" class="berc-done"></a>⚠️ `ETH-4` PHY address straps unset, two PHYs on one MDIO bus with the same address, or address 0 on a PHY that treats it as broadcast · impl: mid (NET-7) · [📖](checks/eth/eth-4.md) <!-- 21 Oct 2026 -->
- <a id="eth-5" class="berc-in-progress"></a>💡 `ETH-5` Unused pairs and centre taps without Bob Smith termination (75 Ω to a 1 nF 2 kV capacitor to chassis), or with it returned to signal ground, on the PHY side, or through a cap below 2 kV · impl: mid (NET-7, NET-5) · [📖](checks/eth/eth-5.md) <!-- 21 Oct 2026 -->
- <a id="eth-6" class="berc-done"></a>🛑 `ETH-6` RMII REF_CLK direction wrong: both or neither side sources the 50 MHz · impl: mid (NET-7, NET-12) · [📖](checks/eth/eth-6.md) <!-- 21 Oct 2026 -->
- <a id="eth-7" class="berc-done"></a>🛑 `ETH-7` PHY LED pins that double as configuration straps: the LED and its pull set a mode at reset · impl: mid (NET-7) · [📖](checks/eth/eth-7.md) <!-- 21 Oct 2026 -->
- <a id="eth-8" class="berc-in-progress"></a>⚠️ `ETH-8` MDI pair polarity or pair order against the jack's pinout (Auto-MDIX saves pair swaps, not always polarity) · impl: hard (NET-10, NET-7) · [📖](checks/eth/eth-8.md) <!-- 21 Oct 2026 -->
- <a id="eth-9" class="berc-done"></a>⚠️ `ETH-9` PHY crystal tolerance above ±50 ppm · impl: mid (CFG-5, NET-7) · [📖](checks/eth/eth-9.md) <!-- 21 Oct 2026 -->
- <a id="eth-10" class="berc-in-progress"></a>🛑 `ETH-10` PoE powered device without isolation of the PD side, or without the classification resistor · impl: hard (NET-5, NET-7) · [📖](checks/eth/eth-10.md) <!-- 21 Oct 2026 -->
- <a id="eth-11" class="berc-in-progress"></a>💡 `ETH-11` RGMII / RMII lines without the series resistors the PHY's reference design uses · impl: mid (NET-7) · [📖](checks/eth/eth-11.md) <!-- 21 Oct 2026 -->
- <a id="eth-12" class="berc-in-progress"></a>⚠️ `ETH-12` PHY reset released before its clock is stable, or with no pull at all · impl: hard (NET-8, NET-10) · [📖](checks/eth/eth-12.md) <!-- 21 Oct 2026 -->
- <a id="eth-13" class="berc-in-progress"></a>⚠️ `ETH-13` Magnetics not rated for the design: isolation under 1500 Vac, or not PoE-rated where PoE current biases the core · impl: mid (CFG-5) · [📖](checks/eth/eth-13.md) <!-- 21 Oct 2026 -->
- <a id="eth-14" class="berc-in-progress"></a>⚠️ `ETH-14` PHY multi-level strap divider computed without the pin's internal pull (9k-40k, ±25 %), with 5 % resistors, or with a capacitor straight on the strap · impl: mid (NET-7, IMP-6) · [📖](checks/eth/eth-14.md) <!-- 21 Oct 2026 -->

### 💾 MEM - Memory (DDR, eMMC, SD, flash)
- <a id="mem-1" class="berc-done"></a>⚠️ `MEM-1` SD / eMMC CMD and DAT lines without pull-ups (10k-100k) · impl: easy (netlist, NET-5) · [📖](checks/mem/mem-1.md) <!-- CHK-31; split 21 Oct 2026: MEM-3 -->
- <a id="mem-2" class="berc-in-progress"></a>🛑 `MEM-2` DDR pin swap across bytes and other errors · impl: hard (NET-7, NET-10) · [📖](checks/mem/mem-2.md) <!-- CHK-40 -->
- <a id="mem-3" class="berc-in-progress"></a>⚠️ `MEM-3` SD / eMMC CLK with a pull-up, or CD / WP switch pins without one · impl: easy (netlist, NET-5) · [📖](checks/mem/mem-3.md) <!-- from MEM-1 -->
- <a id="mem-4" class="berc-done"></a>🛑 `MEM-4` SPI / QSPI flash WP#, HOLD# or RESET# floating: writes blocked or the part held at random · impl: mid (NET-7) · [📖](checks/mem/mem-4.md) <!-- 21 Oct 2026 -->
- <a id="mem-5" class="berc-in-progress"></a>⚠️ `MEM-5` SD card detect wired to the wrong pins (shell instead of the switch pins, or to ground on a socket that signals to VDD) · impl: mid (NET-7) · [📖](checks/mem/mem-5.md) <!-- 21 Oct 2026 -->
- <a id="mem-6" class="berc-in-progress"></a>🛑 `MEM-6` eMMC VCCQ on a different voltage than the host's IO bank, or RST_n without a pull-up · impl: mid (NET-5, NET-7) · [📖](checks/mem/mem-6.md) <!-- 21 Oct 2026 -->
- <a id="mem-7" class="berc-done"></a>⚠️ `MEM-7` SD host IO voltage vs card mode: UHS needs 1.8 V signalling, a 3.3 V-only host stays at high-speed · impl: mid (NET-5, NET-7, CFG-2) · [📖](checks/mem/mem-7.md) <!-- 21 Oct 2026 -->
- <a id="mem-8" class="berc-done"></a>🛑 `MEM-8` DDR ZQ pin without its 240 Ω to VSS · impl: easy (netlist, IMP-6) · [📖](checks/mem/mem-8.md) <!-- 21 Oct 2026 -->
- <a id="mem-9" class="berc-in-progress"></a>🛑 `MEM-9` DDR VREF (CA, DQ) not at VDD/2, or VTT termination missing on a fly-by topology · impl: mid (NET-5, RPT-6) · [📖](checks/mem/mem-9.md) <!-- 21 Oct 2026 -->
- <a id="mem-10" class="berc-in-progress"></a>⚠️ `MEM-10` DDR RESET_n without a pull-down and CKE without a defined level at power-up · impl: easy (netlist, NET-5) · [📖](checks/mem/mem-10.md) <!-- 21 Oct 2026 -->
- <a id="mem-11" class="berc-done"></a>⚠️ `MEM-11` EEPROM or flash write-protect pin floating · impl: mid (NET-7) · [📖](checks/mem/mem-11.md) <!-- 21 Oct 2026 -->
- <a id="mem-12" class="berc-in-progress"></a>💡 `MEM-12` SD card power not switchable: a card that hangs cannot be re-initialised without a board power cycle ≈ SEQ-3 · impl: hard (NET-5, NET-10) · [📖](checks/mem/mem-12.md) <!-- 21 Oct 2026 -->

### ⚡ HS - High speed
- <a id="hs-1" class="berc-in-progress"></a>🛑 `HS-1` PCIe, DP: correct AC caps present vs connector or onboard IC · impl: mid (NET-7, NET-10) · [📖](checks/hs/hs-1.md) <!-- CHK-104 -->
- <a id="hs-2" class="berc-in-progress"></a>⚠️ `HS-2` Lane swaps, bit swaps: warn to check actual support · impl: mid (NET-7, NET-10) · [📖](checks/hs/hs-2.md) <!-- CHK-105 -->
- <a id="hs-3" class="berc-in-progress"></a>⚠️ `HS-3` Clocked buses where some signals go through dividers or buffers and others don't: delay, setup/hold problems · impl: hard (NET-10) · [📖](checks/hs/hs-3.md) <!-- CHK-43 -->
- <a id="hs-4" class="berc-done"></a>⚠️ `HS-4` Differential asymmetry · impl: easy (netlist) · [📖](checks/hs/hs-4.md) <!-- CHK-190 -->
- <a id="hs-5" class="berc-done"></a>⚠️ `HS-5` Series resistors on USB D+/D− that the transceiver does not ask for, or none where it asks for them · impl: mid (NET-7, NET-10) · [📖](checks/hs/hs-5.md) <!-- CHK-110; split 21 Oct 2026: HS-6 -->
- <a id="hs-6" class="berc-done"></a>⚠️ `HS-6` External D+ pull-up on a USB device that has it built in (or none on one that has not) · impl: mid (NET-7, IMP-9) · [📖](checks/hs/hs-6.md) <!-- from HS-5 -->
- <a id="hs-7" class="berc-in-progress"></a>🛑 `HS-7` USB D+ and D− swapped (by pin name on the part vs the connector) · impl: easy (netlist) · [📖](checks/hs/hs-7.md) <!-- 21 Oct 2026 -->
- <a id="hs-8" class="berc-in-progress"></a>⚠️ `HS-8` Protection device capacitance too high for the data rate (over ~4 pF on USB 2.0 HS, ~1.2 pF on HDMI, ~0.5 pF on USB 3 and PCIe) · impl: mid (NET-7, CFG-2) · [📖](checks/hs/hs-8.md) <!-- 21 Oct 2026 -->
- <a id="hs-9" class="berc-done"></a>💡 `HS-9` Common-mode choke on USB 3 or PCIe lanes: hurts more than it helps at these rates · impl: easy (netlist) · [📖](checks/hs/hs-9.md) <!-- 21 Oct 2026 -->
- <a id="hs-10" class="berc-in-progress"></a>🛑 `HS-10` Differential pair P and N swapped across a connector or between two parts (where the receiver cannot invert polarity) · impl: mid (NET-7, NET-10) · [📖](checks/hs/hs-10.md) <!-- 21 Oct 2026 -->
- <a id="hs-11" class="berc-in-progress"></a>🛑 `HS-11` PCIe sideband missing or unpulled: PERST#, WAKE#, CLKREQ#, REFCLK; PRSNT pins on a card · impl: mid (NET-7, NET-5) · [📖](checks/hs/hs-11.md) <!-- 21 Oct 2026 -->
- <a id="hs-12" class="berc-in-progress"></a>🛑 `HS-12` PCIe, USB 3, SATA TX/RX not crossed between host and device (host TX goes to device RX) · impl: mid (NET-7, NET-10) · [📖](checks/hs/hs-12.md) <!-- 21 Oct 2026 -->
- <a id="hs-13" class="berc-done"></a>🛑 `HS-13` HDMI: +5V not supplied by the source, DDC without level translation and pull-ups, HPD without its pull · impl: mid (NET-7, NET-5, NET-10) · [📖](checks/hs/hs-13.md) <!-- 21 Oct 2026 -->
- <a id="hs-14" class="berc-in-progress"></a>🛑 `HS-14` DisplayPort: AUX pull-up / pull-down pair missing or on the wrong side, HPD, DP_PWR; DP++ dual-mode pins vs native DP · impl: mid (NET-7, NET-10) · [📖](checks/hs/hs-14.md) <!-- 21 Oct 2026 -->
- <a id="hs-15" class="berc-in-progress"></a>🛑 `HS-15` MIPI DSI / CSI lanes with series parts or protection in line: the lanes go straight to the connector · impl: easy (netlist) · [📖](checks/hs/hs-15.md) <!-- 21 Oct 2026 -->
- <a id="hs-16" class="berc-in-progress"></a>🛑 `HS-16` Reference clock coupling vs receiver type: HCSL needs 50 Ω to ground at the source, LVDS 100 Ω across at the receiver, LVPECL its bias; AC coupling only where the receiver self-biases · impl: hard (NET-7, NET-10) · [📖](checks/hs/hs-16.md) <!-- 21 Oct 2026 -->

### 📡 RF - RF
- <a id="rf-1" class="berc-done"></a>⚠️ `RF-1` RF port without tuning network · impl: mid (NET-7) · [📖](checks/rf/rf-1.md) <!-- CHK-72 -->
- <a id="rf-2" class="berc-done"></a>⚠️ `RF-2` RF net to connector without PI network · impl: mid (NET-7) · [📖](checks/rf/rf-2.md) <!-- CHK-180 -->
- <a id="rf-3" class="berc-in-progress"></a>💡 `RF-3` Suggest DC block caps between RF parts · impl: mid (NET-7) · [📖](checks/rf/rf-3.md) <!-- CHK-80 -->
- <a id="rf-4" class="berc-in-progress"></a>💡 `RF-4` Suggest an inline RF test connector · impl: mid (NET-7) · [📖](checks/rf/rf-4.md) <!-- CHK-81 -->
- <a id="rf-5" class="berc-done"></a>🛑 `RF-5` RF switch, LNA or PA control pins floating · impl: mid (NET-7, NET-9) · [📖](checks/rf/rf-5.md) <!-- 21 Oct 2026 -->
- <a id="rf-6" class="berc-done"></a>⚠️ `RF-6` Radio crystal or TCXO tolerance looser than the radio requires (BLE, LoRa, Wi-Fi each have their own) ≈ CLK-19 · impl: mid (CFG-5) · [📖](checks/rf/rf-6.md) <!-- 21 Oct 2026 -->
- <a id="rf-7" class="berc-in-progress"></a>🛑 `RF-7` Module ANT pin wired to an external antenna while the module's onboard antenna is selected (or both) · impl: mid (CFG-5) · [📖](checks/rf/rf-7.md) <!-- 21 Oct 2026 -->
- <a id="rf-8" class="berc-in-progress"></a>🛑 `RF-8` DC present on an RF port that cannot take it (bias tee without a block, a biased antenna into a DC-coupled input) ≈ RF-3 · impl: hard (NET-7, NET-10) · [📖](checks/rf/rf-8.md) <!-- 21 Oct 2026 -->
- <a id="rf-9" class="berc-in-progress"></a>⚠️ `RF-9` Radio with nothing on its RF port (no antenna, connector or load): transmitting into an open can damage the PA · impl: mid (NET-7, NET-10) · [📖](checks/rf/rf-9.md) <!-- 21 Oct 2026 -->

## Connectors

### 🔌 USB - USB and Type-C
- <a id="usb-1" class="berc-done"></a>🛑 `USB-1` Type-C without 5k1 · impl: easy (NET-5, IMP-6) · [📖](checks/usb/usb-1.md) <!-- CHK-86 -->
- <a id="usb-2" class="berc-done"></a>⚠️ `USB-2` No overvoltage protection on Type-C CC and SBU · impl: mid (NET-7, NET-10) · [📖](checks/usb/usb-2.md) <!-- CHK-55 -->
- <a id="usb-3" class="berc-done"></a>⚠️ `USB-3` Directly exposed Type-C SBU: resistance must be over the "safe state" zSBUTermination > 950k · impl: mid (NET-7, IMP-6) · [📖](checks/usb/usb-3.md) <!-- CHK-13 -->
- <a id="usb-4" class="berc-done"></a>⚠️ `USB-4` USB shield not connected, or reaching no ground · impl: easy (netlist) · [📖](checks/usb/usb-4.md) <!-- CHK-38 -->
- <a id="usb-5" class="berc-done"></a>⚠️ `USB-5` USB device: more than 10 µF on VBUS (the host sees a short at attach) · impl: mid (NET-5, NET-10, IMP-6) · [📖](checks/usb/usb-5.md) <!-- CHK-46; split 21 Oct 2026: USB-6 -->
- <a id="usb-6" class="berc-done"></a>⚠️ `USB-6` USB host port with less than 120 µF bulk on VBUS · impl: mid (NET-5, CFG-2, IMP-6) · [📖](checks/usb/usb-6.md) <!-- from USB-5 -->
- <a id="usb-7" class="berc-done"></a>🛑 `USB-7` More than one Rd or Rp source on a CC line: a fixed Rd next to a PD controller's own Rd, or two Rp; two in parallel are out of spec and break PD · impl: mid (NET-7, NET-12, IMP-6) · [📖](checks/usb/usb-7.md) <!-- 21 Oct 2026 -->
- <a id="usb-8" class="berc-in-progress"></a>🛑 `USB-8` CC resistors against the port role: Rp on a sink, Rd on a source, Rp on the receptacle side of a pass-through where the plug side needs it · impl: mid (NET-5, CFG-2, IMP-6) · [📖](checks/usb/usb-8.md) <!-- 21 Oct 2026 -->
- <a id="usb-9" class="berc-done"></a>🛑 `USB-9` CC1 and CC2 tied together on a receptacle: orientation detection and PD are gone, and a cable's VCONN lands on the device · impl: easy (netlist) · [📖](checks/usb/usb-9.md) <!-- 21 Oct 2026 -->
- <a id="usb-10" class="berc-done"></a>🛑 `USB-10` Plug or captive cable with Rd on both CC pins: one is CC, the other is VCONN · impl: easy (IMP-6) · [📖](checks/usb/usb-10.md) <!-- 21 Oct 2026 -->
- <a id="usb-11" class="berc-done"></a>🛑 `USB-11` Type-C receptacle with USB 2.0 wired to one orientation only: A6/B6 and A7/B7 must be joined · impl: easy (netlist) · [📖](checks/usb/usb-11.md) <!-- 21 Oct 2026 -->
- <a id="usb-12" class="berc-in-progress"></a>⚠️ `USB-12` Self-powered USB device without VBUS detection: it must not pull D+ up before VBUS is there · impl: hard (NET-8, NET-12) · [📖](checks/usb/usb-12.md) <!-- 21 Oct 2026 -->
- <a id="usb-13" class="berc-done"></a>🛑 `USB-13` VBUS straight into a sense pin above its rating: a PD-capable VBUS reaches 20 V, a divider is needed · impl: mid (NET-7, CFG-2, RPT-6) · [📖](checks/usb/usb-13.md) <!-- 21 Oct 2026 -->
- <a id="usb-14" class="berc-in-progress"></a>🛑 `USB-14` USB hub configuration straps and upstream VBUS detect not wired per its datasheet (non-removable ports, self/bus powered) · impl: hard (NET-7, CFG-2, CFG-5) · [📖](checks/usb/usb-14.md) <!-- 21 Oct 2026 -->
- <a id="usb-15" class="berc-done"></a>🛑 `USB-15` USB 3 SuperSpeed pairs on a Type-C receptacle without an orientation mux (or a PHY that handles both orientations) · impl: mid (NET-7, NET-10) · [📖](checks/usb/usb-15.md) <!-- 21 Oct 2026 -->
- <a id="usb-16" class="berc-done"></a>🛑 `USB-16` Type-C receptacle with some VBUS or GND pins left unconnected · impl: easy (netlist) · [📖](checks/usb/usb-16.md) <!-- 21 Oct 2026 -->
- <a id="usb-17" class="berc-done"></a>💡 `USB-17` Micro-B / Mini-B ID pin left floating on a port meant to be OTG, or wired on a device-only port · impl: mid (CFG-2, NET-12) · [📖](checks/usb/usb-17.md) <!-- 21 Oct 2026 -->
- <a id="usb-18" class="berc-in-progress"></a>⚠️ `USB-18` CC or SBU protection that clamps inside the normal range (CC sees up to 5.5 V in operation, must clamp before a 20 V VBUS short) or adds more capacitance than cReceiver allows ≈ USB-2 · impl: mid (NET-7, IMP-6) · [📖](checks/usb/usb-18.md) <!-- 21 Oct 2026 -->
- <a id="usb-19" class="berc-done"></a>⚠️ `USB-19` Type-C receptacle variant (6, 12, 16 or 24 pin) without the pins the design needs: SBU or TX/RX for an alternate mode, SuperSpeed pairs for USB 3 · impl: mid (CFG-2, NET-7) · [📖](checks/usb/usb-19.md) <!-- 21 Oct 2026 -->
- <a id="usb-20" class="berc-done"></a>🛑 `USB-20` STM32 UCPD dead-battery pins (DBCC) wired against the port role: open, on another net, strapped low on a sink port or tied to CC on a source-only port ≈ USB-1, USB-8 · impl: mid (NET-5, NET-12) · [📖](checks/usb/usb-20.md) <!-- 7 Dec 2026 -->

### 🔗 CONN - Connector protection and pinout
- <a id="conn-1" class="berc-done"></a>⚠️ `CONN-1` No protection on lines going to connectors · impl: mid (CFG-2, NET-2) · [📖](checks/conn/conn-1.md) <!-- CHK-58 -->
- <a id="conn-2" class="berc-done"></a>💡 `CONN-2` GPIOs going straight to connectors without series protection: 1k on long lines or better · impl: easy (netlist) · [📖](checks/conn/conn-2.md) <!-- CHK-73 -->
- <a id="conn-3" class="berc-done"></a>🛑 `CONN-3` Unipolar protector on a bipolar signal (clamps the negative half) · impl: mid (CFG-2) · [📖](checks/conn/conn-3.md) <!-- CHK-65; split 21 Oct 2026: CONN-9 -->
- <a id="conn-4" class="berc-done"></a>⚠️ `CONN-4` Connector without a ground pin · impl: easy (NET-5) · [📖](checks/conn/conn-4.md) <!-- CHK-93; split 21 Oct 2026: CONN-10 -->
- <a id="conn-5" class="berc-in-progress"></a>⚠️ `CONN-5` High speed on a connector: a ground for each pair · impl: mid (CFG-2, VIEW-10) · [📖](checks/conn/conn-5.md) <!-- CHK-94 -->
- <a id="conn-6" class="berc-in-progress"></a>💡 `CONN-6` Connectors with spare pins: suggest spreading power over more pins; use pin rating and currents if known · impl: mid (CFG-2) · [📖](checks/conn/conn-6.md) <!-- CHK-121 -->
- <a id="conn-7" class="berc-in-progress"></a>💡 `CONN-7` Reverse/flip insertion: with many similar signals, suggest a pinout that avoids power shorts · impl: mid (VIEW-11, CFG-2) · [📖](checks/conn/conn-7.md) <!-- CHK-96 -->
- <a id="conn-8" class="berc-done"></a>🛑 `CONN-8` MicroHDMI wired with the full size HDMI pinout · impl: easy (netlist) · [📖](checks/conn/conn-8.md) <!-- CHK-102 -->
- <a id="conn-9" class="berc-done"></a>⚠️ `CONN-9` Bipolar protector on a unipolar signal: clamps a diode drop later than a unipolar one would · impl: mid (CFG-2) · [📖](checks/conn/conn-9.md) <!-- from CONN-3 -->
- <a id="conn-10" class="berc-done"></a>⚠️ `CONN-10` Many pins and few grounds on a connector: suggest more · impl: easy (NET-5) · [📖](checks/conn/conn-10.md) <!-- from CONN-4 -->
- <a id="conn-11" class="berc-done"></a>⚠️ `CONN-11` Connector pin current rating below the current on that pin · impl: mid (CFG-2) · [📖](checks/conn/conn-11.md) <!-- 21 Oct 2026 -->
- <a id="conn-12" class="berc-done"></a>⚠️ `CONN-12` Connector voltage rating below the net it carries · impl: mid (NET-5, CFG-2) · [📖](checks/conn/conn-12.md) <!-- 21 Oct 2026 -->
- <a id="conn-13" class="berc-done"></a>🛑 `CONN-13` Mating pair pinout not mirrored: board-to-board plug and receptacle, or two boards joined by an FPC, both drawn from the same side · impl: hard (NET-13, VIEW-10) · [📖](checks/conn/conn-13.md) <!-- 21 Oct 2026 -->
- <a id="conn-14" class="berc-done"></a>🛑 `CONN-14` FPC / FFC contact side (top or bottom) and pin order vs the cable: a same-side cable reverses the pin order · impl: hard (NET-13, VIEW-10) · [📖](checks/conn/conn-14.md) <!-- 21 Oct 2026 -->
- <a id="conn-15" class="berc-done"></a>⚠️ `CONN-15` Debug header pinout against the standard it claims (ARM 10-pin SWD, 20-pin JTAG, Tag-Connect) ≈ LIB-2 · impl: mid (CFG-2) · [📖](checks/conn/conn-15.md) <!-- 21 Oct 2026 -->
- <a id="conn-16" class="berc-done"></a>⚠️ `CONN-16` Connector shell or mounting pins left floating without a decision (ground, chassis, or isolated) · impl: easy (netlist) · [📖](checks/conn/conn-16.md) <!-- 21 Oct 2026 -->
- <a id="conn-17" class="berc-done"></a>⚠️ `CONN-17` Two identical connectors on one board with incompatible pinouts: a cable fits the wrong one · impl: easy (NET-5) · [📖](checks/conn/conn-17.md) <!-- 21 Oct 2026 -->
- <a id="conn-18" class="berc-done"></a>💡 `CONN-18` Power and ground on adjacent pins where a tilted insertion shorts them; prefer a signal or a gap between · impl: mid (VIEW-11, NET-5) · [📖](checks/conn/conn-18.md) <!-- 21 Oct 2026 -->
- <a id="conn-19" class="berc-done"></a>⚠️ `CONN-19` High voltage and logic on adjacent pins of one connector: creepage and a wrong-pin fault reach the logic · impl: mid (NET-5, VIEW-11) · [📖](checks/conn/conn-19.md) <!-- 21 Oct 2026 -->
- <a id="conn-20" class="berc-in-progress"></a>⚠️ `CONN-20` Exposed metal a user can touch (connector shells, button frames, card housings, pot shafts) with no ESD path to chassis or ground · impl: judgement (CFG-2) · [📖](checks/conn/conn-20.md) <!-- 21 Oct 2026 -->

## Analog, ratings and errata

### 📈 ANA - Analog and sensing
- <a id="ana-1" class="berc-done"></a>⚠️ `ANA-1` ADC input from a high impedance source without buffer · impl: mid (NET-7, NET-12, RPT-6) · [📖](checks/ana/ana-1.md) <!-- CHK-114 -->
- <a id="ana-2" class="berc-in-progress"></a>⚠️ `ANA-2` Sensitive signals (ADC, high impedance) next to high speed ones on a part (by pin or ball number) · impl: mid (NET-7, NET-12) · [📖](checks/ana/ana-2.md) <!-- CHK-113 -->
- <a id="ana-3" class="berc-done"></a>💡 `ANA-3` Shunt lines to the amplifier without a filter · impl: easy (netlist) · [📖](checks/ana/ana-3.md) <!-- CHK-98 -->
- <a id="ana-4" class="berc-done"></a>💡 `ANA-4` Current sense resistor straight to ground or power: suggest net ties · impl: easy (NET-5) · [📖](checks/ana/ana-4.md) <!-- CHK-128 -->
- <a id="ana-5" class="berc-done"></a>⚠️ `ANA-5` Reference or bias input (REF, VBIAS) fed from a divider: divider impedance vs the pin's input current shifts the reference · impl: mid (NET-7, RPT-6) · [📖](checks/ana/ana-5.md) <!-- 21 Oct 2026 -->
- <a id="ana-6" class="berc-in-progress"></a>🛑 `ANA-6` Op-amp input common-mode range vs the signal: a signal at a rail on a non-rail-to-rail input · impl: hard (NET-7, NET-10, CFG-2, RPT-10) · [📖](checks/ana/ana-6.md) <!-- 21 Oct 2026 -->
- <a id="ana-7" class="berc-in-progress"></a>⚠️ `ANA-7` Op-amp output swing vs what the next stage needs: an output expected at 0 V on a single-supply part that stops 50 mV short · impl: hard (NET-7, NET-10, RPT-10) · [📖](checks/ana/ana-7.md) <!-- 21 Oct 2026 -->
- <a id="ana-8" class="berc-in-progress"></a>⚠️ `ANA-8` Op-amp input driven beyond its supply with no series resistance: phase reversal on older parts, damage on all · impl: mid (NET-5, CFG-2) · [📖](checks/ana/ana-8.md) <!-- 21 Oct 2026 -->
- <a id="ana-9" class="berc-done"></a>⚠️ `ANA-9` Op-amp driving a capacitive load (an ADC input, a long line) without an isolation resistor · impl: mid (NET-7) · [📖](checks/ana/ana-9.md) <!-- 21 Oct 2026 -->
- <a id="ana-10" class="berc-done"></a>🛑 `ANA-10` Op-amp with no feedback path, or feedback into the non-inverting input (a comparator by accident) · impl: easy (netlist) · [📖](checks/ana/ana-10.md) <!-- 21 Oct 2026 -->
- <a id="ana-11" class="berc-done"></a>⚠️ `ANA-11` Unused op-amp channel left floating: wire it as a buffer to mid-rail or ground · impl: easy (netlist) · [📖](checks/ana/ana-11.md) <!-- 21 Oct 2026 -->
- <a id="ana-12" class="berc-done"></a>💡 `ANA-12` Comparator on a slow or noisy signal without hysteresis · impl: easy (netlist) · [📖](checks/ana/ana-12.md) <!-- 21 Oct 2026 -->
- <a id="ana-13" class="berc-done"></a>🛑 `ANA-13` ADC input range exceeded without scaling (a 5 V signal into a 3.3 V ADC) ≈ LVL-10 · impl: mid (NET-5, NET-12, RPT-6, CFG-2) · [📖](checks/ana/ana-13.md) <!-- 21 Oct 2026 -->
- <a id="ana-14" class="berc-done"></a>🛑 `ANA-14` Current sense amplifier common-mode rating below the bus it sits on (a 26 V part on 48 V) · impl: mid (NET-5, NET-7) · [📖](checks/ana/ana-14.md) <!-- 21 Oct 2026 -->
- <a id="ana-15" class="berc-done"></a>⚠️ `ANA-15` Sense gain times shunt drop saturates below the current that must be measured, or wastes most of the ADC range · impl: mid (RPT-11, CFG-2) · [📖](checks/ana/ana-15.md) <!-- 21 Oct 2026 -->
- <a id="ana-16" class="berc-done"></a>⚠️ `ANA-16` Gain or filter resistors far outside the sane range for the op-amp (10 Ω loading the output, 10 MΩ against bias current) · impl: easy (netlist) · [📖](checks/ana/ana-16.md) <!-- 21 Oct 2026 -->
- <a id="ana-17" class="berc-done"></a>💡 `ANA-17` Thermistor or sensor divider referenced to VDD while the ADC uses a separate reference (or the reverse): the ratio drifts with the rail · impl: mid (NET-5, NET-12, IMP-9) · [📖](checks/ana/ana-17.md) <!-- 21 Oct 2026 -->
- <a id="ana-18" class="berc-in-progress"></a>💡 `ANA-18` No anti-aliasing filter before an ADC on a noisy or fast source · impl: judgement (NET-12) · [📖](checks/ana/ana-18.md) <!-- 21 Oct 2026 -->
- <a id="ana-19" class="berc-in-progress"></a>⚠️ `ANA-19` DAC output into a load it cannot drive (low impedance, capacitance) without a buffer · impl: mid (NET-12, IMP-9) · [📖](checks/ana/ana-19.md) <!-- 21 Oct 2026 -->
- <a id="ana-20" class="berc-done"></a>🛑 `ANA-20` Analog input (ADC, comparator, op-amp) above VDDA + 0.3 V, also on a 5 V-tolerant pin: tolerance is for the digital input, the analog path has its own diodes ≈ LVL-10, ≈ ANA-13 · impl: mid (NET-5, NET-7, NET-12, CFG-2) · [📖](checks/ana/ana-20.md) <!-- 21 Oct 2026 -->
- <a id="ana-21" class="berc-done"></a>🛑 `ANA-21` AC-coupled (or transformer-coupled) amplifier input with no DC return path for the bias current: the coupling capacitor charges until the amplifier saturates, hours later · impl: easy (netlist) · [📖](checks/ana/ana-21.md) <!-- 21 Oct 2026; ADI AN-937 -->
- <a id="ana-22" class="berc-done"></a>💡 `ANA-22` Mid-rail bias divider without a capacitor to ground: the supply noise rides on the bias · impl: easy (NET-5) · [📖](checks/ana/ana-22.md) <!-- 21 Oct 2026 -->
- <a id="ana-23" class="berc-in-progress"></a>⚠️ `ANA-23` Sense path from a shunt through a copper trace or a part with high TCR (copper is 3900 ppm/°C), or sense lines taken from the power pads instead of Kelvin points ≈ ANA-4 · impl: hard (NET-10, TOOL-2) · [📖](checks/ana/ana-23.md) <!-- 21 Oct 2026 -->
- <a id="ana-24" class="berc-planned"></a>⚠️ `ANA-24` Weakest link along a chain (signal, reference, power or clock path: reference → buffer → ADC, sensor → amp → filter → ADC, LDO → reference → DAC, oscillator → PLL → converter) whose noise, offset, drift, accuracy, bandwidth, jitter, PSRR or leakage swamps what a precise part of the chain delivers; figures from part data, combined by the class figure table, no pair-specific rules ≈ PAS-40, BOM-19 · impl: hard (NET-5, NET-10, NET-25, CFG-5, CFG-8) · [📖](checks/ana/ana-24.md) <!-- 23 Oct 2026 -->
- <a id="ana-25" class="berc-planned"></a>💡 `ANA-25` Over-specified part a chain cannot use: its contribution on every figure it is graded on is negligible against the rest of the chain or below what the sink resolves (lost cost) ≈ PAS-41, BOM-19 · impl: hard (NET-5, NET-10, NET-25, CFG-5, CFG-8) · [📖](checks/ana/ana-25.md) <!-- 23 Oct 2026 -->
- <a id="ana-26" class="berc-in-progress"></a>🛑 `ANA-26` Signal on an analog switch or mux pin (COM, NO, NC, S, D, X, Y, Z, D±) beyond the switch's supply: its ESD diodes conduct, back-power the switch and leak into the other channels; tolerant and USB switches below their supply only ≈ ANA-20, BKF-7 · impl: mid (NET-5, NET-10, CFG-2) · [📖](checks/ana/ana-26.md) <!-- 7 Dec 2026 -->

### 🌡️ RATE - Ratings and derating
- <a id="rate-1" class="berc-done"></a>⚠️ `RATE-1` Capacitor voltage rating margins · impl: mid (NET-5, CFG-2, CFG-9) · [📖](checks/rate/rate-1.md) <!-- CHK-29 -->
- <a id="rate-2" class="berc-done"></a>⚠️ `RATE-2` Resistor power rating · impl: mid (NET-5, CFG-2, CFG-9) · [📖](checks/rate/rate-2.md) <!-- CHK-6; split 21 Oct 2026: RATE-9 -->
- <a id="rate-3" class="berc-in-progress"></a>⚠️ `RATE-3` Shunt power ratings · impl: mid (CFG-2, CFG-5) · [📖](checks/rate/rate-3.md) <!-- CHK-7 -->
- <a id="rate-4" class="berc-done"></a>⚠️ `RATE-4` MOSFET Vds rating · impl: mid (NET-5, CFG-5, LIB-3) · [📖](checks/rate/rate-4.md) <!-- CHK-217 -->
- <a id="rate-5" class="berc-in-progress"></a>⚠️ `RATE-5` MOSFET power dissipation estimate · impl: hard (CFG-2, CFG-5, RPT-4) · [📖](checks/rate/rate-5.md) <!-- CHK-8 -->
- <a id="rate-6" class="berc-in-progress"></a>⚠️ `RATE-6` LDO current rating, when power draw is known · impl: mid (RPT-2, CFG-2, CFG-5) · [📖](checks/rate/rate-6.md) <!-- CHK-16 -->
- <a id="rate-7" class="berc-in-progress"></a>⚠️ `RATE-7` LED brightness estimate: warn if too bright · impl: mid (NET-5, CFG-5) · [📖](checks/rate/rate-7.md) <!-- CHK-185; split 21 Oct 2026: RATE-10 -->
- <a id="rate-8" class="berc-in-progress"></a>⚠️ `RATE-8` Temperature ranges that make no sense, e.g. X7R caps but 85 °C ICs · impl: mid (CFG-5, CFG-2) · [📖](checks/rate/rate-8.md) <!-- CHK-47 -->
- <a id="rate-9" class="berc-done"></a>⚠️ `RATE-9` Resistor voltage rating (high voltage dividers, a single 0402 across 100 V) · impl: mid (NET-5, CFG-2, CFG-9) · [📖](checks/rate/rate-9.md) <!-- from RATE-2 -->
- <a id="rate-10" class="berc-done"></a>⚠️ `RATE-10` LED current above its maximum forward current ≈ RATE-7 · impl: mid (NET-5, CFG-5) · [📖](checks/rate/rate-10.md) <!-- from RATE-7 -->
- <a id="rate-11" class="berc-done"></a>🛑 `RATE-11` Supply pin voltage outside the part's operating range or above its absolute maximum (a 3.3 V rail into a 1.8 V-only part) · impl: mid (NET-5, NET-7, CFG-5) · [📖](checks/rate/rate-11.md) <!-- 21 Oct 2026 -->
- <a id="rate-12" class="berc-done"></a>🛑 `RATE-12` Regulator input above its maximum Vin (24 V into a 6 V LDO) · impl: mid (NET-5, CFG-2, CFG-5) · [📖](checks/rate/rate-12.md) <!-- 21 Oct 2026 -->
- <a id="rate-13" class="berc-done"></a>⚠️ `RATE-13` Diode forward current or reverse voltage vs the circuit (a 20 V Schottky on a 24 V rail, a 200 mA diode in a 1 A path) · impl: mid (NET-5, CFG-2, CFG-5) · [📖](checks/rate/rate-13.md) <!-- 21 Oct 2026 -->
- <a id="rate-14" class="berc-done"></a>⚠️ `RATE-14` TVS clamping voltage above the absolute maximum of the pin it protects ≈ PIN-9 · impl: mid (NET-7, CFG-5) · [📖](checks/rate/rate-14.md) <!-- 21 Oct 2026 -->
- <a id="rate-15" class="berc-done"></a>🛑 `RATE-15` Inductor saturation current below the peak current of its converter (Iout plus half the ripple) · impl: mid (CFG-2, CFG-9, RPT-3) · [📖](checks/rate/rate-15.md) <!-- 21 Oct 2026 -->
- <a id="rate-16" class="berc-in-progress"></a>⚠️ `RATE-16` Ceramic capacitor DC-bias derating ignored: effective capacitance at the working voltage below what the circuit needs · impl: mid (CFG-5, RPT-1) · [📖](checks/rate/rate-16.md) <!-- 21 Oct 2026 -->
- <a id="rate-17" class="berc-in-progress"></a>⚠️ `RATE-17` Electrolytic or tantalum without voltage derating (50 % for tantalum), or tantalum on a low-impedance rail without surge limiting · impl: mid (NET-5, CFG-5) · [📖](checks/rate/rate-17.md) <!-- 21 Oct 2026 -->
- <a id="rate-18" class="berc-in-progress"></a>⚠️ `RATE-18` Relay, solenoid or motor current above its driver's rating (BJT Ic, driver IC, GPIO) · impl: mid (CFG-5, CFG-2, NET-10) · [📖](checks/rate/rate-18.md) <!-- 21 Oct 2026 -->
- <a id="rate-19" class="berc-done"></a>⚠️ `RATE-19` Parts on a PD-capable VBUS rated below 22 V: the port can negotiate 20 V · impl: mid (NET-5, CFG-2, CFG-5) · [📖](checks/rate/rate-19.md) <!-- 21 Oct 2026 -->
- <a id="rate-20" class="berc-in-progress"></a>⚠️ `RATE-20` Bus termination resistors not rated for a bus fault (RS-485 or CAN shorted to the supply) · impl: mid (CFG-2, CFG-5) · [📖](checks/rate/rate-20.md) <!-- 21 Oct 2026 -->
- <a id="rate-21" class="berc-done"></a>⚠️ `RATE-21` Linear regulator dissipation (Vin − Vout) × Iout vs its package (a SOT-23 at 200 °C/W does not do 0.3 W) ≈ RATE-6 · impl: mid (RPT-2, CFG-2, CFG-5) · [📖](checks/rate/rate-21.md) <!-- 21 Oct 2026 -->
- <a id="rate-22" class="berc-done"></a>⚠️ `RATE-22` Zener power at the maximum current its series resistor allows · impl: mid (NET-5, CFG-2, CFG-5) · [📖](checks/rate/rate-22.md) <!-- 21 Oct 2026 -->
- <a id="rate-23" class="berc-in-progress"></a>⚠️ `RATE-23` Optocoupler LED current vs its CTR at the load: not enough drive, or over its maximum · impl: mid (NET-5, NET-7, CFG-5) · [📖](checks/rate/rate-23.md) <!-- 21 Oct 2026 -->
- <a id="rate-24" class="berc-done"></a>⚠️ `RATE-24` LED reverse voltage exceeded (LEDs across AC or a reversed supply) · impl: mid (NET-5, CFG-5) · [📖](checks/rate/rate-24.md) <!-- 21 Oct 2026 -->
- <a id="rate-25" class="berc-in-progress"></a>⚠️ `RATE-25` Capacitor ripple current rating (at the frequency and temperature) below the RMS current it carries: converter input and output, PFC bulk, snubber · impl: mid (CFG-5, CFG-7, RPT-3) · [📖](checks/rate/rate-25.md) <!-- 23 Oct 2026 -->
- <a id="rate-26" class="berc-in-progress"></a>⚠️ `RATE-26` Electrolytic (wet, polymer, hybrid) lifetime at the board's ambient plus ripple self-heating below the product's life · impl: hard (CFG-2, CFG-5, CFG-7, RPT-3, RPT-26) · [📖](checks/rate/rate-26.md) <!-- 23 Oct 2026 -->
- <a id="rate-27" class="berc-in-progress"></a>⚠️ `RATE-27` Resistor pulse energy above its pulse rating (pre-charge, inrush limiter, capacitor discharge, gate, snubber, surge) ≈ PAS-19 · impl: mid (NET-23, CFG-5, CFG-7, RPT-26) · [📖](checks/rate/rate-27.md) <!-- 23 Oct 2026 -->
- <a id="rate-28" class="berc-in-progress"></a>⚠️ `RATE-28` Inductor RMS current above its thermal (Irms) rating, or ambient plus temperature rise above its maximum part temperature ≈ RATE-15 · impl: mid (CFG-2, CFG-5, CFG-7, RPT-3) · [📖](checks/rate/rate-28.md) <!-- 23 Oct 2026 -->
- <a id="rate-29" class="berc-in-progress"></a>⚠️ `RATE-29` Zero-ohm jumper or bridge carrying more than its current rating (0402: 1 A) · impl: mid (NET-5, CFG-2, CFG-7, RPT-2) · [📖](checks/rate/rate-29.md) <!-- 23 Oct 2026 -->
- <a id="rate-30" class="berc-in-progress"></a>⚠️ `RATE-30` Film capacitor dV/dt rating below the circuit's slew (snubber, resonant, pulse discharge) ≈ PAS-12 · impl: mid (NET-23, CFG-5, CFG-7, RPT-3) · [📖](checks/rate/rate-30.md) <!-- 23 Oct 2026 -->
- <a id="rate-31" class="berc-done"></a>⚠️ `RATE-31` Capacitors in series (supercapacitors, electrolytics) without voltage balancing: leakage mismatch puts most of the voltage on one · impl: mid (NET-5, CFG-5, CFG-7) · [📖](checks/rate/rate-31.md) <!-- 23 Oct 2026 -->

### 🧲 PAS - Passive selection: technology vs where it sits
- <a id="pas-1" class="berc-in-progress"></a>⚠️ `PAS-1` Passive on a pin does not meet the selection its datasheet states (technology, dielectric, ESR window, tolerance, TCR, termination) where no more specific check covers the parameter ≈ DEC-5, ≈ RAIL-8 · impl: mid (CFG-5, CFG-6, NET-23) · [📖](checks/pas/pas-1.md) <!-- 23 Oct 2026 -->
- <a id="pas-2" class="berc-in-progress"></a>⚠️ `PAS-2` Capacitor leakage on a current-set or reference pin (LT3045, LT3042, LT3094, LT3080 SET): at the pin's voltage and the hottest ambient, leakage over the set current shifts the output beyond its budget (a quarter of the part's own set-current error: 500 nA on an LT3045, whose ISET is 98 to 102 µA over temperature); polymer, wet aluminium and tantalum specify microamps · impl: mid (NET-7, NET-23, NET-24, CFG-5, CFG-7, RPT-26) · [📖](checks/pas/pas-2.md) <!-- 23 Oct 2026; LT3045 SET -->
- <a id="pas-3" class="berc-in-progress"></a>🛑 `PAS-3` Capacitor leakage comparable to the charge current of a soft-start, tracking or timing pin (1 µA SS source, microamp electrolytic): the ramp stalls and the output never comes up · impl: mid (NET-7, NET-23, NET-24, CFG-5, RPT-26) · [📖](checks/pas/pas-3.md) <!-- 23 Oct 2026; ADP7118 SS -->
- <a id="pas-4" class="berc-in-progress"></a>⚠️ `PAS-4` Hold-up or backup capacitor (RTC supercap, memory hold-up, sample-and-hold) whose own leakage is comparable to the load it holds · impl: mid (NET-7, NET-23, NET-24, CFG-2, RPT-26) · [📖](checks/pas/pas-4.md) <!-- 23 Oct 2026 -->
- <a id="pas-5" class="berc-in-progress"></a>⚠️ `PAS-5` Resistors above about 1 MΩ in a precision divider or bias network: board leakage, humidity, high-value TCR and the pin's input current dominate ≈ ANA-5, ≈ IO-17 · impl: mid (NET-7, NET-23, CFG-2, RPT-6) · [📖](checks/pas/pas-5.md) <!-- 23 Oct 2026 -->
- <a id="pas-6" class="berc-in-progress"></a>⚠️ `PAS-6` Class 2 or 3 ceramic where the capacitance sets a frequency, time or corner that must hold (RC timers, RT/CT, PLL loop filters, active filters, integrators): temperature, bias, AC level and ageing move it by tens of percent ≈ CLK-2 · impl: mid (NET-7, NET-23, NET-24, CFG-7) · [📖](checks/pas/pas-6.md) <!-- 23 Oct 2026 -->
- <a id="pas-7" class="berc-in-progress"></a>⚠️ `PAS-7` Class 2 ceramic in an audio or precision analog signal path (coupling, gain setting, filter, feedback): its voltage-dependent capacitance distorts · impl: mid (NET-7, NET-23, NET-24, CFG-2) · [📖](checks/pas/pas-7.md) <!-- 23 Oct 2026 -->
- <a id="pas-8" class="berc-in-progress"></a>⚠️ `PAS-8` Piezoelectric (class 2 or 3) ceramic on a low-noise, high-impedance node (LDO SET, NR, BYP, reference filter, PLL loop filter) on a board whose intent says it vibrates: hundreds of µV of noise on an LT3045 · impl: mid (NET-7, NET-23, NET-24, CFG-2) · [📖](checks/pas/pas-8.md) <!-- 23 Oct 2026; LT3045 -->
- <a id="pas-9" class="berc-in-progress"></a>💡 `PAS-9` Passive that sings: class 2 MLCC or open-core inductor with audio-band excitation (PFM or burst mode, PWM below 20 kHz, class-D, pulsed loads); a warning on a board whose intent is audio · impl: mid (NET-7, NET-23, NET-24, CFG-2, CFG-5) · [📖](checks/pas/pas-9.md) <!-- 23 Oct 2026 -->
- <a id="pas-10" class="berc-in-progress"></a>⚠️ `PAS-10` Dielectric absorption where a capacitor must forget its past voltage (sample-and-hold, integrator reset, peak detector, charge measurement): class 2 ceramic, tantalum, electrolytic · impl: mid (NET-7, NET-23, NET-24) · [📖](checks/pas/pas-10.md) <!-- 23 Oct 2026 -->
- <a id="pas-11" class="berc-in-progress"></a>💡 `PAS-11` Class 3 dielectric (Y5V, Z5U) where capacitance matters: a fifth of nominal at temperature and bias ≈ RATE-16 · impl: mid (NET-24, CFG-7) · [📖](checks/pas/pas-11.md) <!-- 23 Oct 2026 -->
- <a id="pas-12" class="berc-in-progress"></a>⚠️ `PAS-12` Class 2 ceramic or polyester film in a high-dV/dt or high-AC-current position (RC snubber, resonant tank, class-D filter, capacitive dropper): losses heat it and its value moves ≈ RATE-25, RATE-30 · impl: mid (NET-6, NET-23, NET-24) · [📖](checks/pas/pas-12.md) <!-- 23 Oct 2026 -->
- <a id="pas-13" class="berc-in-progress"></a>⚠️ `PAS-13` Switching regulator output capacitor technology not what its compensation assumes (all-ceramic on an ESR-zero design, or high-ESR bulk on a part made for ceramics) ≈ RAIL-8 · impl: mid (NET-6, NET-7, NET-23, NET-24, CFG-5, CFG-6) · [📖](checks/pas/pas-13.md) <!-- 23 Oct 2026 -->
- <a id="pas-14" class="berc-in-progress"></a>⚠️ `PAS-14` Wet aluminium electrolytic on a board whose ambient intent reaches the cold: ESR 10 to 100 times higher at the series' lowest temperature, bulk and hold-up fail · impl: mid (NET-23, NET-24, CFG-2, CFG-7) · [📖](checks/pas/pas-14.md) <!-- 23 Oct 2026 -->
- <a id="pas-15" class="berc-in-progress"></a>⚠️ `PAS-15` Polarized capacitor where the voltage across it can reverse or is AC (coupling between nets whose order changes, bipolar signals) ≈ DEC-12 · impl: mid (NET-5, NET-10, NET-24, CFG-2) · [📖](checks/pas/pas-15.md) <!-- 23 Oct 2026 -->
- <a id="pas-16" class="berc-in-progress"></a>⚠️ `PAS-16` Cable-fed or hot-plugged power input with only low-ESR ceramics and no damping: the cable's inductance rings them up to twice the input voltage ≈ PIN-14 · impl: mid (NET-5, NET-23, NET-24, CFG-2) · [📖](checks/pas/pas-16.md) <!-- 23 Oct 2026; LT AN88 -->
- <a id="pas-17" class="berc-in-progress"></a>⚠️ `PAS-17` Large MLCC (1206 and up) across a battery or an unfused high-energy input with standard termination: a flex crack shorts the source · impl: mid (NET-5, NET-23, NET-24, CFG-7) · [📖](checks/pas/pas-17.md) <!-- 23 Oct 2026 -->
- <a id="pas-18" class="berc-done"></a>⚠️ `PAS-18` Silver thick-film resistors (not anti-sulfur) on a board whose environment intent has sulfur: they corrode open in the field · impl: mid (NET-24, CFG-2, CFG-7) · [📖](checks/pas/pas-18.md) <!-- 23 Oct 2026 -->
- <a id="pas-19" class="berc-in-progress"></a>⚠️ `PAS-19` Thin-film or small thick-film resistor where pulses or ESD arrive (series resistor on a connector line, inrush limiter, discharge path, snubber) ≈ RATE-27 · impl: mid (NET-7, NET-23, NET-24, CFG-7) · [📖](checks/pas/pas-19.md) <!-- 23 Oct 2026 -->
- <a id="pas-20" class="berc-in-progress"></a>💡 `PAS-20` Consumer-grade passives (no AEC-Q200): a warning on a board whose intent is automotive, a suggestion on an industrial or harsh one · impl: mid (NET-24, CFG-2, CFG-7) · [📖](checks/pas/pas-20.md) <!-- 23 Oct 2026 -->
- <a id="pas-21" class="berc-in-progress"></a>🛑 `PAS-21` Capacitor across mains (X class) or across an isolation barrier to protective earth or a touchable side (Y class) that is not safety rated ≈ GND-2, ≈ GND-6 · impl: mid (NET-5, NET-23, NET-24, CFG-2) · [📖](checks/pas/pas-21.md) <!-- 23 Oct 2026 -->
- <a id="pas-22" class="berc-in-progress"></a>⚠️ `PAS-22` Precision resistor (current-set RSET, reference or feedback divider, gain, bridge) whose drift over temperature and life exceeds the role's budget, or a ratio of two technologies ≈ BOM-16 · impl: mid (NET-7, NET-23, NET-24, CFG-2, RPT-26) · [📖](checks/pas/pas-22.md) <!-- 23 Oct 2026; LT3045 RSET -->
- <a id="pas-23" class="berc-in-progress"></a>⚠️ `PAS-23` Thick-film resistors in a high-voltage measuring divider: the voltage coefficient adds an error that grows with the voltage ≈ RATE-9 · impl: mid (NET-5, NET-23, NET-24, RPT-6) · [📖](checks/pas/pas-23.md) <!-- 23 Oct 2026 -->
- <a id="pas-24" class="berc-planned"></a>⚠️ `PAS-24` Resistor whose current noise (noise index × the DC across it) exceeds its share of the noise budget of the part it serves (reference divider, sensor or bridge bias, gain network of a DC-coupled amplifier): thick film, carbon or metal oxide where thin film was needed ≈ ANA-24 · impl: mid (NET-5, NET-7, NET-23, NET-24, CFG-2, CFG-5, CFG-7, CFG-8) · [📖](checks/pas/pas-24.md) <!-- 23 Oct 2026; generic by noise index 3 Nov 2026 -->
- <a id="pas-25" class="berc-in-progress"></a>⚠️ `PAS-25` Current-sense shunt whose technology limits the accuracy: a thick-film chip, or a two-terminal part below about 10 mΩ ≈ ANA-4, ANA-23, RATE-3 · impl: mid (NET-23, NET-24, RPT-11) · [📖](checks/pas/pas-25.md) <!-- 23 Oct 2026 -->
- <a id="pas-26" class="berc-in-progress"></a>⚠️ `PAS-26` Wirewound resistor where its inductance matters (gate resistor, snubber, fast current sense, RF) · impl: mid (NET-7, NET-23, NET-24) · [📖](checks/pas/pas-26.md) <!-- 23 Oct 2026 -->
- <a id="pas-27" class="berc-done"></a>⚠️ `PAS-27` Resistor array whose elements sit at potentials beyond its element-to-element rating, or mix power and precision elements · impl: mid (NET-5, NET-23, NET-24) · [📖](checks/pas/pas-27.md) <!-- 23 Oct 2026 -->
- <a id="pas-28" class="berc-in-progress"></a>⚠️ `PAS-28` NTC thermistor biased so its self-heating (power over the dissipation constant) exceeds the measurement's accuracy · impl: mid (NET-5, NET-23, CFG-5, RPT-6) · [📖](checks/pas/pas-28.md) <!-- 23 Oct 2026 -->
- <a id="pas-29" class="berc-in-progress"></a>💡 `PAS-29` NTC inrush limiter without a bypass, or on a supply that restarts within its cooling time · impl: mid (NET-5, NET-23) · [📖](checks/pas/pas-29.md) <!-- 23 Oct 2026 -->
- <a id="pas-30" class="berc-in-progress"></a>⚠️ `PAS-30` Ferrite-core inductor whose saturation current (normalised to one definition, at temperature) is below the converter's switch current limit: it saturates hard on overload ≈ RATE-15 · impl: mid (NET-6, NET-7, NET-24, CFG-5) · [📖](checks/pas/pas-30.md) <!-- 23 Oct 2026 -->
- <a id="pas-31" class="berc-in-progress"></a>⚠️ `PAS-31` Inductor core loss at the converter's switching frequency and ripple: chosen by L, Isat and DCR, it runs hot from losses DCR does not show · impl: hard (NET-6, NET-24, CFG-5, RPT-3) · [📖](checks/pas/pas-31.md) <!-- 23 Oct 2026 -->
- <a id="pas-32" class="berc-in-progress"></a>⚠️ `PAS-32` Unshielded or semi-shielded power inductor near circuits sensitive to magnetic fields (Hall sensors, audio, crystals, sense loops) · impl: hard (NET-23, NET-24, TOOL-3) · [📖](checks/pas/pas-32.md) <!-- 23 Oct 2026 -->
- <a id="pas-33" class="berc-planned"></a>⚠️ `PAS-33` Inductor self-resonant frequency at or below the frequencies it has to block (RF choke, bias tee, EMI filter at harmonics) · impl: mid (NET-23, NET-24, CFG-2) · [📖](checks/pas/pas-33.md) <!-- 23 Oct 2026 -->
- <a id="pas-34" class="berc-in-progress"></a>⚠️ `PAS-34` Ferrite bead where an inductance is needed (converter power stage, LC filter computed with an inductance, low-frequency filtering) ≈ DEC-4 · impl: mid (NET-6, NET-23, NET-24) · [📖](checks/pas/pas-34.md) <!-- 23 Oct 2026 -->
- <a id="pas-35" class="berc-in-progress"></a>⚠️ `PAS-35` Ferrite bead feeding a low-ESR ceramic-only load with no damping: the LC resonance amplifies noise by 10 to 15 dB ≈ DEC-4, ≈ DEC-9 · impl: mid (NET-5, NET-23, NET-24, RPT-9) · [📖](checks/pas/pas-35.md) <!-- 23 Oct 2026; ADI AN-1368 -->
- <a id="pas-36" class="berc-in-progress"></a>⚠️ `PAS-36` Common-mode choke wrong for its interface: differential cut-off or leakage inductance against the signal's bandwidth (a CAN choke on USB 2), or current rating below the line's ≈ HS-9 · impl: mid (NET-4, NET-23, NET-24) · [📖](checks/pas/pas-36.md) <!-- 23 Oct 2026 -->
- <a id="pas-37" class="berc-planned"></a>⚠️ `PAS-37` Coupled inductor and topology do not match (SEPIC, Cuk, Zeta or flyback designed for coupled magnetics fitted with two inductors, or wrong ratio or coupling) · impl: mid (NET-6, NET-7, NET-24, CFG-5) · [📖](checks/pas/pas-37.md) <!-- 23 Oct 2026 -->
- <a id="pas-38" class="berc-in-progress"></a>⚠️ `PAS-38` Inductor DCR current sensing without temperature compensation: copper's 0.4 %/K moves the current limit · impl: mid (NET-6, NET-7, NET-23, CFG-5) · [📖](checks/pas/pas-38.md) <!-- 23 Oct 2026 -->
- <a id="pas-39" class="berc-in-progress"></a>⚠️ `PAS-39` Iron-powder inductor (organic binder) run hot: thermal ageing raises its core loss permanently over the product's life · impl: hard (NET-24, CFG-2, RPT-3) · [📖](checks/pas/pas-39.md) <!-- 23 Oct 2026 -->
- <a id="pas-40" class="berc-in-progress"></a>⚠️ `PAS-40` One circuit around a part that needs precision (its divider, gain or feedback network, current-set pair, matched pair, reference network) mixing precision and general-grade passives (0.1 % thin film beside 1 % thick film, C0G beside X7R in one filter): the weakest part sets the accuracy, an architectural oversight ≈ PAS-22, BOM-16, ≈ BOM-19, ANA-24 · impl: mid (NET-7, NET-23, NET-24, CFG-5, RPT-26) · [📖](checks/pas/pas-40.md) <!-- 23 Oct 2026; precision from the parts -->
- <a id="pas-41" class="berc-in-progress"></a>💡 `PAS-41` Precision passives (0.1 % or tighter, low-TCR thin film or foil, C0G or film where class 2 would do) in a circuit whose parts do not need that precision: lost cost ≈ BOM-19, ANA-25 · impl: mid (NET-7, NET-23, NET-24, CFG-5, RPT-26) · [📖](checks/pas/pas-41.md) <!-- 23 Oct 2026; precision from the parts -->

### 📋 ERR - Known errata
- <a id="err-1" class="berc-in-progress"></a>⚠️ `ERR-1` Part with a known hardware erratum that touches this circuit (by MPN, from a database): RP2350-E9 input pull-down latch needs an external 8.2k, STM32 I2C v1 BUSY flag stuck after a glitch, BCM2835 clock stretching, STM32F103 USB and CAN sharing one SRAM · impl: mid (CFG-5, NET-7) · [📖](checks/err/err-1.md) <!-- 21 Oct 2026 -->

## Debug and test

### 🐞 DBG - Debug access, indicators, rework options
- <a id="dbg-1" class="berc-done"></a>🛑 `DBG-1` SWD/JTAG not connected · impl: easy (netlist (`NET-12` for symbols that name only the port pin)) · [📖](checks/dbg/dbg-1.md) <!-- CHK-48 -->
- <a id="dbg-2" class="berc-done"></a>💡 `DBG-2` No series resistors on an obvious debug header (e.g. SWD) · impl: easy (netlist) · [📖](checks/dbg/dbg-2.md) <!-- CHK-84 -->
- <a id="dbg-3" class="berc-done"></a>💡 `DBG-3` No LEDs on the board at all: suggest at least one for debug · impl: easy (netlist) · [📖](checks/dbg/dbg-3.md) <!-- CHK-85 -->
- <a id="dbg-4" class="berc-done"></a>💡 `DBG-4` No power rail LEDs · impl: easy (`NET-5`) · [📖](checks/dbg/dbg-4.md) <!-- CHK-56 -->
- <a id="dbg-5" class="berc-done"></a>💡 `DBG-5` No error flag LEDs when flags aren't routed to IOs · impl: mid (`NET-7`) · [📖](checks/dbg/dbg-5.md) <!-- CHK-134 -->
- <a id="dbg-6" class="berc-in-progress"></a>💡 `DBG-6` Power rails not monitored by an ADC · impl: mid (`NET-5`, `NET-10`, `NET-12`) · [📖](checks/dbg/dbg-6.md) <!-- CHK-51 -->
- <a id="dbg-7" class="berc-done"></a>💡 `DBG-7` Suggest DNM pull-up and down on EN pins · impl: easy (netlist) · [📖](checks/dbg/dbg-7.md) <!-- CHK-17 -->
- <a id="dbg-8" class="berc-done"></a>💡 `DBG-8` Suggest DNM pull-ups on open drain pins; test point detector should highlight those nets · impl: easy (netlist) · [📖](checks/dbg/dbg-8.md) <!-- CHK-42 -->
- <a id="dbg-9" class="berc-done"></a>💡 `DBG-9` Suggest DNM 0R bypasses on power switches · impl: mid (`NET-5`) · [📖](checks/dbg/dbg-9.md) <!-- CHK-37 -->
- <a id="dbg-10" class="berc-done"></a>💡 `DBG-10` Many things on one power net: suggest splitting with a 0R before each power input · impl: easy (`NET-5`) · [📖](checks/dbg/dbg-10.md) <!-- CHK-34 -->
- <a id="dbg-11" class="berc-done"></a>💡 `DBG-11` Suggest 0R on USART TX, RX, CTS, RTS and SPI MOSI, MISO, as they're often wrong · impl: easy (netlist (`NET-12` for pins named by port only)) · [📖](checks/dbg/dbg-11.md) <!-- CHK-45 -->
- <a id="dbg-12" class="berc-planned"></a>💡 `DBG-12` Spot potentially useful 0R series resistors (AI?) · impl: judgement (netlist (candidates only)) · [📖](checks/dbg/dbg-12.md) <!-- CHK-10 -->
- <a id="dbg-13" class="berc-done"></a>💡 `DBG-13` No early power-fail signal on a board that writes storage (SD, eMMC, flash): a comparator on the input ahead of the rail lets firmware stop writing before the rail drops · impl: mid (`NET-5`, `NET-7`) · [📖](checks/dbg/dbg-13.md) <!-- 21 Oct 2026 -->
- <a id="dbg-14" class="berc-done"></a>💡 `DBG-14` No UART console reachable on a header or test points · impl: easy (netlist (`NET-12` for pins named by port only)) · [📖](checks/dbg/dbg-14.md) <!-- 21 Oct 2026 -->
- <a id="dbg-15" class="berc-in-progress"></a>💡 `DBG-15` Board revision and variant not readable by firmware (ID resistor divider on an ADC pin, straps): the firmware cannot tell boards apart · impl: judgement (`NET-12` (candidates: ADC pins with a fixed divider, strap pins)) · [📖](checks/dbg/dbg-15.md) <!-- 21 Oct 2026 -->
- <a id="dbg-16" class="berc-done"></a>💡 `DBG-16` No firmware-driven LED (heartbeat), only power LEDs ≈ DBG-3 · impl: easy (netlist (`NET-10` for LEDs driven through a transistor)) · [📖](checks/dbg/dbg-16.md) <!-- 21 Oct 2026 -->
- <a id="dbg-17" class="berc-done"></a>💡 `DBG-17` SWD header without NRST (and SWO): the probe cannot reset a stuck target or trace · impl: easy (netlist) · [📖](checks/dbg/dbg-17.md) <!-- 21 Oct 2026 -->
- <a id="dbg-18" class="berc-done"></a>💡 `DBG-18` I2C or SPI buses not reachable at a header or test points for a bus analyser · impl: easy (`NET-4`) · [📖](checks/dbg/dbg-18.md) <!-- 21 Oct 2026 -->
- <a id="dbg-19" class="berc-done"></a>⚠️ `DBG-19` Debug header VTref not wired straight to the target rail (a series resistor above 100 Ω, or not connected): the probe senses level and power through it; and a header VCC pin able to source current into the rail back-powers the board to a half-alive state · impl: mid (`NET-5`, `NET-7`) · [📖](checks/dbg/dbg-19.md) <!-- 21 Oct 2026 -->
- <a id="dbg-20" class="berc-in-progress"></a>💡 `DBG-20` No hardware way to reset or power-cycle bus peripherals after an MCU-only reset: a stuck I2C slave stays stuck · impl: hard (`NET-8`, `NET-10`) · [📖](checks/dbg/dbg-20.md) <!-- 21 Oct 2026 -->
- <a id="dbg-21" class="berc-in-progress"></a>⚠️ `DBG-21` JTAG pulls: TCK without a pull-down, TMS and TDI without pull-ups, nTRST floating where the header has no nTRST pin (the debug logic resets) · impl: mid (`NET-7`) · [📖](checks/dbg/dbg-21.md) <!-- 21 Oct 2026 -->
- <a id="dbg-22" class="berc-done"></a>💡 `DBG-22` SWDIO without a pull-up or SWCLK without a pull-down (10k-100k): noise on an unplugged header enters the debug port ≈ DBG-2 · impl: mid (`NET-7`) · [📖](checks/dbg/dbg-22.md) <!-- 21 Oct 2026 -->
- <a id="dbg-23" class="berc-done"></a>💡 `DBG-23` Spare GPIOs not brought to pads or a header for bodges and debug · impl: mid (`NET-7`, `NET-12`) · [📖](checks/dbg/dbg-23.md) <!-- 21 Oct 2026 -->
- <a id="dbg-24" class="berc-planned"></a>💡 `DBG-24` No non-volatile or backup storage for reset cause and crash logs (backup registers, FRAM, a few flash pages reserved) · impl: judgement (netlist (candidates: no FRAM/EEPROM, no backup supply)) · [📖](checks/dbg/dbg-24.md) <!-- 21 Oct 2026 -->

### 🧪 TEST - Test points and testability
- <a id="test-1" class="berc-done"></a>💡 `TEST-1` Unconnected pins without test points (optional report table) · impl: easy (netlist) · [📖](checks/test/test-1.md) <!-- CHK-11 -->
- <a id="test-2" class="berc-done"></a>💡 `TEST-2` Several test points on one net (incl. through 0R), unless top and bottom · impl: easy (netlist, `IMP-5`) · [📖](checks/test/test-2.md) <!-- CHK-153 -->
- <a id="test-3" class="berc-done"></a>💡 `TEST-3` All harness connector pins self-testable · impl: hard (`NET-10`, `NET-12`, `CFG-2`) · [📖](checks/test/test-3.md) <!-- CHK-225 -->
- <a id="test-4" class="berc-done"></a>💡 `TEST-4` Power rail or ground without a test point · impl: easy (`NET-5`) · [📖](checks/test/test-4.md) <!-- 21 Oct 2026 -->
- <a id="test-5" class="berc-done"></a>💡 `TEST-5` Bring-up bus (UART, I2C, SPI, SWD) without test points · impl: easy (`NET-4` (`NET-12` for pins named by port only)) · [📖](checks/test/test-5.md) <!-- 21 Oct 2026 -->
- <a id="test-6" class="berc-done"></a>💡 `TEST-6` Clock, reset or enable net without a test point · impl: mid (`NET-7`) · [📖](checks/test/test-6.md) <!-- 21 Oct 2026 -->
- <a id="test-7" class="berc-in-progress"></a>💡 `TEST-7` Test points too small or too close for the probe or fixture they are meant for (layout) · impl: hard (a layout import (none yet), `CFG-2`) · [📖](checks/test/test-7.md) <!-- 21 Oct 2026 -->
- <a id="test-8" class="berc-done"></a>🛑 `TEST-8` Fixture needle lands on no pad of the board it presses on (position link) · impl: mid (`NET-13`, layout) · [📖](checks/test/test-8.md) <!-- 7 Dec 2026 -->
- <a id="test-9" class="berc-done"></a>⚠️ `TEST-9` Fixture needle within its tolerance of the pad's edge or of another pad · impl: mid (`NET-13`, layout) · [📖](checks/test/test-9.md) <!-- 7 Dec 2026 -->
- <a id="test-10" class="berc-done"></a>⚠️ `TEST-10` Two fixture needles on one pad · impl: mid (`NET-13`, layout) · [📖](checks/test/test-10.md) <!-- 7 Dec 2026 -->
- <a id="test-11" class="berc-done"></a>⚠️ `TEST-11` Fixture needle on a pad or hole without a net · impl: mid (`NET-13`, layout) · [📖](checks/test/test-11.md) <!-- 7 Dec 2026 -->

## Documentation and data

### 🧾 BOM - BOM hygiene
- <a id="bom-1" class="berc-done"></a>💡 `BOM-1` Resistors (or capacitors) with values a step apart that could be one value · impl: easy (`IMP-6`) · [📖](checks/bom/bom-1.md) <!-- CHK-23; split 21 Oct 2026: BOM-11 -->
- <a id="bom-2" class="berc-done"></a>💡 `BOM-2` Capacitor voltage, size and dielectric report: find odd ones · impl: mid (`NET-5`, MPN decoding (no FEATURES id yet)) · [📖](checks/bom/bom-2.md) <!-- CHK-25 -->
- <a id="bom-3" class="berc-done"></a>💡 `BOM-3` Big and small connectors, big and small parts, SMT and THT mixed and similar · impl: easy (netlist) · [📖](checks/bom/bom-3.md) <!-- CHK-141 -->
- <a id="bom-4" class="berc-done"></a>💡 `BOM-4` Propose consolidating identical resistors into resistor networks · impl: easy (`IMP-6`) · [📖](checks/bom/bom-4.md) <!-- CHK-234 -->
- <a id="bom-5" class="berc-done"></a>🛑 `BOM-5` No TODOs or "calculate later" values left ≈ BOM-6 · impl: easy (IMP-6) · [📖](checks/bom/bom-5.md) <!-- CHK-230 -->
- <a id="bom-6" class="berc-done"></a>🛑 `BOM-6` "Calculate later" part mounted · impl: easy (IMP-6) · [📖](checks/bom/bom-6.md) <!-- CHK-155 -->
- <a id="bom-7" class="berc-planned"></a>💡 `BOM-7` Depopulate spare and debug parts for release · impl: judgement (netlist (candidates: debug headers, bypass 0 Ω, test LEDs)) · [📖](checks/bom/bom-7.md) <!-- CHK-224 -->
- <a id="bom-8" class="berc-done"></a>🛑 `BOM-8` LED swapped (polarity) · impl: easy (`NET-5`) · [📖](checks/bom/bom-8.md) <!-- CHK-200 -->
- <a id="bom-9" class="berc-done"></a>🛑 `BOM-9` Part without a value · impl: easy (netlist) · [📖](checks/bom/bom-9.md) <!-- new 5 Oct 2026, found in code -->
- <a id="bom-10" class="berc-done"></a>⚠️ `BOM-10` Value that doesn't parse or isn't a standard series value · impl: easy (IMP-6) · [📖](checks/bom/bom-10.md) <!-- new 5 Oct 2026, found in code -->
- <a id="bom-11" class="berc-done"></a>💡 `BOM-11` Same value in two packages · impl: easy (netlist) · [📖](checks/bom/bom-11.md) <!-- from BOM-1 -->
- <a id="bom-12" class="berc-done"></a>🛑 `BOM-12` Value field vs the MPN's parameters: resistance, capacitance, voltage, tolerance or package decoded from the part number disagree with the value or footprint (13k3 for 3k3) · impl: mid (CFG-9, IMP-6) · [📖](checks/bom/bom-12.md) <!-- 21 Oct 2026 -->
- <a id="bom-13" class="berc-in-progress"></a>⚠️ `BOM-13` Variant: a part's DNP flag disagrees with its per-variant fields, or a variant BOM is built from the base DNP flags · impl: mid (`IMP-1` (variant data from the schematic), `IMP-8`) · [📖](checks/bom/bom-13.md) <!-- 21 Oct 2026 -->
- <a id="bom-14" class="berc-done"></a>⚠️ `BOM-14` Mounted part without an MPN · impl: easy (netlist) · [📖](checks/bom/bom-14.md) <!-- 21 Oct 2026 -->
- <a id="bom-15" class="berc-in-progress"></a>💡 `BOM-15` MPN not recommended for new designs, obsolete or single-source (DPO2036) · impl: mid (a part lifecycle source (no FEATURES id yet)) · [📖](checks/bom/bom-15.md) <!-- 21 Oct 2026 -->
- <a id="bom-16" class="berc-in-progress"></a>💡 `BOM-16` Tolerance missing or loose on a part in a precision role (regulator feedback, ADC reference divider, sense gain) · impl: mid (`NET-7`, `RPT-6`, MPN decoding) · [📖](checks/bom/bom-16.md) <!-- 21 Oct 2026 -->
- <a id="bom-17" class="berc-done"></a>🛑 `BOM-17` One MPN with two different values (a copy-paste part) · impl: easy (netlist) · [📖](checks/bom/bom-17.md) <!-- 21 Oct 2026 -->
- <a id="bom-18" class="berc-planned"></a>💡 `BOM-18` Parts of the vendor's typical application or reference design left out without a stated reason · impl: judgement (part data (typical application circuits; no FEATURES id yet)) · [📖](checks/bom/bom-18.md) <!-- 21 Oct 2026 -->
- <a id="bom-19" class="berc-in-progress"></a>💡 `BOM-19` Odd one out within a circuit block (a regulator with its passives, an amplifier stage, a filter, a divider, a small sheet): one part of a different case size (0201 beside 1206), mount type, series, dielectric or tolerance grade than its siblings of the same role, connectors excluded, with the likely reason (oversight, leftover of a copied design, lost cost, weak link) ≈ BOM-3 (board-wide), PAS-40, PAS-41, ANA-24, ANA-25 · impl: mid (NET-7, NET-23, NET-24, RPT-6) · [📖](checks/bom/bom-19.md) <!-- 23 Oct 2026 -->
- <a id="bom-20" class="berc-done"></a>⚠️ `BOM-20` MPN on the board but not in the parts snapshot (`parts.lock.toml`): its facts and footprint reviews go unchecked · impl: easy (CFG-9) · [📖](checks/bom/bom-20.md) <!-- 25 Nov 2026 -->
- <a id="bom-21" class="berc-done"></a>⚠️ `BOM-21` MPN whose maker is not settled: several parts in the part source and no `MfgN` beside it (the makers named), or an `MfgN` the source knows no part of that MPN by, or does not know at all (SN74LVC1G17DCKR by TI and UMW, maker-less stubs) · impl: easy (CFG-9) · [📖](checks/bom/bom-21.md) <!-- 26 Nov 2026 -->
- <a id="bom-22" class="berc-done"></a>⚠️ `BOM-22` Maker field (`MfgN`) filled without the MPN field it belongs beside (`MpnN`) · impl: easy (netlist) · [📖](checks/bom/bom-22.md) <!-- 26 Nov 2026 -->
- <a id="bom-23" class="berc-in-progress"></a>⚠️ `BOM-23` Order codes of one part (`Mpn1`, `Mpn2`) that are not the same part: another output or zener voltage, gain, load capacitance, stand-off voltage or number of leads · impl: mid (CFG-5, CFG-9) · [📖](checks/bom/bom-23.md) <!-- 23 Dec 2026 -->

### 🏷️ NAME - Naming and conventions
- <a id="name-1" class="berc-done"></a>💡 `NAME-1` Inconsistent naming of inverted signals: suggest one notation · impl: easy (netlist) · [📖](checks/name/name-1.md) <!-- CHK-63 -->
- <a id="name-2" class="berc-done"></a>💡 `NAME-2` Inconsistent naming of differential pairs: suggest one notation · impl: easy (netlist) · [📖](checks/name/name-2.md) <!-- CHK-64 -->
- <a id="name-3" class="berc-done"></a>💡 `NAME-3` Power net names without voltage when it's clearly fixed (DC-DC or LDO output, USB 2, Type-C with 5k1) · impl: mid (`NET-5` (sources, missing today), MPN decoding for fixed regulators) · [📖](checks/name/name-3.md) <!-- CHK-77 -->
- <a id="name-4" class="berc-in-progress"></a>💡 `NAME-4` UART: suggest `X_TX_Y_RX` style names · impl: easy (netlist (`NET-12` for pins named by port only)) · [📖](checks/name/name-4.md) <!-- CHK-165 -->
- <a id="name-5" class="berc-in-progress"></a>💡 `NAME-5` Gaps in designator series on rev A or standalone ≈ NAME-6 · impl: easy (netlist) · [📖](checks/name/name-5.md) <!-- CHK-49 -->
- <a id="name-6" class="berc-done"></a>💡 `NAME-6` Suggest per page designators; highlight missing ones · impl: easy (netlist (sheet path per component)) · [📖](checks/name/name-6.md) <!-- CHK-54 -->
- <a id="name-7" class="berc-done"></a>💡 `NAME-7` No nets found in strict mode: suggest `+xVy` power names and non-strict mode · impl: easy (`NET-5`) · [📖](checks/name/name-7.md) <!-- CHK-204 -->
- <a id="name-8" class="berc-in-progress"></a>⚠️ `NAME-8` Fixed-voltage name on a net that is not fixed: a header `+5V` that is the receptacle VBUS, 5 to 20 V after PD ≈ RAIL-3 · impl: mid (`NET-5`, `CFG-2`) · [📖](checks/name/name-8.md) <!-- 21 Oct 2026 -->
- <a id="name-9" class="berc-done"></a>💡 `NAME-9` IO numbering out of order against the part's pins (IO1 on GPIO5 while IO2 is on GPIO4) · impl: easy (netlist) · [📖](checks/name/name-9.md) <!-- 21 Oct 2026 -->
- <a id="name-10" class="berc-done"></a>💡 `NAME-10` Active-low signal without a marker in its name (`_N`, `#`, `~`): reviewers and LOGIC-8 cannot see the polarity · impl: easy (netlist (`NET-7` for pins whose names carry no marker)) · [📖](checks/name/name-10.md) <!-- 21 Oct 2026 -->
- <a id="name-11" class="berc-in-progress"></a>💡 `NAME-11` Negative rail named without its sign (`5V_NEG` vs `-5V`), or with a sign the tool does not parse · impl: easy (`NET-5`) · [📖](checks/name/name-11.md) <!-- 21 Oct 2026 -->
- <a id="name-12" class="berc-done"></a>🛑 `NAME-12` Unannotated or duplicate reference designators · impl: easy (netlist) · [📖](checks/name/name-12.md) <!-- 21 Oct 2026 -->
- <a id="name-13" class="berc-done"></a>💡 `NAME-13` Power net name not in the `+<voltage>_<source or group>` form (`+3V3_LDO`, `+1V8_REF`) where the board has more than one rail of that voltage ≈ NAME-3 · impl: mid (`NET-5`) · [📖](checks/name/name-13.md) <!-- 31 Oct 2026 -->

### ✏️ DRAW - Drawing style
- <a id="draw-1" class="berc-done"></a>💡 `DRAW-1` Ground symbol not pointing down (rotated or mirrored) · impl: mid (NET-21, NET-26) · [📖](checks/draw/draw-1.md) <!-- 30 Oct 2026 -->
- <a id="draw-2" class="berc-done"></a>💡 `DRAW-2` Positive supply symbol not pointing up (negative rails pointing down are right) · impl: mid (NET-5, NET-26) · [📖](checks/draw/draw-2.md) <!-- 30 Oct 2026 -->
- <a id="draw-3" class="berc-done"></a>⚠️ `DRAW-3` Symbol pin, wire end, label anchor or sheet pin off the 1.27 mm connection grid ≈ WIRE-3 · impl: mid (NET-26) · [📖](checks/draw/draw-3.md) <!-- 30 Oct 2026; KiCad endpoint_off_grid -->
- <a id="draw-4" class="berc-done"></a>⚠️ `DRAW-4` Wire end or pin on the middle of another wire without a junction: drawn as a T, not connected ≈ WIRE-15 · impl: mid (NET-26) · [📖](checks/draw/draw-4.md) <!-- 30 Oct 2026 -->
- <a id="draw-5" class="berc-done"></a>💡 `DRAW-5` Diagonal wire segment · impl: mid (NET-26) · [📖](checks/draw/draw-5.md) <!-- 30 Oct 2026 -->
- <a id="draw-6" class="berc-done"></a>💡 `DRAW-6` Wire drawn on top of another wire, or of zero length (left over after a drag) · impl: mid (NET-26) · [📖](checks/draw/draw-6.md) <!-- 30 Oct 2026 -->
- <a id="draw-7" class="berc-done"></a>💡 `DRAW-7` Wire running through a symbol body, a field or a label · impl: hard (NET-26) · [📖](checks/draw/draw-7.md) <!-- 30 Oct 2026 -->
- <a id="draw-8" class="berc-done"></a>💡 `DRAW-8` Reference or value reading vertically: the fields of a rotated part turned with it instead of being placed horizontally · impl: mid (NET-26) · [📖](checks/draw/draw-8.md) <!-- 30 Oct 2026 -->
- <a id="draw-9" class="berc-done"></a>💡 `DRAW-9` Text overlapping other text, a symbol body or a wire (fields, labels, notes) · impl: hard (NET-26) · [📖](checks/draw/draw-9.md) <!-- 30 Oct 2026 -->
- <a id="draw-10" class="berc-done"></a>💡 `DRAW-10` Labels stacked next to each other but not aligned (anchors a grid step or two apart) · impl: mid (NET-21, NET-26) · [📖](checks/draw/draw-10.md) <!-- 30 Oct 2026 -->
- <a id="draw-11" class="berc-done"></a>💡 `DRAW-11` Net label written vertically where a horizontal wire stub would carry it · impl: mid (NET-21, NET-26) · [📖](checks/draw/draw-11.md) <!-- 30 Oct 2026 -->
- <a id="draw-12" class="berc-done"></a>ℹ️ `DRAW-12` Symbol placed so its inputs face right and its outputs left (pin types as drawn, after rotation and mirror), against the sheet's left-to-right flow · impl: mid (NET-7, NET-26) · [📖](checks/draw/draw-12.md) <!-- 30 Oct 2026; info not warning, 31 Oct 2026 -->
- <a id="draw-13" class="berc-done"></a>💡 `DRAW-13` Hierarchical sheet symbol with input pins on its right side or output pins on its left · impl: mid (NET-21, NET-26) · [📖](checks/draw/draw-13.md) <!-- 30 Oct 2026 -->
- <a id="draw-14" class="berc-in-progress"></a>💡 `DRAW-14` Connector drawn in the middle of the circuit instead of at the sheet's edge, with its protection beside it · impl: mid (NET-19, NET-26) · [📖](checks/draw/draw-14.md) <!-- 30 Oct 2026 -->
- <a id="draw-15" class="berc-done"></a>💡 `DRAW-15` Decoupling capacitor drawn far from the power pin it serves, or on another sheet ≈ LAY-17 · impl: mid (NET-22, NET-26) · [📖](checks/draw/draw-15.md) <!-- 30 Oct 2026 -->
- <a id="draw-16" class="berc-done"></a>💡 `DRAW-16` Drawing fills too little of the sheet (paper too big for it) or runs into the frame or the title block · impl: mid (NET-26) · [📖](checks/draw/draw-16.md) <!-- 30 Oct 2026 -->
- <a id="draw-17" class="berc-done"></a>💡 `DRAW-17` Drawing not centred on the sheet · impl: mid (NET-26) · [📖](checks/draw/draw-17.md) <!-- 30 Oct 2026 -->
- <a id="draw-18" class="berc-done"></a>💡 `DRAW-18` Sheet too dense to read at its paper size: split it · impl: mid (NET-26) · [📖](checks/draw/draw-18.md) <!-- 30 Oct 2026 -->
- <a id="draw-19" class="berc-done"></a>💡 `DRAW-19` Title block without a title, revision or date, or with a text variable that does not resolve · impl: mid (NET-26) · [📖](checks/draw/draw-19.md) <!-- 30 Oct 2026 -->
- <a id="draw-20" class="berc-done"></a>⚠️ `DRAW-20` Sheets of one project with different revisions in their title blocks · impl: mid (NET-26) · [📖](checks/draw/draw-20.md) <!-- 30 Oct 2026 -->
- <a id="draw-21" class="berc-done"></a>💡 `DRAW-21` Sheets of one project on mixed paper sizes, or a sheet larger than A3 · impl: mid (NET-26) · [📖](checks/draw/draw-21.md) <!-- 30 Oct 2026 -->
- <a id="draw-22" class="berc-done"></a>💡 `DRAW-22` Reference designator hidden on a placed part (power symbols, logos and mounting holes aside) · impl: mid (NET-26) · [📖](checks/draw/draw-22.md) <!-- 30 Oct 2026 -->
- <a id="draw-23" class="berc-done"></a>⚠️ `DRAW-23` Value or a field says DNP, NF or DNF while the part's DNP attribute is not set: the sheet, the BOM and the placement files disagree ≈ BOM-13 · impl: mid (NET-20) · [📖](checks/draw/draw-23.md) <!-- 30 Oct 2026 -->
- <a id="draw-24" class="berc-done"></a>💡 `DRAW-24` Text smaller than 1.27 mm (fields, labels, pin names, notes): unreadable on a print of the sheet's paper size · impl: mid (NET-26) · [📖](checks/draw/draw-24.md) <!-- 30 Oct 2026 -->
- <a id="draw-25" class="berc-done"></a>💡 `DRAW-25` Hierarchical sheet without a meaningful name (`Sheet1`, `Untitled`), or two sheets with the same title · impl: mid (NET-26) · [📖](checks/draw/draw-25.md) <!-- 30 Oct 2026 -->
- <a id="draw-26" class="berc-in-progress"></a>💡 `DRAW-26` Sheet with calculated parts (feedback divider, current-set resistor, filter, timing) and no note that gives the calculation or the reason · impl: judgement (NET-23, NET-26) · [📖](checks/draw/draw-26.md) <!-- 30 Oct 2026 -->
- <a id="draw-27" class="berc-done"></a>💡 `DRAW-27` Colour set by hand on wires, labels or text: it carries meaning a black and white print loses · impl: mid (NET-26) · [📖](checks/draw/draw-27.md) <!-- 30 Oct 2026; off by default since 31 Oct 2026: only for black and white PDFs -->
- <a id="draw-28" class="berc-done"></a>💡 `DRAW-28` Label not lying on its wire: text hanging off the stub's end, or justified against its side (left of a block left-justified, right of it right-justified) · impl: mid (NET-21, NET-26) · [📖](checks/draw/draw-28.md) <!-- 31 Oct 2026 -->
- <a id="draw-29" class="berc-done"></a>💡 `DRAW-29` Pin joined directly to another pin, with no wire between them · impl: mid (NET-26) · [📖](checks/draw/draw-29.md) <!-- 31 Oct 2026 -->
- <a id="draw-30" class="berc-done"></a>💡 `DRAW-30` Several power or ground symbols of one rail on one pin group of a part (adjacent pins on one side), instead of the pins wired together to one symbol · impl: mid (NET-21, NET-26) · [📖](checks/draw/draw-30.md) <!-- 31 Oct 2026 -->
- <a id="draw-31" class="berc-in-progress"></a>💡 `DRAW-31` Section of a sheet without a heading naming its function · impl: judgement (NET-26) · [📖](checks/draw/draw-31.md) <!-- 31 Oct 2026 -->
- <a id="draw-32" class="berc-done"></a>💡 `DRAW-32` Free-standing text, or a note that is of no kind (TODO, Information, Caution, Debug, Critical, Layout, Cost, Ref) by its box colour or its prefix · impl: mid (NET-26) · [📖](checks/draw/draw-32.md) <!-- 31 Oct 2026 -->
- <a id="draw-33" class="berc-in-progress"></a>💡 `DRAW-33` Note laid out as a table in plain text (aligned columns, one `name: value` per line) · impl: judgement (NET-26) · [📖](checks/draw/draw-33.md) <!-- 31 Oct 2026 -->
- <a id="draw-34" class="berc-done"></a>💡 `DRAW-34` Items closer than their clearance margins (symbol bodies, power symbols, fields, labels, note boxes) ≈ DRAW-9 · impl: hard (NET-26) · [📖](checks/draw/draw-34.md) <!-- 31 Oct 2026 -->
- <a id="draw-35" class="berc-done"></a>💡 `DRAW-35` Capacitor between a rail and ground drawn horizontal · impl: mid (NET-5, NET-26) · [📖](checks/draw/draw-35.md) <!-- 31 Oct 2026 -->
- <a id="draw-36" class="berc-done"></a>💡 `DRAW-36` Near-miss alignment: label anchors, power symbols, tie verticals or part edges on one side of a part or within a window, off a shared column or row by more than zero and less than the snap distance ≈ DRAW-10 · impl: mid (NET-26) · [📖](checks/draw/draw-36.md) <!-- 31 Oct 2026 -->
- <a id="draw-37" class="berc-in-progress"></a>💡 `DRAW-37` Note box that names a part or block and has no leader to it · impl: judgement (NET-26) · [📖](checks/draw/draw-37.md) <!-- 31 Oct 2026 -->
- <a id="draw-38" class="berc-in-progress"></a>💡 `DRAW-38` Leader line crossing a wire, a part, a label or text · impl: hard (NET-26) · [📖](checks/draw/draw-38.md) <!-- 31 Oct 2026 -->
- <a id="draw-40" class="berc-done"></a>💡 `DRAW-40` Power, tie or signal wiring much longer than its Manhattan minimum, where a cheaper drawing (a straight drop, a second symbol, a crossing, a routed wire) exists by the routing cost · impl: hard (NET-26) · [📖](checks/draw/draw-40.md) <!-- 31 Oct 2026 -->
- <a id="draw-39" class="berc-done"></a>💡 `DRAW-39` Three or more nets with related names running between the same blocks as single labels, where the sheet's arrangement draws them as a bus · impl: mid (NET-26, TOOL-22) · [📖](checks/draw/draw-39.md) <!-- 31 Oct 2026 -->
- <a id="draw-41" class="berc-done"></a>💡 `DRAW-41` Wire bending right at a pin or power symbol: its first or last segment shorter than one major grid step, or across the pin's axis · impl: mid (NET-26) · [📖](checks/draw/draw-41.md) <!-- 31 Oct 2026 -->
- <a id="draw-42" class="berc-done"></a>💡 `DRAW-42` Touching items too close in colour (a wire and its pin, power symbol or label) on the light or the dark theme · impl: mid (NET-26) · [📖](checks/draw/draw-42.md) <!-- 31 Oct 2026 -->
- <a id="draw-43" class="berc-done"></a>💡 `DRAW-43` Sentence in a note, heading or table cell starting with a lower-case letter · impl: easy (NET-26) · [📖](checks/draw/draw-43.md) <!-- 31 Oct 2026 -->
- <a id="draw-44" class="berc-done"></a>💡 `DRAW-44` Two sections of a sheet closer than the section gap · impl: hard (NET-26) · [📖](checks/draw/draw-44.md) <!-- 31 Oct 2026 -->
- <a id="draw-45" class="berc-done"></a>💡 `DRAW-45` Section headings just off a shared row or column ≈ DRAW-36 · impl: mid (NET-26) · [📖](checks/draw/draw-45.md) <!-- 31 Oct 2026 -->
- <a id="draw-46" class="berc-done"></a>💡 `DRAW-46` Leader into a small part off its centre, not diagonal, or clipped by the outline · impl: mid (NET-26) · [📖](checks/draw/draw-46.md) <!-- 31 Oct 2026 -->
- <a id="draw-47" class="berc-done"></a>💡 `DRAW-47` Run-on note text: long sentences or chains of `;`, `:`, `(` · impl: easy (NET-26) · [📖](checks/draw/draw-47.md) <!-- 31 Oct 2026 -->
- <a id="draw-48" class="berc-done"></a>💡 `DRAW-48` Functional block (parts sharing a `Block` field) with no note on its sheet: nothing says what it does or why · impl: mid (NET-26) · [📖](checks/draw/draw-48.md) <!-- 25 Nov 2026 -->
- <a id="draw-49" class="berc-done"></a>⚠️ `DRAW-49` Placeholder left in a note, a text or a field (`x V .. y V`, `TBD`, `???`, an empty `Max current:`) ≈ BOM-5 · impl: easy (NET-26) · [📖](checks/draw/draw-49.md) <!-- 25 Nov 2026 -->
- <a id="draw-50" class="berc-done"></a>⚠️ `DRAW-50` Note reference (`See N12`) to a note the board's notes file does not have · impl: mid (NET-26, CFG-2) · [📖](checks/draw/draw-50.md) <!-- 25 Nov 2026 -->
- <a id="draw-51" class="berc-done"></a>ℹ️ `DRAW-51` Block name that contradicts its parts: a DC-DC or buck with a linear regulator and no inductor, an LDO with an inductor · impl: mid (NET-26) · [📖](checks/draw/draw-51.md) <!-- 25 Nov 2026 -->
- <a id="draw-52" class="berc-done"></a>⚠️ `DRAW-52` Label island: a part, or a few parts wired only to each other, joined to its sheet by labels alone · impl: mid (NET-26) · [📖](checks/draw/draw-52.md) <!-- 30 Nov 2026 -->
- <a id="draw-53" class="berc-done"></a>⚠️ `DRAW-53` Sheet whose parts reach their nets by labels more than by wires · impl: mid (NET-26) · [📖](checks/draw/draw-53.md) <!-- 30 Nov 2026 -->
- <a id="draw-54" class="berc-done"></a>💡 `DRAW-54` Part placed far from every other part of its signal nets · impl: mid (NET-5, NET-26) · [📖](checks/draw/draw-54.md) <!-- 30 Nov 2026 -->
- <a id="draw-56" class="berc-done"></a>⚠️ `DRAW-56` Net in pieces where a wire would do: a small part joined by a label to a part beside it, or a lone rail capacitor not wired to the supply pin ≈ DRAW-52, ≈ DRAW-54 · impl: hard (NET-26) · [📖](checks/draw/draw-56.md) <!-- 14 Dec 2026 -->
- <a id="draw-57" class="berc-done"></a>💡 `DRAW-57` The same circuit drawn twice by hand: one sheet placed twice would show it once · impl: mid (NET-5) · [📖](checks/draw/draw-57.md) <!-- 14 Dec 2026 -->
- <a id="draw-58" class="berc-done"></a>💡 `DRAW-58` Blocks of a sheet joined by labels where placing them side by side would let wires join them · impl: mid (NET-26, TOOL-22) · [📖](checks/draw/draw-58.md) <!-- 14 Dec 2026 -->
- <a id="draw-59" class="berc-done"></a>⚠️ `DRAW-59` Bus broken out into net labels that each reach one place on the sheet, where wires from the bus entries would join the parts · impl: mid (NET-26) · [📖](checks/draw/draw-59.md) <!-- 15 Dec 2026 -->

### 📚 LIB - Library, symbols and footprints
- <a id="lib-1" class="berc-in-progress"></a>⚠️ `LIB-1` Symbol pin names differ from the same part elsewhere in the database · impl: mid (CFG-5, NET-7) · [📖](checks/lib/lib-1.md) <!-- CHK-78; split 21 Oct 2026: LIB-4, LIB-5 -->
- <a id="lib-2" class="berc-in-progress"></a>⚠️ `LIB-2` Global pinout database for common connectors, check against it · impl: mid (CFG-5, CFG-2) · [📖](checks/lib/lib-2.md) <!-- CHK-116 -->
- <a id="lib-3" class="berc-done"></a>⚠️ `LIB-3` MOSFET symbol pins not named G/D/S (other checks need them) · impl: easy (netlist) · [📖](checks/lib/lib-3.md) <!-- new 5 Oct 2026, found in code -->
- <a id="lib-4" class="berc-done"></a>⚠️ `LIB-4` Pin electrical type wrong (a power pin as passive, an output as input): the type-based checks go blind · impl: mid (NET-7, IMP-9, IMP-10) · [📖](checks/lib/lib-4.md) <!-- from LIB-1 -->
- <a id="lib-5" class="berc-done"></a>⚠️ `LIB-5` Pins missing or duplicated against the package's pin count · impl: mid (netlist, CFG-5) · [📖](checks/lib/lib-5.md) <!-- from LIB-1 -->
- <a id="lib-6" class="berc-done"></a>🛑 `LIB-6` Footprint does not match the MPN's package (an inductor on the wrong footprint, a diode in another case size) · impl: mid (CFG-9) · [📖](checks/lib/lib-6.md) <!-- 21 Oct 2026 -->
- <a id="lib-7" class="berc-in-progress"></a>⚠️ `LIB-7` Symbol pin name lacks a shared special function the pin has (`PF2` for a pin that is `PF2-NRST`): the reviewer and MUX-4 never see it · impl: mid (NET-12, IMP-9) · [📖](checks/lib/lib-7.md) <!-- 21 Oct 2026 -->
- <a id="lib-8" class="berc-in-progress"></a>⚠️ `LIB-8` Footprint pads too small or too large for the part's terminals (poor wetting, tombstoning, bridging) · impl: hard (TOOL-3, CFG-5) · [📖](checks/lib/lib-8.md) <!-- 21 Oct 2026 -->
- <a id="lib-9" class="berc-in-progress"></a>💡 `LIB-9` Footprint without a pin-1 or polarity mark on silk and fab layers · impl: hard (TOOL-3) · [📖](checks/lib/lib-9.md) <!-- 21 Oct 2026 -->
- <a id="lib-10" class="berc-done"></a>🛑 `LIB-10` Exposed or thermal pad not connected (where it is the ground or substrate), or connected when the datasheet says float ≈ WIRE-8 · impl: mid (NET-7, CFG-5) · [📖](checks/lib/lib-10.md) <!-- 21 Oct 2026 -->
- <a id="lib-11" class="berc-in-progress"></a>🛑 `LIB-11` Footprint pad to symbol pin mapping wrong for a polarized part (anode and cathode, pin 1 of a diode package) ≈ BOM-8 · impl: mid (CFG-5, NET-7) · [📖](checks/lib/lib-11.md) <!-- 21 Oct 2026 -->
- <a id="lib-12" class="berc-done"></a>💡 `LIB-12` Footprint without a courtyard ≈ LAY-3 · impl: mid (TOOL-3) · [📖](checks/lib/lib-12.md) <!-- 21 Oct 2026 -->
- <a id="lib-13" class="berc-done"></a>⚠️ `LIB-13` Units of one multi-unit symbol with different footprints, values or power nets · impl: mid (TOOL-3, IMP-1) · [📖](checks/lib/lib-13.md) <!-- 21 Oct 2026 -->
- <a id="lib-14" class="berc-done"></a>⚠️ `LIB-14` Unit of a multi-unit symbol not placed: an unused gate or amplifier whose inputs float ≈ ANA-11 · impl: easy (IMP-1) · [📖](checks/lib/lib-14.md) <!-- 21 Oct 2026 -->
- <a id="lib-15" class="berc-done"></a>⚠️ `LIB-15` Symbol with no power pins at all (hidden, or forgotten): the part is never checked for power ≈ WIRE-10 · impl: easy (netlist) · [📖](checks/lib/lib-15.md) <!-- 21 Oct 2026 -->
- <a id="lib-16" class="berc-done"></a>🛑 `LIB-16` Symbol pin without a footprint pad, pad without a pin, or a pin mapped to a pad twice · impl: mid (TOOL-3, IMP-1) · [📖](checks/lib/lib-16.md) <!-- 21 Oct 2026 -->
- <a id="lib-17" class="berc-in-progress"></a>⚠️ `LIB-17` Placed symbol differs from its library copy, or its footprint link is broken · impl: mid (TOOL-3) · [📖](checks/lib/lib-17.md) <!-- 21 Oct 2026 -->
- <a id="lib-18" class="berc-in-progress"></a>🛑 `LIB-18` Footprint built from a bottom-view drawing: the pinout is mirrored (regulators, transistors and connectors most often) · impl: judgement (TOOL-3) · [📖](checks/lib/lib-18.md) <!-- 21 Oct 2026 -->
- <a id="lib-19" class="berc-done"></a>⚠️ `LIB-19` Hidden symbol pin that is not grouped with a visible pin of the same meaning (an N.C. or a signal pin hidden under GND, a supply pin joining its net by name); strict: every hidden pin ≈ WIRE-10 · impl: easy (netlist) · [📖](checks/lib/lib-19.md) <!-- 6 Nov 2026; TPD6S300A pins 16 / 17 -->
- <a id="lib-20" class="berc-done"></a>ℹ️ `LIB-20` Board places a footprint other than the one its symbol's own `Footprint` field names (a library migration half done, or a deliberate per-instance override) · impl: easy (TOOL-10) · [📖](checks/lib/lib-20.md) <!-- 13 Nov 2026 -->
- <a id="lib-21" class="berc-done"></a>⚠️ `LIB-21` Symbol or its footprint in a library outside the project's allowed set (a vendor library migration not finished, a stock part that should be a local copy) · impl: easy (TOOL-10, CFG-2) · [📖](checks/lib/lib-21.md) <!-- 13 Nov 2026 -->
- <a id="lib-22" class="berc-in-progress"></a>⚠️ `LIB-22` Footprint's 3D model file missing or unreadable (a `${VAR}` nothing sets, no file at the path, not a STEP file the reader can parse) · impl: easy (IMP-21, IMP-20) · [📖](checks/lib/lib-22.md) <!-- 13 Nov 2026, TOOL-12 -->
- <a id="lib-23" class="berc-in-progress"></a>⚠️ `LIB-23` 3D model reaches out of the footprint's courtyard ≈ LAY-3 · impl: mid (TOOL-12) · [📖](checks/lib/lib-23.md) <!-- 13 Nov 2026, TOOL-12 -->
- <a id="lib-24" class="berc-in-progress"></a>⚠️ `LIB-24` Copper pad with no lead of the 3D model over it: the model is offset, turned or for another package · impl: mid (TOOL-12) · [📖](checks/lib/lib-24.md) <!-- 13 Nov 2026, TOOL-12 -->
- <a id="lib-25" class="berc-done"></a>⚠️ `LIB-25` 3D model scaled (a scale other than 1): drawn at a size the package is not · impl: easy (IMP-21) · [📖](checks/lib/lib-25.md) <!-- 13 Nov 2026, TOOL-12 -->
- <a id="lib-26" class="berc-in-progress"></a>💡 `LIB-26` 3D model file not in millimetres (metres, inches) · impl: easy (IMP-20) · [📖](checks/lib/lib-26.md) <!-- 13 Nov 2026, TOOL-12 -->
- <a id="lib-27" class="berc-done"></a>⚠️ `LIB-27` 3D model turned by an angle that is not a multiple of 90° · impl: easy (IMP-21) · [📖](checks/lib/lib-27.md) <!-- 13 Nov 2026, TOOL-12 -->
- <a id="lib-28" class="berc-done"></a>💡 `LIB-28` Footprint with copper pads and no 3D model shown (none, or every one hidden) · impl: easy (IMP-21) · [📖](checks/lib/lib-28.md) <!-- 13 Nov 2026, TOOL-12 -->
- <a id="lib-29" class="berc-done"></a>⚠️ `LIB-29` Placed symbol carrying a `ki_` field (`ki_fp_filters`, `ki_keywords`): library-symbol properties that KiCad's schematic parity then reports as missing in the footprint · impl: easy · [📖](checks/lib/lib-29.md) <!-- 26 Nov 2026 -->
- <a id="lib-30" class="berc-planned"></a>⚠️ `LIB-30` Dropped, never reuse: the `mx3:` Datasheet link check; KiCad's datasheet handler now passes the Mpn fields to `mx3 d` · impl: easy · [📖](checks/lib/lib-30.md)
- <a id="lib-31" class="berc-done"></a>⚠️ `LIB-31` Footprint's SMD or through-hole attribute disagrees with its pads (a QFN with thermal vias or a USB-C receptacle with shell pegs marked through-hole): wrong position files and BOM-3 mix ≈ BOM-3 · impl: easy (TOOL-3) · [📖](checks/lib/lib-31.md) <!-- 29 Nov 2026 -->

## Layout

### 📐 LAY - Layout, placement and fabrication
- <a id="lay-1" class="berc-in-progress"></a>🛑 `LAY-1` Schematic and layout match · impl: mid (TOOL-2, TOOL-3) · [📖](checks/lay/lay-1.md) <!-- CHK-229 -->
- <a id="lay-2" class="berc-planned"></a>⚠️ `LAY-2` Parts in component areas, test points in designated areas, nothing in forbidden areas · impl: hard (TOOL-3, CFG-2) · [📖](checks/lay/lay-2.md) <!-- CHK-154 -->
- <a id="lay-3" class="berc-planned"></a>⚠️ `LAY-3` Auto courtyard check and fix · impl: hard (TOOL-3) · [📖](checks/lay/lay-3.md) <!-- CHK-219 -->

    Check that cortyard is equidistant from 3D boundary.

    Add a proper one if requested.

- <a id="lay-4" class="berc-in-progress"></a>💡 `LAY-4` Check stackup · impl: mid (TOOL-3) · [📖](checks/lay/lay-4.md) <!-- CHK-232 -->

    SGGS for 4L recommend

- <a id="lay-5" class="berc-in-progress"></a>⚠️ `LAY-5` Stitching vias · impl: hard (TOOL-3, CFG-2) · [📖](checks/lay/lay-5.md) <!-- CHK-233 -->

    6 vias in each wavelength of highest frequency signal to not excite the cavity

    [https://youtu.be/kdCJxdR7L_I?si=rVgj4WJCnR0p1eez](https://youtu.be/kdCJxdR7L_I?si=rVgj4WJCnR0p1eez)

- <a id="lay-6" class="berc-in-progress"></a>⚠️ `LAY-6` Polarized part or IC without a pin-1 / polarity mark on the silk · impl: hard (TOOL-3) · [📖](checks/lay/lay-6.md) <!-- 21 Oct 2026 -->
- <a id="lay-7" class="berc-done"></a>💡 `LAY-7` Test points without their net name on the silk · impl: mid (TOOL-3) · [📖](checks/lay/lay-7.md) <!-- 21 Oct 2026 -->
- <a id="lay-8" class="berc-done"></a>⚠️ `LAY-8` No fiducials (three global, local ones at fine-pitch parts) on a machine-assembled board · impl: mid (TOOL-3, CFG-2) · [📖](checks/lay/lay-8.md) <!-- 21 Oct 2026 -->
- <a id="lay-9" class="berc-in-progress"></a>💡 `LAY-9` No tooling holes or panel rails planned · impl: mid (TOOL-3, CFG-2) · [📖](checks/lay/lay-9.md) <!-- 21 Oct 2026 -->
- <a id="lay-10" class="berc-done"></a>💡 `LAY-10` Large pads (exposed pads, screw pads, big THT) with a full paste aperture: window-pane it · impl: mid (TOOL-3) · [📖](checks/lay/lay-10.md) <!-- 21 Oct 2026 -->
- <a id="lay-11" class="berc-in-progress"></a>💡 `LAY-11` Small parts (0402 and under) packed too closely for hand assembly where hand assembly is planned · impl: hard (TOOL-3, CFG-2) · [📖](checks/lay/lay-11.md) <!-- 21 Oct 2026 -->
- <a id="lay-12" class="berc-in-progress"></a>⚠️ `LAY-12` Big THT pads or connector pins into a plane without thermal relief: hard to solder · impl: mid (TOOL-3) · [📖](checks/lay/lay-12.md) <!-- 21 Oct 2026 -->
- <a id="lay-13" class="berc-in-progress"></a>🛑 `LAY-13` Track barely touching a via or pad it should connect to (DRC passes, the connection is a sliver) · impl: hard (TOOL-3) · [📖](checks/lay/lay-13.md) <!-- 21 Oct 2026 -->
- <a id="lay-14" class="berc-in-progress"></a>🛑 `LAY-14` Creepage and clearance below the requirement across high voltage and isolation barriers · impl: hard (TOOL-3, CFG-2) · [📖](checks/lay/lay-14.md) <!-- 21 Oct 2026 -->
- <a id="lay-15" class="berc-in-progress"></a>⚠️ `LAY-15` Mounting holes without a decision (grounded, chassis, or isolated with a keepout), or without clearance for the screw head and washer · impl: hard (TOOL-3) · [📖](checks/lay/lay-15.md) <!-- 21 Oct 2026 -->
- <a id="lay-16" class="berc-in-progress"></a>⚠️ `LAY-16` Trace width below the current it carries (per net current, from the project data) · impl: hard (TOOL-3, CFG-2) · [📖](checks/lay/lay-16.md) <!-- 21 Oct 2026 -->
- <a id="lay-17" class="berc-in-progress"></a>⚠️ `LAY-17` Decoupling capacitor far from the pin it serves · impl: hard (TOOL-3, NET-7) · [📖](checks/lay/lay-17.md) <!-- 21 Oct 2026 -->
- <a id="lay-18" class="berc-in-progress"></a>💡 `LAY-18` No keepout under the antenna or around the crystal · impl: hard (TOOL-3) · [📖](checks/lay/lay-18.md) <!-- 21 Oct 2026 -->
- <a id="lay-19" class="berc-planned"></a>💡 `LAY-19` Assembly drawing without the marking codes of parts that are hard to tell apart · impl: judgement (CFG-5) · [📖](checks/lay/lay-19.md) <!-- 21 Oct 2026 -->
- <a id="lay-20" class="berc-done"></a>💡 `LAY-20` Pin-1 orientation differs between connectors of one type on the board · impl: mid (TOOL-3) · [📖](checks/lay/lay-20.md) <!-- 21 Oct 2026 -->
- <a id="lay-21" class="berc-in-progress"></a>💡 `LAY-21` Silk without revision, date code or a blank for serial and assembly revision · impl: mid (TOOL-3) · [📖](checks/lay/lay-21.md) <!-- 21 Oct 2026 -->
- <a id="lay-22" class="berc-in-progress"></a>⚠️ `LAY-22` Copper or parts too close to the board edge or a V-score line (copper under 0.5 mm, parts under 3 mm) · impl: hard (TOOL-3) · [📖](checks/lay/lay-22.md) <!-- 21 Oct 2026 -->
- <a id="lay-23" class="berc-in-progress"></a>💡 `LAY-23` Silk over pads or vias, text too small for the fab, bottom text not mirrored · impl: hard (TOOL-3) · [📖](checks/lay/lay-23.md) <!-- 21 Oct 2026 -->
- <a id="lay-24" class="berc-in-progress"></a>💡 `LAY-24` Fab notes without the stackup, controlled-impedance nets and targets, or an IPC-356 netlist (catches inverted inner layers) · impl: judgement (CFG-2) · [📖](checks/lay/lay-24.md) <!-- 21 Oct 2026 -->
- <a id="lay-25" class="berc-in-progress"></a>💡 `LAY-25` Hot parts next to oscillators, references, ADCs or temperature sensors · impl: hard (TOOL-3, RPT-2, NET-7) · [📖](checks/lay/lay-25.md) <!-- 21 Oct 2026 -->

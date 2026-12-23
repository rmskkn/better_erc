# `DRV-11` MOSFET body diode conducting in the off state

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The direction of each MOSFET's body diode (from its channel type and its source and drain pins), what supplies the nets on both sides, and what drives its gate.

**What it catches.** A MOSFET used as a switch whose body diode is forward-biased in normal operation, so it conducts when the FET is meant to be off: source and drain swapped in the symbol or the wiring, or a load switch oriented so the load is fed through the diode.

**Why it matters.** The FET then switches nothing. The load gets power through the diode, a diode drop low; the "off" state does not exist, and the FET dissipates the diode drop times the load current when it should be fully on.

**Example.** A PMOS high-side switch drawn with its drain on the battery and its source on the load: the load sits at VBAT − 0.7 V whether the gate is driven or not. Another case is an I2C bus switch made of a single PMOS with its source on the bus side: a low driven from the bus reaches the level translator (TXS0102) through the body diode at about 0.6 V, which calls for a check of the low-level margin at 1.8 V.

**How to check.** For each FET, compare the source and drain nets in the off state; for a PMOS the body diode conducts when the drain is above the source, for an NMOS when the source is above the drain. The check reports a FET whose diode leads from a supplied rail to a net nothing else supplies, or from a load to ground, and only when logic (an MCU, SoC, FPGA or gate, also through a transistor) or a button switches the gate.

**Not reported.** A body diode that conducts on purpose: a reverse-polarity FET (its gate is tied to a rail or ground), an ideal diode (its controller drives the gate), a bidirectional level shifter (its gate is on a rail) and a back-to-back pair. Also not reported: a FET whose load side has another source, a connector or an IC pin of unknown use, since the board does not say which way power flows, and one that joins two rails of different voltage, which is [`SHORT-9`](../short/short-9.md).

The default of `feed_ohms` is a chosen value, not a datasheet figure.

**Fix.** Swap source and drain (PMOS high-side switch: source on the supply), or use a back-to-back pair (`DRV-6`).

**References.** AN11158 §2.2 "Pinning information", §2.6.2.4 "Diode characteristics"; SLVA139 Figure 3 "PMOS FET in the Power Path"; SLVAE57 §4.1.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRV-11"]`, or for one run with `--set DRV-11.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRV-11.feed_ohms` | 100 ohm | the largest series resistor that still counts as a supply path |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-11` reports on it.

### `drv-11_body_diodes`

<div class="berc-sheet" markdown>
![The test schematic drv-11_body_diodes](../../assets/schematics/drv-11_body_diodes.svg#only-light){ width="2272" }
![The test schematic drv-11_body_diodes](../../assets/schematics/drv-11_body_diodes-dark.svg#only-dark){ width="2272" }
</div>

```text
  error      DRV-11 #5yh    the body diode of Q4 conducts from +3V3 (D pin) to /VSENS (S pin) when U1.5 (PA2) turns Q4 off: /VSENS stays powered, a diode drop away
                            net +3V3, net /VSENS, part Q4
                            related: pin U1.5
                            fix: swap source and drain, or put a second MOSFET back to back with it
  error      DRV-11 #nk3    the body diode of Q1 conducts from +5V (D pin) to /VLOAD_A (S pin) when U1.3 (PA0) turns Q1 off: /VLOAD_A stays powered, a diode drop away
                            net +5V, net /VLOAD_A, part Q1
                            related: pin U1.3
                            fix: swap source and drain, or put a second MOSFET back to back with it
  error      DRV-11 #pre    the body diode of Q3 conducts from /LOAD_B (S pin) to GND (D pin) when U1.4 (PA1) turns Q3 off: the load on /LOAD_B stays on, a diode drop away
                            net /LOAD_B, net GND, part Q3
                            related: pin U1.4
                            fix: swap source and drain, or put a second MOSFET back to back with it
```

DRV-11 also fires on the test schematics of other checks: `drv-6_back_to_back`.

<!-- berc:generated-end -->

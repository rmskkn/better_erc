# `BOOT-9` Strapping pin shared with a peripheral signal without a series resistor

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-12, IMP-1 |

**Missing:** straps of ESP32 and other MCUs, cards on a strap, pulls of MCUs without reset data.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The pins that the part data marks as straps (Ethernet PHYs, USB hubs) and the BOOT0 pins of STM32 MCUs that read them as delivered; the resistors that set their level, and the pins of other chips on the same net or behind resistors. Straps of ESP32 and other MCUs, and cards on a strap, are not judged.

**What it catches.** A strap pin that also carries a peripheral signal (an SD data line, a UART, an LED, a PHY input), with the peripheral connected directly instead of through a series resistor.

**Why it matters.** During the latch window the peripheral's input clamp, pull or leakage loads the strap; the strap resistor must win. A series resistor between the strap node and the peripheral keeps the peripheral's influence small during reset and costs little at signal speed. LAN8720A asks for an external strap resistor whenever a strap pin drives a load (LAN8720A §3.7).

**Example.** ESP32 GPIO2 (a boot-mode strap) wired straight to an SD card's D0 with its 10 kΩ pull-up: GPIO2 must be low or floating for download mode, and the card's pull-up makes flashing over UART fail until the card is removed.

**How to check.** better_erc (`erc_checks/src/boot/boot_9.rs`) takes each strap with one certain level, from a strap resistor or from the pull inside the part, and reports a pin of another chip that works against it at reset:

- A pull inside the other chip, opposite to a strap that has only its own internal pull. Both are tens of kiloohms, so the level between them is not certain. RP2350 GPIOs are pulled down in reset, which works against the pull-ups on the MODE straps of a LAN8720A. A strap resistor of a few kiloohms settles it.
- An output: a pin that the part data says is driven at reset, the UART output of a chip that runs no firmware of the board (high while idle), or a clock output. The strap resistor and the series resistor make a divider; the finding needs a strap that moves by more than `load_share_max` of the supply. An output directly on a strap always does.

`load_share_max` (30 %) is a chosen value: it keeps a strap inside the usual CMOS input levels of 30 % and 70 %.

The pins of an MCU without reset data, a series resistor whose value does not read, and a pull against a strap resistor are not reported. An LED on a strap is `ETH-7`'s, an address strap of a PHY without its own resistor is `ETH-4`'s, the receive output of a bus transceiver on a boot pin is `MUX-4`'s.

**Fix.** An external strap resistor against a pull; a series resistor of several times the strap resistor towards an output; or move one of the two functions.

**References.** LAN8720A §3.7; ESP32 Table 3-3; ESP32 checklist (Strapping Pins, SDIO).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BOOT-9"]`, or for one run with `--set BOOT-9.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BOOT-9.load_share_max` | 0.3 | largest share of the supply by which a driven signal may move a strap off its level, by its series resistor against the strap resistor |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOOT-9` reports on it.

### `boot-9_loaded_straps`

<div class="berc-sheet" markdown>
![The test schematic boot-9_loaded_straps](../../assets/schematics/boot-9_loaded_straps.svg#only-light){ width="2761" }
![The test schematic boot-9_loaded_straps](../../assets/schematics/boot-9_loaded_straps-dark.svg#only-dark){ width="2761" }
</div>

```text
  warning    BOOT-9 #j6c    straps U1.6 (CRS_DV/MODE2), U1.7 (RXD1/MODE1) and U1.8 (RXD0/MODE0) are held high at reset only by the pull inside the part, and a pull inside another part, at U2.2 (GPIO0), U2.3 (GPIO1) and U2.4 (GPIO2), works against it: the level read is not certain
                            pin U1.6, pin U1.7, pin U1.8
                            related: part U2, pin U2.2, pin U2.3, pin U2.4
                            U1.8 = read at reset (DS00002165B table 2-1 p. 7, note 2-3 p. 8) (partdb builtin:microchip/lan8720a.toml LAN8720A)
                            U2.2 = pulled down in reset (partdb builtin:raspberrypi/rp2350.toml RP2350)
                            U1.7 = read at reset (DS00002165B table 2-1 p. 7, note 2-3 p. 8) (partdb builtin:microchip/lan8720a.toml LAN8720A)
                            U2.3 = pulled down in reset (partdb builtin:raspberrypi/rp2350.toml RP2350)
                            U1.6 = read at reset (DS00002165B table 2-1 p. 8, note 2-3 p. 8) (partdb builtin:microchip/lan8720a.toml LAN8720A)
                            U2.4 = pulled down in reset (partdb builtin:raspberrypi/rp2350.toml RP2350)
                            fix: a strap resistor of a few kΩ to the high level on each of these pins
  warning    BOOT-9 #bv6    strap U7.61 (PB8-BOOT0) is held low at reset by R4, but U8.2 (TXD) drives the line without enough resistance in between, so the strap does not win
                            pin U7.61
                            related: part R4, part U8, pin U8.2
                            U7.61 = BOOT0, read at reset (vendor MCU pin data)
                            U8.2 = a UART output, high while idle (sch boot-9_loaded_straps.kicad_sch)
                            R4 strap resistance = 10 kΩ (derived sum of the resistors to the rail or ground)
                            fix: a series resistor towards U8 of several times the strap resistor, or another pin for the signal
                            input in1:924e920ff14c3d3e
```

<!-- berc:generated-end -->

# `USB-14` Hub straps and upstream VBUS detect not per the datasheet

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-7, CFG-2, CFG-5 |

**Missing:** self- or bus-powered mode against the supply; port-disable and charging straps; hubs other than USB2512B/13B/14B.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** USB hubs with part data: the VBUS detect input, the mode and strap pins, and what the upstream lines and the lines of each port go to.

**What it catches.**

| Fault | Severity |
|---|---|
| VBUS detect is not connected | error |
| A mode pin has no resistor and nothing else on its net, or a strap pin while the hub reads its straps | error |
| VBUS detect is held high from the hub's own supply, although the host is behind a USB connector | warning |
| The straps mark a port as non-removable that goes to a USB connector | warning |
| The straps mark a port as removable that goes to an MCU, SoC, FPGA or hub on the board | suggestion |

**Why it matters.** Hubs read their straps once at reset and then behave accordingly. A pin with no pull inside and none outside reads at random, and the hub may wait for a controller or an EEPROM that is not there. With VBUS detect tied high, the hub signals a connection without a host, and the host can no longer reset it by switching VBUS. Wrong non-removable straps give the host a false description of the ports, which also counts in USB compliance tests.

**Example.** A self-powered USB2514B has its upstream port on a Type-C receptacle, and VBUS_DET goes to 3.3 V through 10 kΩ. The datasheet asks for a 2:1 divider from the upstream VBUS on a detachable hub.

**How to check.** Take the strap table and the pin rules from the hub's datasheet and compare them with the nets. better_erc knows the USB2512B, USB2513B and USB2514B; other hubs need a `[part.usb_hub]` table, see [The part database](../../part-database.md#usb-hubs). VBUS detect on the hub's supply is right if the host is soldered to the same board, and also if that supply is made from the upstream VBUS alone. The non-removable straps are judged only while the hub reads its straps, that is, without SMBus or EEPROM configuration. Not judged: whether the self-powered or bus-powered mode fits the board's supply, and the port disable and battery charging straps. A hub that waits for a controller is `BOOT-8`.

**Fix.** Wire each strap per the datasheet for the intended mode, and VBUS detect from the upstream VBUS through the datasheet's divider. Soldered devices belong on the first ports, because the straps count from port 1.

**References.** USB251xB datasheet DS00001692E, table 3-2 (VBUS_DET, NON_REM[1:0]), §3.3.1 and table 5-1; USB2514B hardware design checklist DS00004541A, §5.1 and §8.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only USB-14` reports on it.

### `usb-14_hub_straps`

<div class="berc-sheet" markdown>
![The test schematic usb-14_hub_straps](../../assets/schematics/usb-14_hub_straps.svg#only-light){ width="2521" }
![The test schematic usb-14_hub_straps](../../assets/schematics/usb-14_hub_straps-dark.svg#only-dark){ width="2521" }
</div>

```text
  error      USB-14 #8wp    nothing holds U2.22 (SDA/SMBDATA/NON_REM1) and U2.25 (HS_IND/CFG_SEL1) of U2, which reads its configuration there at reset and has no pull inside: it may start in any mode
                            part U2
                            related: pin U2.22, pin U2.25
                            U2 configuration = DS00001692E table 3-2 p. 12-14, table 5-1 p. 19; DS00004541A section 8.0 p. 11 (partdb builtin:microchip/usb251xb.toml USB251xB)
                            fix: a resistor to the supply or to ground at each pin, for the configuration the board needs
  error      USB-14 #ss8    U4.27 (VBUS_DET) is not connected: U4 watches the host's VBUS there and may never connect to the host
                            part U4
                            related: pin U4.27
                            U4 configuration = DS00001692E table 3-2 p. 12-14, table 5-1 p. 19; DS00004541A section 8.0 p. 11 (partdb builtin:microchip/usb251xb.toml USB251xB)
                            fix: the upstream connector's VBUS through the divider of the datasheet
  warning    USB-14 #8kn    U1.27 (VBUS_DET) is held high from U1's own supply +3V3, but the host is behind J1: the hub signals a connection with no host there, and does not see the host switch VBUS off
                            part U1
                            related: net +3V3, part J1, pin U1.27
                            U1 configuration = DS00001692E table 3-2 p. 12-14, table 5-1 p. 19; DS00004541A section 8.0 p. 11 (partdb builtin:microchip/usb251xb.toml USB251xB)
                            fix: the upstream connector's VBUS through the divider of the datasheet
  warning    USB-14 #h5m    U3.22 (SDA/SMBDATA/NON_REM1) and U3.28 (SUSP_IND/LOCAL_PWR/NON_REM0) mark the first 1 ports of U3 as soldered devices, but port 1 goes to J3: the host is told that nothing can be unplugged there
                            part U3
                            related: part J3, pin U3.22, pin U3.28
                            U3 configuration = DS00001692E table 3-2 p. 12-14, table 5-1 p. 19; DS00004541A section 8.0 p. 11 (partdb builtin:microchip/usb251xb.toml USB251xB)
                            fix: straps that count the ports with soldered devices, which have to be the first ones
                            input in1:f3a7c92462600ced
```

<!-- berc:generated-end -->

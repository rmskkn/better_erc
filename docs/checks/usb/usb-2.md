# `USB-2` No overvoltage protection on Type-C CC and SBU

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-10 |

**Data it needs:** graph, part classes, values, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** CC and SBU contacts of each Type-C connector, the resistors and clamps on the way to the first IC pin, that pin's absolute maximum (part database), and the highest VBUS of the port: from the project file, else 20 V when a USB Power Delivery controller sits on CC.

**What it catches.** CC1, CC2, SBU1 or SBU2 of a Type-C connector reaching an IC pin rated below the highest VBUS of the port, with nothing in between that takes the short. A port protector passes when its connector side is rated for that VBUS. So does a series resistor of 100 Ω or more in front of a Zener or TVS, also with more resistors behind the clamp, or one of 10 kΩ or more alone. A TVS directly on the line does not count: it takes the full current of the short. A port that stays at 5 V is left out, and so is a pin without a rating in the part database.

**Why it matters.** On a Type-C receptacle CC and SBU sit right next to VBUS (A4/A5 and B8/B9). A tilted plug, a bent contact, debris or a non-compliant cable can short them, and with USB PD VBUS may be 20 V. Ringing on a hot short can reach twice the settled voltage. A CC/PD controller or MCU pin rated 5.5 V dies, and with it the port. At 5 V only, most parts survive; the risk is real once the port negotiates more.

**Example.** A board routes CC and SBU of a PD-capable receptacle straight to MCU pins (UCPD on CC, SWD on SBU), with no port protector fitted. A CC or SBU short to a 20 V PD VBUS then lands on pins rated far below it.

**How to check.** Follow each CC and SBU net from the connector to the first IC pin. A port protector must be on the path, or the IC pin itself must be rated for the highest VBUS the port can see. State that voltage in the project file under `[nets]` when a Power Delivery port never asks for 20 V. `clamp_series_min` (100 Ω) and `series_min` (10 kΩ) are chosen values, not figures of a standard. The 20 V taken for a Power Delivery port leaves out the extended power range: state the voltage of such a port in the project file.

**Fix.** A Type-C port protector on CC and SBU (TPD6S300A for both, TCPP01-M12 for sinks); for a 5 V-only port a series resistor plus a clamp may do, but say so.

**References.** TPD6S300A §8.3.1 (short-to-VBUS protection, 24 V DC, ringing to ~2×), §9.2.2.4; AN5225 §14.1 (ESD/EOS protection: 20 V-compliant parts for CC and SBU); Type-C Table 3-4 (pin positions).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."USB-2"]`, or for one run with `--set USB-2.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `USB-2.vbus_max` | 5.5 V | the highest VBUS of a port with no USB Power Delivery and no voltage in the project file |
| `USB-2.pd_vbus_max` | 20 V | the highest VBUS taken for a port with a USB Power Delivery controller on CC, unless the project file states the net's voltage |
| `USB-2.clamp_series_min` | 100 ohm | the least series resistance in front of a clamp that counts the pair as protection |
| `USB-2.series_min` | 10000 ohm | the series resistance that counts as protection without a clamp |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only USB-2` reports on it.

### `usb-2_side_contacts`

<div class="berc-sheet" markdown>
![The test schematic usb-2_side_contacts](../../assets/schematics/usb-2_side_contacts.svg#only-light){ width="1909" }
![The test schematic usb-2_side_contacts](../../assets/schematics/usb-2_side_contacts-dark.svg#only-dark){ width="1909" }
</div>

```text
  warning    USB-2 #kbv     Type-C J1: J1.A8 (SBU1) and J1.B8 (SBU2) with no overvoltage protection to U1.1 (1D+) and U1.2 (1D-), rated for 7 V at most, while VBUS can reach 20 V: a contact shorted to the VBUS contact beside it destroys the part
                            part J1, part U1, pin J1.A8, pin J1.B8
                            related: net /SBU1_1, net /SBU2_1, net /VBUS_1, pin U1.1, pin U1.2
                            highest VBUS = 20 V (project usb-2_side_contacts.berc.toml nets."/VBUS_1".voltage)
                            U1.1 absolute maximum = 7 V (SCDS277C tables 5.1 and 5.3 p. 4) (partdb builtin:ti/ts3usb221a.toml TS3USB221A)
                            U1.2 absolute maximum = 7 V (SCDS277C tables 5.1 and 5.3 p. 4) (partdb builtin:ti/ts3usb221a.toml TS3USB221A)
                            fix: a Type-C port protector on CC and SBU, whose connector side stands the highest VBUS
                            input in1:e7696991644cd87a
  warning    USB-2 #nwg     Type-C J2: J2.A8 (SBU1) and J2.B8 (SBU2) with no overvoltage protection to U2.1 (1D+) and U2.2 (1D-), rated for 7 V at most, while VBUS can reach 20 V (U21 negotiates Power Delivery): a contact shorted to the VBUS contact beside it destroys the part (estimate)
                            part J2, part U2, pin J2.A8, pin J2.B8
                            related: net /SBU1_2, net /SBU2_2, net /VBUS_2, part U21, pin U2.1, pin U2.2
                            highest VBUS = 20 V (assumed U21 can negotiate Power Delivery: VBUS up to `pd_vbus_max` unless the project file states less)
                            U2.1 absolute maximum = 7 V (SCDS277C tables 5.1 and 5.3 p. 4) (partdb builtin:ti/ts3usb221a.toml TS3USB221A)
                            U2.2 absolute maximum = 7 V (SCDS277C tables 5.1 and 5.3 p. 4) (partdb builtin:ti/ts3usb221a.toml TS3USB221A)
                            fix: a Type-C port protector on CC and SBU, whose connector side stands the highest VBUS
                            input in1:f393c8c0061290cf
```

USB-2 also fires on the test schematics of other checks: `rate-19_pd_vbus_ratings`, `usb-13_vbus_sense`, `usb-1_no_rd`, `usb-20_dead_battery`, `usb-7_two_terminations`.

<!-- berc:generated-end -->

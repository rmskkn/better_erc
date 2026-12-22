# `USB-10` Plug or captive cable with Rd on both CC pins

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on IMP-6 |

**Data it needs:** graph, part classes, values, rails.

<!-- berc:facts-end -->

**Looks at.** Type-C plug (or captive cable) pins, resistors to ground.

**What it catches.** A Type-C *plug* (a dongle, a thumb drive, a captive cable's end) with a 5.1 kΩ Rd on A5 and another on B5.

**Why it matters.** A plug has only one CC contact, A5. B5 in a plug is VCONN, the supply for the electronics in a cable or accessory. Rd on both pins of a plug shows the host Rd/Rd, which the spec reserves for Debug Accessory Mode, so the host may enter debug mode instead of USB, or not attach as a sink at all.

**Example.** A USB-C thumb-drive design copied from a receptacle reference keeps "one 5K1 per CC": the plug now shows Rd/Rd. A plug whose CC (A5) and VCONN (B5) go to a PD controller, which sets the role, is right.

**How to check.** On parts whose symbol or footprint is a Type-C plug (or a captive cable entry in the project), resistors to ground on both A5 and B5.

**Fix.** Rd on A5 only; B5 open or used as VCONN where the design is a VCONN-powered device.

**References.** Type-C §2.5 (VCONN), §3.4.3 (captive cable assembly), Table 4-10 (Rd/Rd = Debug Accessory Mode attached), §3.5.3 item 1 ("Pin A5 (CC) of the USB Type-C plug shall be connected to GND through a resistor Rd") for the legacy cable plugs.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only USB-10` reports on it.

### `usb-10_plug_rd`

<div class="berc-sheet" markdown>
![The test schematic usb-10_plug_rd](../../assets/schematics/usb-10_plug_rd.svg#only-light){ width="2105" }
![The test schematic usb-10_plug_rd](../../assets/schematics/usb-10_plug_rd-dark.svg#only-dark){ width="2105" }
</div>

```text
  error      USB-10 #fce    Type-C plug P1: P1.A5 (CC) and P1.B5 (VCONN) both go to ground through R1 and R2: the host sees Rd/Rd, a Debug Accessory, and may not attach as a sink
                            part P1, part R1, part R2, pin P1.A5, pin P1.B5
                            fix: Rd on A5 (CC) only; B5 open, or used as VCONN where the design is VCONN-powered
```

USB-10 also fires on the test schematics of other checks: `usb-18_cc_protection`.

<!-- berc:generated-end -->

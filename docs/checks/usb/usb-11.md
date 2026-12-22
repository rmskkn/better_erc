# `USB-11` USB 2.0 wired to one orientation only

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, part classes, values.

<!-- berc:facts-end -->

**Looks at.** D+/D− pins of the receptacle.

**What it catches.** A Type-C receptacle where A6 (Dp1) and B6 (Dp2), or A7 (Dn1) and B7 (Dn2), are not on the same net.

**Why it matters.** The plug carries D+/D− on one side only (B6/B7 "should not be present in the plug"), so which receptacle row is live depends on how the plug is turned. With only one row wired, USB works in one orientation and not after flipping the cable, the exact failure Type-C was meant to remove. The two rows are shorted on the board, close to the receptacle, with a stub of no more than 3.5 mm.

**Example.** A receptacle has A6 and A7 wired to the USB hub, and B6 and B7 left open: the board enumerates with the plug one way up and not the other. A plug that uses A6/A7 only is correct: the check must look at receptacles, not plugs.

**How to check.** For each Type-C receptacle, A6 and B6 on one net, A7 and B7 on one net (directly, through 0 Ω, or through a part that joins them by design, such as a mux).

**Fix.** Join the rows at the receptacle; route the stub short.

**References.** Type-C Table 3-4 note 1, Table 3-5 note 2 (USB 2.0 pairs, 3.5 mm stub), §4.5.1.1 (USB 2.0 flip-ability by shorting D+ and D− pins).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only USB-11` reports on it.

### `usb-11_one_orientation`

<div class="berc-sheet" markdown>
![The test schematic usb-11_one_orientation](../../assets/schematics/usb-11_one_orientation.svg#only-light){ width="2906" }
![The test schematic usb-11_one_orientation](../../assets/schematics/usb-11_one_orientation-dark.svg#only-dark){ width="2906" }
</div>

```text
  error      USB-11 #tz4    Type-C receptacle J4: D- J4.A7 (D-) and J4.B7 (D-) are on two nets, /USB4_DM and /USB4_DM_B: USB works in one plug orientation only
                            net /USB4_DM, net /USB4_DM_B, part J4, pin J4.A7, pin J4.B7
                            fix: join the rows at the receptacle (A6 to B6, A7 to B7), stub under 3.5 mm
  error      USB-11 #aa8    Type-C receptacle J1: D+ J1.A6 (D+) and J1.B6 (D+) are not both wired: only one is on /USB_DP: USB works in one plug orientation only
                            net /USB_DP, part J1, pin J1.A6, pin J1.B6
                            fix: join the rows at the receptacle (A6 to B6, A7 to B7), stub under 3.5 mm
```

<!-- berc:generated-end -->

# `USB-7` More than one Rd or Rp on a CC line

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-12, IMP-6 |

**Data it needs:** graph, part classes, values, rails.

<!-- berc:facts-end -->

**Looks at.** CC nets of each Type-C connector, through series resistors and port protectors (connector side `C_CC1`, `CC1C` or `CC1c`, system side `CC1` or `CC1S`): the resistors to ground and to a rail, and the IC pins that terminate CC internally (UCPD pins by the MCU's pin data, a controller's `CC` pins by name).

**What it catches.** Two terminations on one CC pin: a fixed 5.1 kΩ next to a PD controller or MCU (STM32 UCPD) that switches its own Rd on, several pull-downs that together make less than an Rd, or two Rp. An Rp and an Rd on one line are left to `IO-16`; on a line that joins two connectors, one at each end is the normal state.

**Why it matters.** The Rd and Rp values in the spec are the total resistance seen at the pin, including every internal and parallel path. Two Rd in parallel make ~2.55 kΩ, outside the 5.1 kΩ ±20 % window: the sink reads the advertised current one step low, and against a default-current Rp the voltage sits at the Ra threshold, so some sources see a powered cable and no sink. BMC messaging does not care about the DC level, but the port is out of spec and fragile.

**Example.** A receptacle has a fixed 5.1 kΩ Rd on both CC lines, so the board powers up from a C-to-C host with an unprogrammed MCU. The CC lines also reach the UCPD of an STM32, which switches its own Rd on together with its receivers, so enabling PD makes 5.1 kΩ ∥ 5.1 kΩ. Against a 56 kΩ default Rp that is ~0.22 V on CC, at the 0.2 V Ra threshold.

**How to check.** On each CC net count the resistors to ground and to a rail, plus the IC pins whose function includes CC termination (UCPD CCx, TCPC CC). More than one Rd or more than one Rp that can be present together is a finding. A port protector's dead-battery Rd beside a fixed Rd is not checked: look at it by hand. `rp_max` (100 kΩ) is a chosen value, not a figure of a standard: the largest Rp of the standard is 56 kΩ.

**Fix.** One termination per pin: either the fixed resistor (and no PD) or the controller's own Rd, with the dead-battery Rd of the controller or the port protector covering the unpowered case (STM32: DBCCx tied to CCx).

**References.** Type-C Table 4-27 note 2 and Table 4-28 note 2 (total resistance including internal and parallel paths), Table 4-29 (Ra 800 Ω-1.2 kΩ); AN5225 §11.3.1 (DBCC1/DBCC2, dead-battery Rd on UCPD).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."USB-7"]`, or for one run with `--set USB-7.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `USB-7.rd` | 5100 ohm | the sink termination Rd |
| `USB-7.tolerance` | 0.2 | how far a pull-down may be from `rd` and still be an Rd, as a fraction |
| `USB-7.rp_max` | 100000 ohm | the largest pull-up taken for an Rp (56 kΩ is the largest the standard has) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only USB-7` reports on it.

### `usb-7_two_terminations`

<div class="berc-sheet" markdown>
![The test schematic usb-7_two_terminations](../../assets/schematics/usb-7_two_terminations.svg#only-light){ width="1604" }
![The test schematic usb-7_two_terminations](../../assets/schematics/usb-7_two_terminations-dark.svg#only-dark){ width="1604" }
</div>

```text
  error      USB-7 #15z     /CC1_1 of Type-C J1 has the fixed Rd R11 beside U1.28 (PA8), which switches on an Rd of its own: two in parallel are about half of 5.1 kΩ, and a source may take the port for a powered cable
                            net /CC1_1, part R11, part U1
                            related: part J1, pin J1.A5, pin U1.28
                            U1.28 termination = Rd (derived a UCPD switches its own Rd onto its CC pins)
                            R11 = 5.1 kΩ (sch usb-7_two_terminations.kicad_sch)
                            rd = 5.1 kΩ (derived USB-7 default)
                            tolerance = 0.2 (derived USB-7 default)
                            fix: no fixed Rd where a controller terminates CC; its dead-battery Rd covers the unpowered board
  error      USB-7 #rq2     /CC1_2 of Type-C J2 has the pull-downs R21 and R23, together 2.55 kΩ, where 5.1 kΩ is the whole Rd: a source may take the port for a powered cable
                            net /CC1_2, part R21, part R23
                            related: part J2, pin J2.A5
                            R21 = 5.1 kΩ (sch usb-7_two_terminations.kicad_sch)
                            R23 = 5.1 kΩ (sch usb-7_two_terminations.kicad_sch)
                            rd = 5.1 kΩ (derived USB-7 default)
                            tolerance = 0.2 (derived USB-7 default)
                            fix: one 5.1 kΩ resistor from each CC pin to GND
  error      USB-7 #mvp     /CC1_3 of Type-C J3 has the pull-ups R31 and R33: together they advertise more current than either is meant to
                            net /CC1_3, part R31, part R33
                            related: part J3, pin J3.A5
                            R31 = 56 kΩ (sch usb-7_two_terminations.kicad_sch)
                            R33 = 56 kΩ (sch usb-7_two_terminations.kicad_sch)
                            rp_max = 100 kΩ (derived USB-7 default)
                            fix: one Rp on each CC pin, for the current the port can give
  error      USB-7 #e7t     /CC1_9 of Type-C J9 has the fixed Rd R91 beside U9.28 (PA8), which switches on an Rd of its own: two in parallel are about half of 5.1 kΩ, and a source may take the port for a powered cable
                            net /CC1_9, part R91, part U9
                            related: part J9, pin J9.A5, pin U9.28
                            U9.28 termination = Rd (derived a UCPD switches its own Rd onto its CC pins)
                            R91 = 5.1 kΩ (sch usb-7_two_terminations.kicad_sch)
                            rd = 5.1 kΩ (derived USB-7 default)
                            tolerance = 0.2 (derived USB-7 default)
                            fix: no fixed Rd where a controller terminates CC; its dead-battery Rd covers the unpowered board
  error      USB-7 #b0t     /CC2_1 of Type-C J1 has the fixed Rd R12 beside U1.27 (PB15), which switches on an Rd of its own: two in parallel are about half of 5.1 kΩ, and a source may take the port for a powered cable
                            net /CC2_1, part R12, part U1
                            related: part J1, pin J1.B5, pin U1.27
                            U1.27 termination = Rd (derived a UCPD switches its own Rd onto its CC pins)
                            R12 = 5.1 kΩ (sch usb-7_two_terminations.kicad_sch)
                            rd = 5.1 kΩ (derived USB-7 default)
                            tolerance = 0.2 (derived USB-7 default)
                            fix: no fixed Rd where a controller terminates CC; its dead-battery Rd covers the unpowered board
```

<!-- berc:generated-end -->

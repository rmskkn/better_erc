# `USB-3` Exposed SBU with a pull-down stronger than zSBUTermination

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, IMP-6 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The SBU contacts of each Type-C connector and their resistance to ground: resistors, ferrites, fuses and jumpers, through a port protector, and the pull-down inside an IC pin where the part data give it. Whether the port enters an alternate mode comes from the project file (`connectors.REF.usb_uses`), else from its SuperSpeed contacts.

**What it catches.** SBU1 or SBU2 of a port that enters no alternate mode, with less than zSBUTermination (950 kΩ) to ground.

**Why it matters.** The standard allows SBU on a port without USB4 or an alternate mode to be either open or weakly pulled down, no stronger than 950 kΩ, "functionally equivalent to an open circuit". The partner may use SBU for liquid detection or try an alternate mode, and a strong pull-down looks like a load or like liquid. A port that uses SBU for its own purpose must also meet the USB Safe State (0-1.5 V common mode) while switching.

**Example.** A receptacle's SBU1 goes to PA14 of an STM32 (SWCLK and BOOT0), which carries a 100 kΩ pull-down for BOOT0 plus the STM32's own SWCLK pull-down: well under 950 kΩ, on a host-facing port that never enters an alternate mode. SBU left unconnected is compliant.

**How to check.** For each SBU contact, add up the ways to ground through resistors and IC pull-downs, taking the largest resistance the datasheet gives for a pull-down; flag anything below 950 kΩ. A port is left out when `usb_uses` has `alternate_mode`, or when it states no uses and has SuperSpeed contacts wired. An analog switch ends the way, since it can be off by default. Pull-ups to a rail are not judged, nor is a pull-down that an IC has only at reset and the part data do not state.

**Fix.** Leave SBU open, or put a switch between SBU and the circuit that is off by default; use pull-downs of 1 MΩ or more where a defined level is needed.

**References.** Type-C §4.3 (SBU), Table 4-31 (zSBUTermination ≥ 950 kΩ), Appendix E Table E-1 (USB Safe State); AN5225 §8.1 (SBU open when no alternate mode).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."USB-3"]`, or for one run with `--set USB-3.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `USB-3.sbu_termination_min` | 950000 ohm | the least resistance from SBU to ground that a partner takes for an open contact (zSBUTermination) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only USB-3` reports on it.

### `usb-3_sbu_pull_downs`

<div class="berc-sheet" markdown>
![The test schematic usb-3_sbu_pull_downs](../../assets/schematics/usb-3_sbu_pull_downs.svg#only-light){ width="3842" }
![The test schematic usb-3_sbu_pull_downs](../../assets/schematics/usb-3_sbu_pull_downs-dark.svg#only-dark){ width="3842" }
</div>

```text
  warning    USB-3 #bvg     Type-C J1: J1.A8 (SBU1) has 100 kΩ to ground over R13 and J1.B8 (SBU2) has 10.2 kΩ to ground over R14 and R15; below 950 kΩ a partner that looks at SBU sees a load or liquid, not an open contact
                            part J1, pin J1.A8, pin J1.B8
                            related: part R13, part R14, part R15
                            R13 = 100 kΩ (sch usb-3_sbu_pull_downs.kicad_sch)
                            R14 = 200 Ω (sch usb-3_sbu_pull_downs.kicad_sch)
                            R15 = 10 kΩ (sch usb-3_sbu_pull_downs.kicad_sch)
                            sbu_termination_min = 950 kΩ (derived USB-3 default)
                            fix: SBU open, a switch in front of the circuit that is off by default, or a pull-down of 1 MΩ or more
                            input in1:7e44de198758ad2d
  warning    USB-3 #mw7     Type-C J2: J2.A8 (SBU1) has 100 kΩ to ground over R23 and U2; below 950 kΩ a partner that looks at SBU sees a load or liquid, not an open contact
                            part J2, pin J2.A8
                            related: part R23, part U2
                            R23 = 100 kΩ (sch usb-3_sbu_pull_downs.kicad_sch)
                            sbu_termination_min = 950 kΩ (derived USB-3 default)
                            fix: SBU open, a switch in front of the circuit that is off by default, or a pull-down of 1 MΩ or more
                            input in1:ded0b93a98461a80
```

<!-- berc:generated-end -->

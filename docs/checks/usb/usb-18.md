# `USB-18` CC or SBU protection that clamps in range or adds too much capacitance

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, IMP-6 |

**Missing:** totals below 200 pF, snapback, the controller's own capacitance.

**Data it needs:** graph, part classes, values, rails, signal following. **Folds in:** [`USB-2`](usb-2.md).

<!-- berc:facts-end -->

**Looks at.** The standoff voltage of TVS and Zener diodes right on the CC and SBU contacts, the highest VBUS and VCONN of the port, and the capacitors and protectors on CC.

**What it catches.** A TVS or clamp on CC or SBU whose standoff is below the voltages the pin legitimately sees (CC carries up to 5.5 V as VCONN, a PD VBUS short needs ≥ 24 V standoff to survive), or a CC line whose total capacitance (controller, protector, external capacitor, TVS) falls outside the 200-600 pF of cReceiver.

**Why it matters.** A 5 V TVS on CC conducts on a 5.5 V VCONN and in a short to a 20 V VBUS it carries the whole supply until it fails short; a deep-snapback diode triggered by the ringing stays on. On the capacitance side, PD's BMC signalling is specified for 200-600 pF on CC: too much rounds the edges into errors, too little lets noise in. Both mistakes come from adding "one more ESD part" next to a port protector.

**Example.** A board has 330 pF on each CC line in front of a port protector and an STM32 UCPD pin. Adding the 390 pF that ST's AN5225 recommends next to it takes the line past 600 pF. A USB-C board using an ESDA6V1-class 6 V TVS on CC survives on a 5 V charger and dies the first time a 20 V VBUS shorts to CC.

**How to check.** For each TVS or Zener diode on a CC or SBU contact with no resistor between, compare the voltage it stays off at with the highest VBUS of the port, if that can go above 5.5 V: by the project file, or 20 V with a Power Delivery controller. Where VCONN can be on the contact (the VCONN contact of a plug, or a controller with a connected VCONN pin), compare it with 5.5 V too. For a CC line with a controller, add up the capacitors to ground and the capacitance of the protectors that the part database has, and compare the sum with 600 pF (`cc_capacitance_max`). The sum leaves out the controller's own capacitance, so a total below 200 pF is not reported. Snapback of a clamp is not known and not judged.

**Fix.** CC and SBU protection rated for 24 V standoff (or a port protector that does both), no deep-snapback parts; size the CC capacitor so the total stays inside 200-600 pF.

**References.** TPD6S300A §9.2.2.3 (CC line capacitance, cReceiver 200-600 pF from USB PD §5.8.6), §9.2.2.4 (24 V standoff, no deep-snapback diodes); AN5225 §14.1 (ESDA25L for 20 V, ESDA6V1 only for 5 V), §14.2 (capacitors on CC lines); Type-C Table 4-5 (VCONN 3.0-5.5 V), Table 4-40 (vCC-Clamp ≥ 2.9 V).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."USB-18"]`, or for one run with `--set USB-18.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `USB-18.vbus_max` | 5.5 V | the highest VBUS of a port with no USB Power Delivery and no voltage in the project file |
| `USB-18.pd_vbus_max` | 20 V | the highest VBUS taken for a port with a USB Power Delivery controller on CC, unless the project file states the net's voltage |
| `USB-18.vconn_max` | 5.5 V | the highest VCONN that a CC contact carries (USB Type-C) |
| `USB-18.cc_capacitance_max` | 0.0000000006 F | the most capacitance on a CC line for Power Delivery signalling (cReceiver) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only USB-18` reports on it.

### `usb-18_cc_protection`

<div class="berc-sheet" markdown>
![The test schematic usb-18_cc_protection](../../assets/schematics/usb-18_cc_protection.svg#only-light){ width="2642" }
![The test schematic usb-18_cc_protection](../../assets/schematics/usb-18_cc_protection-dark.svg#only-dark){ width="2642" }
</div>

```text
  warning    USB-18 #jdg    Type-C J3: C1, C2, D6 and D7 put 622 pF on /CC1_3 and /CC2_3, more than the 600 pF that Power Delivery signalling allows on a CC line
                            net /CC1_3, net /CC2_3, part J3
                            related: part C1, part C2, part D6, part D7
                            most capacitance on a CC line = 600 pF (derived USB-18 default)
                            fix: less capacitance on CC, 200 pF to 600 pF in all: one capacitor per line, and protection with a few picofarads
                            input in1:e85b9ef6d1a306b2
  warning    USB-18 #vpf    Type-C J1: D1, D2, D3 and D4 (PESD5V0S1UB) on J1.A5 (CC1), J1.A8 (SBU1), J1.B5 (CC2) and J1.B8 (SBU2) stay off only up to 5 V, but a short to the VBUS contact beside it puts up to 20 V there, which drives the clamp until it fails
                            part D1, part D2, part D3, part D4, part J1
                            related: net /VBUS_1, pin J1.A5, pin J1.A8, pin J1.B5, pin J1.B8
                            standoff voltage = 5 V (PESD5V0S1UB p. 4) (partdb builtin:nexperia/pesd5v0s1ub.toml PESD5V0S1UB)
                            highest VBUS = 20 V (project usb-18_cc_protection.berc.toml nets."/VBUS_1".voltage)
                            fix: protection with a standoff voltage above the highest VBUS on CC and SBU, or a Type-C port protector
                            input in1:fb0f1e217ebf5dda
  warning    USB-18 #8g1    Type-C J2: D5 (PESD5V0S1UB) on J2.B5 (VCONN) stays off only up to 5 V, but VCONN goes up to 5.5 V
                            part D5, part J2
                            related: pin J2.B5
                            standoff voltage = 5 V (PESD5V0S1UB p. 4) (partdb builtin:nexperia/pesd5v0s1ub.toml PESD5V0S1UB)
                            highest VCONN = 5.5 V (derived USB-18 default)
                            fix: protection with a standoff voltage above the highest VBUS on CC and SBU, or a Type-C port protector
                            input in1:a07bd28d4e85c58b
```

<!-- berc:generated-end -->

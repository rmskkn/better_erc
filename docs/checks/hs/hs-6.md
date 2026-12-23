# `HS-6` USB D+ pull-up doubled or missing

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, IMP-9 |

**Data it needs:** graph, part classes, values, rails, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The resistors from USB D+ and D- to a rail, a GPIO or a transistor, and whether the transceiver has the pull-up built in according to its part data.

**What it catches.** An external 1.5 kΩ pull-up on D+ (or D- for low speed) of a USB device whose PHY already has it built in, or no pull-up on a device whose PHY lacks it.

**Why it matters.** The host detects a device and its speed by which line is pulled up. Without the pull-up the device is never seen. With two, the line is pulled harder than the specification allows, the device cannot disconnect in software (the external resistor stays on), and a high-speed PHY cannot complete its chirp, which needs the full-speed pull-up switched off. A pull-up powered while VBUS is absent also back-drives the host.

**Example.** An STM32F103 needs the external 1.5 kΩ on USB_DP; most later STM32 families have it embedded (AN4879 Table 3 lists it as embedded for the STM32F072, for example). A board moved from an F103 to an F072 keeps the old resistor: two pull-ups in parallel, and the device can no longer disconnect in software, so a firmware reset into a bootloader is not seen as a re-attach by the host.

**How to check.** better_erc (`erc_checks/src/hs/hs_6.rs`) takes the USB 2.0 lines between a transceiver and a USB connector or another transceiver. A resistor above `series_max` and up to `pull_max` from a line to a rail, or to a net with an IC or a transistor that switches it, is a pull-up. The [part data](../../part-database.md) says what the transceiver needs on D+ (`usb_pull_up`):

- 0, the pull-up is built in: any external pull-up is a finding.
- A value: no pull-up at all is a finding, and so is one on D+ outside `tolerance` of the value.

A pull-up on D- makes a low-speed device, so D+ is then not expected to have one. Not judged: a transceiver without part data, and a missing pull-up where a transistor, another IC or a resistor without a readable value is on the line. `series_max` (100 Ω), `pull_max` (10 kΩ) and `tolerance` (20 %) are chosen values, not figures of a standard.

**Fix.** Remove the external pull-up on PHYs that have one; add 1.5 kΩ ± 1% to 3.0-3.6 V on those that do not, switched by a GPIO or by VBUS detection so it is only on while VBUS is present (AN4879 §3.1).

**References.** AN4879 Table 3 ("Pull-up resistor on USB_DP line"), §3.1.1-3.1.2; RP2350 HW §5.1; USB 2.0.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."HS-6"]`, or for one run with `--set HS-6.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `HS-6.max_hops` | 4 parts | how many parts in series (resistors, chokes, switches, capacitors) a line may pass between its two ends |
| `HS-6.series_max` | 100 ohm | the largest resistor that is still in series with the line, not a pull |
| `HS-6.pull_max` | 10000 ohm | the largest resistor to a rail or a GPIO that counts as a pull-up of the line |
| `HS-6.tolerance` | 0.2 | how far a pull-up may be from the value the datasheet asks for, as a fraction of it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only HS-6` reports on it.

### `hs-6_usb_pull_up`

<div class="berc-sheet" markdown>
![The test schematic hs-6_usb_pull_up](../../assets/schematics/hs-6_usb_pull_up.svg#only-light){ width="2508" }
![The test schematic hs-6_usb_pull_up](../../assets/schematics/hs-6_usb_pull_up-dark.svg#only-dark){ width="2508" }
</div>

```text
  warning    HS-6 #s9q      U1 has its USB pull-up built in, but R1 (1.5 kΩ) pulls D+ up to +3V3: the device cannot disconnect while the resistor stays on
                            net /U1_DP, part R1, part U1
                            related: net +3V3
                            U1 D+ pull-up = built in (datasheet AN4879 table 3 p. 4, embedded)
                            fix: remove R1
                            input in1:2e7848709dc56e93
  warning    HS-6 #teh      U3 has no USB D+ pull-up built in and nothing pulls the line up: a host never sees the device
                            net /U3_DP, part U3
                            U3 D+ pull-up = 1.5 kΩ (datasheet AN4879 table 3 p. 4, to 3.0 V to 3.6 V)
                            fix: 1.5 kΩ from D+ to 3.3 V, switched by a GPIO or by VBUS so that it is on only while the host is there
                            input in1:3239378f6f5e9e92
  warning    HS-6 #apv      U4 needs 1.5 kΩ from USB D+ to 3.3 V, but the pull-up is R2 (10 kΩ)
                            net /U4_DP, part R2, part U4
                            U4 D+ pull-up = 1.5 kΩ (datasheet AN4879 table 3 p. 4, to 3.0 V to 3.6 V)
                            fix: 1.5 kΩ from D+ to 3.3 V, switched by a GPIO or by VBUS so that it is on only while the host is there
                            input in1:3239378f6f5e9e92
```

<!-- berc:generated-end -->

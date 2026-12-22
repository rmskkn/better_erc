# `BOOT-4` Boot pin wired but ignored by the factory option bytes or fuses

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-12, CFG-2 |

**Missing:** fuses and OTP bits of other vendors' parts.

**Data it needs:** graph, part classes, rails, pin roles, pin functions, signal following.

<!-- berc:facts-end -->

**Looks at.** The BOOT0 pins of STM32 MCUs that do not read the pin with the option bytes as delivered (vendor pin data), and the buttons, transistors, analog switches and connectors on their nets. Fuses and OTP bits of other vendors' parts are not judged.

**What it catches.** A boot button, jumper or header pin on a part whose factory configuration ignores the pin, so it only works after a programming step that sets an option byte or fuse.

**Why it matters.** On the STM32G0 the BOOT0 signal comes from the pin only when `nBOOT_SEL` = 0 (RM0444 §3.7.8, AN5096 Table 3); ST ships the boot option configured through the option bytes and says to use the pin only after reprogramming that byte (AN5096 §6.1.3). If production programming does not set it, the boot button does nothing.

**Example.** A boot button on an STM32G0B1 drives BOOT0 on PA14 and does nothing: `nBOOT_SEL` = 1 in `FLASH_OPTR`, so the pin is ignored. Production programming has to clear the bit, and with the pin in use, SWCLK (the same pin) held high at reset also enters the ROM.

**How to check.** better_erc (`erc_checks/src/boot/boot_4.rs`) takes the BOOT0 pins that the delivered option bytes ignore from the vendor's data (`NET-12`) and follows each through resistors. The pin is also SWCLK, so only a part that can have no other purpose than to set BOOT0 counts as a boot control:

- a button, a transistor or an analog switch between the net and a rail,
- a header of up to three pins with a rail beside the boot net and nothing else but ground,
- a connector pin on a net with a label that contains `BOOT`, unless the label also names the debug clock (`SWCLK_BOOT0`).

A pull-up or pull-down, a debug header, a test point and a button to ground are not boot controls. A board whose production programming clears `nBOOT_SEL` waives the finding; the waiver is then the note that the step exists.

**Fix.** Say so in the bring-up notes and the production programming script; or drop the pin and use a software entry into the ROM.

**References.** AN5096 §3 Table 3, §6.1.3; RM0444 §3.7.8; AN2606 Table 2 (pattern 11).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOOT-4` reports on it.

### `boot-4_ignored_boot_pin`

<div class="berc-sheet" markdown>
![The test schematic boot-4_ignored_boot_pin](../../assets/schematics/boot-4_ignored_boot_pin.svg#only-light){ width="2092" }
![The test schematic boot-4_ignored_boot_pin](../../assets/schematics/boot-4_ignored_boot_pin-dark.svg#only-dark){ width="2092" }
</div>

```text
  warning    BOOT-4 #png    U1.36 PA14-BOOT0 has a boot control, SW1, but the chip as delivered takes BOOT0 from its option bytes and does not read the pin: the control works only after a programming step
                            pin U1.36
                            related: part SW1
                            U1.36 PA14-BOOT0 at reset = BOOT0, not read with the option bytes as delivered (vendor MCU pin data)
                            fix: clear nBOOT_SEL in the option bytes in production and say so in the bring-up notes, or drop the control and enter the ROM bootloader from firmware
  warning    BOOT-4 #y0t    U2.36 PA14-BOOT0 has a boot control, J1, but the chip as delivered takes BOOT0 from its option bytes and does not read the pin: the control works only after a programming step
                            pin U2.36
                            related: part J1
                            U2.36 PA14-BOOT0 at reset = BOOT0, not read with the option bytes as delivered (vendor MCU pin data)
                            fix: clear nBOOT_SEL in the option bytes in production and say so in the bring-up notes, or drop the control and enter the ROM bootloader from firmware
  warning    BOOT-4 #jmq    U3.36 PA14-BOOT0 has a boot control, Q1, but the chip as delivered takes BOOT0 from its option bytes and does not read the pin: the control works only after a programming step
                            pin U3.36
                            related: part Q1
                            U3.36 PA14-BOOT0 at reset = BOOT0, not read with the option bytes as delivered (vendor MCU pin data)
                            fix: clear nBOOT_SEL in the option bytes in production and say so in the bring-up notes, or drop the control and enter the ROM bootloader from firmware
  warning    BOOT-4 #c2r    U4.36 PA14-BOOT0 has a boot control, J2, but the chip as delivered takes BOOT0 from its option bytes and does not read the pin: the control works only after a programming step
                            pin U4.36
                            related: part J2
                            U4.36 PA14-BOOT0 at reset = BOOT0, not read with the option bytes as delivered (vendor MCU pin data)
                            fix: clear nBOOT_SEL in the option bytes in production and say so in the bring-up notes, or drop the control and enter the ROM bootloader from firmware
```

BOOT-4 also fires on the test schematics of other checks: `boot-11_late_straps`.

<!-- berc:generated-end -->

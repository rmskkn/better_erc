# `BOOT-7` Boot memory on pins or a bus the ROM cannot boot from

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-12 |

**Missing:** a flash whose command set the ROM cannot read, SD or eMMC on a non-boot instance, other vendors' MCUs.

**Data it needs:** graph, part classes, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** MCUs without flash of their own whose part data marks the chip select that the ROM boots from (RP2350), and the flash memories on their other pins. The command set of the memory is not looked at.

**What it catches.** A boot flash or card on a chip select, bus instance or pins the ROM does not scan, or a flash whose command set or mode the ROM's loader does not handle.

**Why it matters.** The ROM is fixed: it reads one bus, one chip select, a fixed command. The RP2350 bootrom probes with an 03h serial read at 24-bit addressing and needs 02h, 05h, 06h and 20h for programming; a flash left in a continuous-read XIP mode that does not answer the bootrom's exit sequence cannot be recovered after an internal reset (RP2350 HW §3.3). An SoC booting from SD looks at one SDIO instance only.

**Example.** A design moves the QSPI flash of an RP2350 to the secondary chip select (`XIP_CS1n` on GPIO0) to free QSPI_SS for a PSRAM: the RP2350 has no internal flash, the bootrom looks only behind QSPI_SS, and the board has nothing to boot (RP2350 HW §3.1-3.2).

**How to check.** better_erc (`erc_checks/src/boot/boot_7.rs`) reads two facts from the [part data](../../part-database.md): `boot_select` marks the chip select of the ROM's boot memory, and `flash_in_package` marks the parts of the family that need no external one (RP2354). A finding needs both of these:

- a flash memory's chip select is on another pin of the MCU, directly or through a series part,
- the boot chip select has no memory, or only a RAM, on its net.

A connector, another chip, a memory of unknown kind or a part of unknown class on the boot chip select makes the check quiet: the boot memory may be there. So does a pull-down on it, which starts the serial bootloader instead. The RP2350 can also start from code in its OTP memory, which then sets up the second chip select; a board that does so waives the finding.

**Fix.** Put the boot memory where the ROM looks, or pick a memory the ROM supports.

**References.** RP2350 HW §3.1-3.3; *RP2350 Datasheet*, RP-008373-DS-4: external and in-package flash (§1.3, §14.3), "Try Flash Boot" (table 462), BOOTSEL (§5.2.8); the SoC's boot ROM chapter.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOOT-7` reports on it.

### `boot-7_flash_on_second_select`

<div class="berc-sheet" markdown>
![The test schematic boot-7_flash_on_second_select](../../assets/schematics/boot-7_flash_on_second_select.svg#only-light){ width="2756" }
![The test schematic boot-7_flash_on_second_select](../../assets/schematics/boot-7_flash_on_second_select-dark.svg#only-dark){ width="2756" }
</div>

```text
  error      BOOT-7 #1fw    flash U2 is selected by U1.2 GPIO0, but the chip's ROM boots only from a memory on U1.60 ~{QSPI_SS}, and only U3 is there: the chip has no flash of its own and nothing to start from
                            part U2, pin U1.60
                            related: part U3, pin U1.2, pin U2.1
                            U1.60 ~{QSPI_SS} boot = the chip select the ROM boots from (RP-008373-DS-4 table 462 p. 340, section 5.2.8 p. 345, section 1.3 p. 22) (partdb builtin:raspberrypi/rp2350.toml RP2350)
                            fix: the flash to start from on U1.60 ~{QSPI_SS}, any other memory on the second chip select
  error      BOOT-7 #q53    flash U5 is selected by U4.12 GPIO8, but the chip's ROM boots only from a memory on U4.60 ~{QSPI_SS}, and nothing is there: the chip has no flash of its own and nothing to start from
                            part U5, pin U4.60
                            related: pin U4.12, pin U5.1
                            U4.60 ~{QSPI_SS} boot = the chip select the ROM boots from (RP-008373-DS-4 table 462 p. 340, section 5.2.8 p. 345, section 1.3 p. 22) (partdb builtin:raspberrypi/rp2350.toml RP2350)
                            fix: the flash to start from on U4.60 ~{QSPI_SS}, any other memory on the second chip select
```

<!-- berc:generated-end -->

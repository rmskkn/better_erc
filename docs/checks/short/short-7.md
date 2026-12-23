# `SHORT-7` Shorted IOs

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, part classes.

<!-- berc:facts-end -->

**Looks at.** Pin types.

**What it catches.** Two IO pins of programmable parts on the same net, with no other driver: two MCU GPIOs tied together, or a GPIO tied to an FPGA IO.

**Why it matters.** It is a legitimate trick (two pins to reach an alternate function on either, a rework that needs a pin from another port, a PIO and a hardware peripheral on one line), but only if firmware never drives the two pins against each other. The schematic should say which pin is the driver and which must stay an input.

**Example.** The SCK pins of two SPI peripherals of one MCU are on one net, so the second peripheral can listen to the bus the first one drives (an SPI monitor): fine while the second SCK pin stays an input, a short if that peripheral is ever set up as a master.

**How to check.** Nets with two or more IO-type pins of programmable parts and nothing else driving; report them for a firmware note rather than as a fault.

**Fix.** Note the rule on the schematic and in the firmware's pin map, or put a series resistor (≥ 330 Ω) so a conflict is a logic error, not a short.

**References.** SDYA009 §7 "Bus Contention", Table 4; Wikipedia, Bus contention.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SHORT-7` reports on it.

### `short-7_shorted_ios`

<div class="berc-sheet" markdown>
![The test schematic short-7_shorted_ios](../../assets/schematics/short-7_shorted_ios.svg#only-light){ width="1507" }
![The test schematic short-7_shorted_ios](../../assets/schematics/short-7_shorted_ios-dark.svg#only-dark){ width="1507" }
</div>

```text
  warning    SHORT-7 #t2m   /SPI_SCK: IOs U1.3 (PA5), U2.3 (PA5) are tied together; firmware must never drive them against each other
                            net /SPI_SCK, pin U1.3, pin U2.3
                            fix: note which pin drives and which stays an input, on the schematic and in the pin map; or put ≥ 330 Ω in series
```

SHORT-7 also fires on the test schematics of other checks: `bkf-2_lines_across_domains`, `boot-10_fpga_configuration_pins`, `boot-2_shared_straps`, `boot-5_no_bootloader_entry`, `leak-3_spare_pins`, `logic-2_two_controllers`, `logic-6_pin_currents`, `short-12_pair_halves_tied`, `usb-20_dead_battery`.

<!-- berc:generated-end -->

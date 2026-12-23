# `BOOT-10` FPGA configuration pins floating or without the required pulls

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, IMP-10 |

**Missing:** AMD and Intel FPGAs; whether the mode pins select the wanted mode.

**Data it needs:** graph, part classes, values, rails, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The configuration pins that the part data of an FPGA gives a rule for, the resistors on them, and what else is on their nets.

**What it catches.** Two faults, each as one finding per FPGA:

- a configuration pin without the external pull that the configuration guide asks for, with nothing else on its net that could hold it. A pin pulled the wrong way counts too.
- a mode pin with a pull-down above the value that the guide allows for a low.

| FPGA | Pins |
|---|---|
| Efinix T8 | CDONE, CRESET_N, TEST_N and CSI need a pull-up |
| Lattice ECP5 | CFGMDN[2:0] need a pull-down of 500 Ω or less for a low |
| Lattice iCE40 | CRESET_B needs a pull-up when nothing drives it |

**Why it matters.** FPGA configuration is a handshake on open-drain and weakly pulled pins. The CFGMDN pins of an ECP5 have weak internal pull-ups, so a low needs an external pull-down under 500 Ω. CRESET_B of an iCE40 has no internal pull-up at all. CDONE of a T8 is an open drain, and the FPGA enters user mode only once it reads high. Missing pulls give an FPGA that configures on the bench and not in the cold, or a DONE that never reaches the level a supervisor waits for.

**Example.** An ECP5 board has CFGMDN0 and CFGMDN2 at ground through 10 kΩ. Against the internal pull-ups the pins can read high, and the FPGA does not start from its SPI flash.

**How to check.** Read the configuration guide's pin table, and compare each pull with it: present, in the right direction and within the stated value. An open-drain output needs its resistor even if an MCU reads it, because the pull-up inside the MCU depends on firmware. For an input, another IC, a connector, a transistor or a latching switch on the net counts as a driver, and better_erc then stays quiet. A push button does not: it leaves the pin open at power-up. It knows only the families above: other FPGAs, such as AMD 7 series and Intel, need a `[[part.config_pins]]` table first, see [The part database](../../part-database.md#fpga-configuration-pins). Whether the mode pins together select the mode the board needs is left to the reader.

**Fix.** The pulls from the configuration guide's reference schematic, with values as stated there.

**References.** Efinix T8 data sheet DST8 v5.1, tables 71 and 72; Efinix AN 006 "Configuring Trion FPGAs", table 5; Lattice FPGA-TN-02039 §4.6.1; Lattice FPGA-TN-02001 §5.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOOT-10` reports on it.

### `boot-10_fpga_configuration_pins`

<div class="berc-sheet" markdown>
![The test schematic boot-10_fpga_configuration_pins](../../assets/schematics/boot-10_fpga_configuration_pins.svg#only-light){ width="2613" }
![The test schematic boot-10_fpga_configuration_pins](../../assets/schematics/boot-10_fpga_configuration_pins-dark.svg#only-dark){ width="2613" }
</div>

```text
  error      BOOT-10 #5m1   U1 has no external pull-up at U1.34 (CDONE), which its configuration guide asks for: the FPGA may not configure
                            part U1
                            related: pin U1.34
                            U1.34 rule = DST8 table 71 p. 48 (partdb builtin:efinix/t8.toml T8Q144)
                            fix: a pull-up at each of these pins, with the value of the configuration guide
                            input in1:b0a2e9e1c7285659
  error      BOOT-10 #syy   R8 and R10 at U3.R4 (CFG_2) and U3.U4 (CFG_0) are above 500 Ω, the largest pull-down that U3 is sure to read low: against the pull-up inside, a mode pin can read high and select another configuration mode
                            part U3
                            related: part R8, part R10, pin U3.R4, pin U3.U4
                            U3.R4 rule = FPGA-TN-02039 section 4.6.1 p. 15 (partdb builtin:lattice/ecp5.toml ECP5)
                            U3.U4 rule = FPGA-TN-02039 section 4.6.1 p. 15 (partdb builtin:lattice/ecp5.toml ECP5)
                            fix: pull-downs below 500 Ω, or the pins straight to ground
                            input in1:60aa86300c0db14d
  error      BOOT-10 #j0e   U5 has no external pull-up at U5.8 (CRESET_B), which its configuration guide asks for: the FPGA may not configure
                            part U5
                            related: pin U5.8
                            U5.8 rule = FPGA-TN-02001 section 5 p. 14, 10 kΩ where nothing or an open drain drives it (partdb builtin:lattice/ice40.toml iCE40)
                            fix: a pull-up at each of these pins, with the value of the configuration guide
                            input in1:b0a2e9e1c7285659
  error      BOOT-10 #ph0   U9 has no external pull-up at U9.8 (CRESET_B), which its configuration guide asks for: the FPGA may not configure
                            part U9
                            related: pin U9.8
                            U9.8 rule = FPGA-TN-02001 section 5 p. 14, 10 kΩ where nothing or an open drain drives it (partdb builtin:lattice/ice40.toml iCE40)
                            fix: a pull-up at each of these pins, with the value of the configuration guide
                            input in1:b0a2e9e1c7285659
```

BOOT-10 also fires on the test schematics of other checks: `seq-8_reset_by_rc`.

<!-- berc:generated-end -->

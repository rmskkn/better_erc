# `MEM-2` DDR pin swap across bytes and other errors

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-7, NET-10 |

**Missing:** the swap rules of single controllers, LPDDR, command lines.

**Data it needs:** graph, part classes, values, rails.

<!-- berc:facts-end -->

**Looks at.** DDR memories with a strobe, and the pin of the MCU, SoC or FPGA on each of their data, strobe, mask, address and bank lines, directly or behind one series resistor. The byte lane and the address number come from the pin names of both.

**What it catches.** A DDR data bit on another byte lane than its strobe (DQ12 of the controller on DQ3 of the DRAM while DQS1 goes to DQS1), DM or DQS mixed between lanes, the two lines of a strobe exchanged, and address or bank lines exchanged.

**Why it matters.** Each byte lane is captured with its own strobe and trained (write levelling, read gate, DQ deskew) as a unit: a bit wired into a foreign lane is sampled against the wrong DQS and fails at speed, if at all. Bits *within* a byte may usually be swapped to ease routing, since data is just stored and read back in the same order. Address and command lines may not: mode registers are written over them, so a swapped A-line writes the wrong CAS latency or burst length into the DRAM. Some controllers read mode registers or run calibration patterns over byte 0 and forbid any swap there. The rules differ per family and controller, so a board copied from another SoC can be wrong while looking tidy.

**Example.** An STM32MP135 with one 16-bit LPDDR3: the layout person swaps DQ2 and DQ5 in byte 0 to save a via. AN5692 §5.1 says byte 0 of the LPDDR2/3 must go to byte 0 of the MP13 with no bit swap inside it, so the calibration fails at boot. The same swap on a DDR3L would have been fine (§4.1, "swappable bits in the same byte").

**How to check.** Map each DQ, DQS and DM pin of the memory to the controller's pin, group the pins by byte (DQ0-7 with DQS0 and DM0, and so on), and report the pins whose lane differs from that of their byte. Bits exchanged inside a byte and whole bytes exchanged are allowed. For address and bank lines the numbers have to agree, except for the pairs that a mirrored rank exchanges (A3 with A4, A5 with A6, A7 with A8, A11 with A13, BA0 with BA1). LPDDR memories, command lines and the swap rules of a single controller are not checked, and neither are pins whose names do not say what they are. Known are names such as `DDR_DQ3`, `DDR_D3`, `DRAM_DATA03` and `SDQ3`, `DDR_DQS0N`, `DDR_DQSN0` and `SDQS0B`, `DDR_A3` and `SA3`.

**Fix.** Keep every DQ with its DQS and DM; swap only what the controller's hardware guide allows, and record deliberate swaps for the firmware (some controllers need the map in a register).

**References.** SPRABI1 §6.3.1.4 ("address lines cannot be swapped"), §6.3.1.6 (data bits within a byte lane may be swapped), Table 6-5 (byte lane grouping); AN5692 §4.1 (DDR3/3L: two swappable bytes, swappable bits), §5.1 (LPDDR2/3: byte 0 fixed, no bit swap); JESD79-3.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MEM-2` reports on it.

### `mem-2_byte_lanes`

<div class="berc-sheet" markdown>
![The test schematic mem-2_byte_lanes](../../assets/schematics/mem-2_byte_lanes.svg#only-light){ width="3758" }
![The test schematic mem-2_byte_lanes](../../assets/schematics/mem-2_byte_lanes-dark.svg#only-dark){ width="3758" }
</div>

```text
  error      MEM-2 #76r     DRAM U4: data lines on another byte lane than their strobe: U4.4 DQ3 is on U3.12 DDR_DQ11, byte 1, and its byte on byte 0 and U4.12 DQ11 is on U3.4 DDR_DQ3, byte 0, and its byte on byte 1; the controller samples them with the wrong strobe
                            part U4, pin U4.4, pin U4.12
                            related: part U3, pin U3.4, pin U3.12
                            functions = bytes, strobes and address numbers (derived the pin names of the memory and of the controller)
                            fix: every data bit and mask on the byte lane of its strobe; exchange bits only inside a byte
  error      MEM-2 #ss5     DRAM U6: the two lines of a strobe are exchanged: U6.17 LDQS is on U5.18 DDR_DQS0N and U6.18 ~{LDQS} is on U5.17 DDR_DQS0P; data is sampled half a clock off
                            part U6, pin U6.17, pin U6.18
                            related: part U5, pin U5.17, pin U5.18
                            functions = bytes, strobes and address numbers (derived the pin names of the memory and of the controller)
                            fix: the positive line of the strobe on the positive pin at both ends
  error      MEM-2 #22d     DRAM U8: address or bank lines are exchanged: U8.23 A0 is on U7.24 DDR_A1 and U8.24 A1 is on U7.23 DDR_A0; mode registers are written over these lines, so the memory gets a wrong setup
                            part U8, pin U8.23, pin U8.24
                            related: part U7, pin U7.23, pin U7.24
                            functions = bytes, strobes and address numbers (derived the pin names of the memory and of the controller)
                            fix: every address and bank line on the pin of its own number
```

<!-- berc:generated-end -->

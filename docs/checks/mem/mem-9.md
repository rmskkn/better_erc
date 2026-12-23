# `MEM-9` DDR VREF not at VDD/2, or VTT termination missing on a fly-by topology

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, RPT-6 |

**Missing:** command lines, VREF decoupling, the supply of VTT.

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following.

<!-- berc:facts-end -->

**Looks at.** DDR memories: the resistor divider on each VREF, VREFCA and VREFDQ net and the memory's own supply, and the resistors to a rail on the address and bank lines that several memories share.

**What it catches.** A VREF divider that is not at half of the memory's supply (unequal resistors, another rail), resistors in it with a tolerance above 1 %, and address or bank lines shared by several DRAMs without a termination resistor to VTT, on all of them or on some.

**Why it matters.** DDR inputs are compared against VREF: every millivolt off-centre eats into the eye on one side. The memory allows VREF 0.49 to 0.51 of VDD, noise aside, which a divider of 5 % resistors cannot meet, and a divider from another rail does not track VDDQ. On a fly-by bus the address and command lines run past every DRAM to the last one; left unterminated, the stub end reflects and corrupts commands. Point-to-point with a single DRAM can go without VTT, but two or more chips on the same address lines cannot. DDR4 differs: VREFDQ is generated inside the DRAM and only VREFCA is a board pin.

**Example.** Two DDR3L chips in fly-by on an STM32MP135 with the address lines going from the MP13 to the first and second chip and stopping there: AN5692 §4.3 asks for 56 Ω to VTT (= VDD_DDR / 2) on every A/C line. Or a VREF made of 1 kΩ / 1.2 kΩ "because that was in the BOM": 0.61 V instead of 0.675 V at VDD_DDR = 1.35 V.

**How to check.** VREF: compute the ratio of the divider and expect 0.5 ± 0.01 of VDDQ (the memory's own limit; SPRABI1 asks for half of it, 0.7425 V to 0.7575 V at 1.5 V), from resistors of 1 %. A VREF net that another IC drives is not judged. Termination: count the DRAMs on each address net. With two or more, expect a resistor of up to 100 Ω from each address and bank line to a rail, or to one net that the resistors of several lines share. Lines without one beside lines with one are an error. Where no line has one, the finding is a warning and an estimate, because the netlist does not tell a fly-by layout from a balanced tree. The 100 Ω are a chosen value, about twice the 39 Ω to 56 Ω that the guides ask for. Command lines, the decoupling of VREF and the supply of VTT are not checked.

**Fix.** VREF from two equal 1 % resistors from VDDQ with 100 nF at the pin, or from a DDR termination regulator's VREF output; VTT from a sink/source regulator (TPS51200 class or the PMIC), 39-56 Ω at the last DRAM.

**References.** Micron 8Gb DDR4 SDRAM data sheet Rev. L p. 268 (VREFCA(DC) 0.49 to 0.51 of VDD); SPRABI1 §4.7.4 (VREF ±1 % of VDD/2), §6.2.1 (39-42 Ω to VTT at the end of the fly-by, VTT tracks VDDQ/2), §3.1.2 (fly-by topology); AN5692 §4.2 (single DRAM point-to-point without VTT), §4.3 (fly-by, 56 Ω to VTT), §4.5 (VREF from two 1 kΩ 1 % with 100 nF); Wikipedia, DDR4 SDRAM (VrefDQ internal, VrefCA external); Bogatin, chapter 8.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."MEM-9"]`, or for one run with `--set MEM-9.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `MEM-9.max_offset` | 0.01 ratio | the largest distance of VREF from half of the memory's supply, as a part of that supply (Micron 8Gb DDR4 data sheet p. 268: 0.49 to 0.51 of VDD) |
| `MEM-9.max_tolerance` | 1 % | the largest tolerance of the resistors of a VREF divider, where their value states one (SPRABI1 section 4.7.4) |
| `MEM-9.max_termination` | 100 ohm | the largest resistor from an address line to a rail that counts as its termination (chosen) |
| `MEM-9.fly_by_drams` | 2 | the number of memories on the same address lines from which on the lines need a termination |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MEM-9` reports on it.

### `mem-9_vref_vtt`

<div class="berc-sheet" markdown>
![The test schematic mem-9_vref_vtt](../../assets/schematics/mem-9_vref_vtt.svg#only-light){ width="3807" }
![The test schematic mem-9_vref_vtt](../../assets/schematics/mem-9_vref_vtt-dark.svg#only-dark){ width="3807" }
</div>

```text
  error      MEM-9 #acn     VREF /VREF_B of U3.16 (VREFCA) and U3.17 (VREFDQ): R3 and R4 from +1V35 set it to 54.5 % of +1V35 (736.364 mV), not 50 %; every input of the memory compares with this level
                            net /VREF_B
                            related: net +1V35, part R3, part R4, pin U3.16, pin U3.17
                            max_offset = 0.01 (derived MEM-9 default)
                            max_tolerance = 1 % (derived MEM-9 default)
                            fix: two equal 1 % resistors from the memory's supply to ground, or the reference output of the termination regulator
                            input in1:22355c31bd6a3f45
  error      MEM-9 #734     VREF /VREF_C of U4.16 (VREFCA) and U4.17 (VREFDQ): R5 and R6 may be more than 1 % off their value; every input of the memory compares with this level
                            net /VREF_C
                            related: net +1V35, part R5, part R6, pin U4.16, pin U4.17
                            max_offset = 0.01 (derived MEM-9 default)
                            max_tolerance = 1 % (derived MEM-9 default)
                            fix: two equal 1 % resistors from the memory's supply to ground, or the reference output of the termination regulator
                            input in1:9cfb884ac7347b51
  error      MEM-9 #vv5     address lines /G6_A3 and /G6_BA0 of U9 and U10 have no termination, 3 others on the same memories have one
                            part U9, part U10
                            related: net /G6_A3, net /G6_BA0
                            max_termination = 100 Ω (derived MEM-9 default)
                            fix: a resistor of 39 Ω to 56 Ω from each address, bank and command line to VTT, behind the last memory
  warning    MEM-9 #tn6     address lines /G9_A0, /G9_A1, /G9_A2, /G9_A3 and /G9_BA0 run to U14 and U15 and have no termination resistor: in a fly-by layout the open end reflects (estimate)
                            part U14, part U15
                            related: net /G9_A0, net /G9_A1, net /G9_A2, net /G9_A3, net /G9_BA0
                            max_termination = 100 Ω (derived MEM-9 default)
                            topology = fly-by (assumed address lines that several memories share run from one to the next)
                            fix: a resistor of 39 Ω to 56 Ω from each address, bank and command line to VTT, behind the last memory
  warning    MEM-9 #rph     address lines /G5_A0, /G5_A1, /G5_A2, /G5_A3 and /G5_BA0 run to U7 and U8 and have no termination resistor: in a fly-by layout the open end reflects (estimate)
                            part U7, part U8
                            related: net /G5_A0, net /G5_A1, net /G5_A2, net /G5_A3, net /G5_BA0
                            max_termination = 100 Ω (derived MEM-9 default)
                            topology = fly-by (assumed address lines that several memories share run from one to the next)
                            fix: a resistor of 39 Ω to 56 Ω from each address, bank and command line to VTT, behind the last memory
```

<!-- berc:generated-end -->

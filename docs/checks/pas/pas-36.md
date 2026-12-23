# `PAS-36` Common-mode choke wrong for the interface it sits on

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-4, NET-23, NET-24 |

**Missing:** the rated current; chokes other than ACT45B.

**Data it needs:** graph, part classes, rails, signal following, part data. **Folds in:** [`HS-9`](../hs/hs-9.md).

<!-- berc:facts-end -->

**Looks at.** Common-mode chokes whose part data gives the stray (leakage) inductance, and the bit rate of the pair they are in.

**What it catches.** A common-mode choke on a differential interface whose differential-mode cut-off is below the signal's bandwidth (a CAN or power-line choke on USB 2 high speed), or whose leakage inductance distorts the signal. USB 3 and PCIe chokes in general are `HS-9`'s.

**Why it matters.** A good signal choke passes the differential signal untouched (flux cancels) and only impedes what is common to both lines. Chokes made for CAN have tens of microhenries common-mode and a leakage (stray) inductance around 0.1 µH (TDK ACT45B) that is fine at 1 Mbit/s and closes a 480 Mbit/s eye from about 0.13 µH up. Chokes for high-speed data list a differential cut-off of GHz.

**Example.** A 51 µH CAN choke reused on a USB 2 port to save a part number: enumeration fails at high speed, full speed works.

**How to check.** For chokes on a recognised bus, work out the cut-off frequency from the leakage inductance and the impedance of the pair, and compare it with half the bit rate.

better_erc (`erc_checks/src/pas/pas_36.rs`) takes the bit rate from `speed` under `[nets]` in the project file, else for USB 2.0 from the part data of the transceivers on the pair. The stray inductance and the impedance of the pair (`pair_impedance`, 100 Ω) give the cut-off frequency `2 Z / (2 π L)`: the inductance lies between a driver and a load that both have the impedance of the pair. A choke is reported when that is below half the bit rate, the fundamental of alternating bits. A choke without data, a pair of unknown rate and the current through the choke are not judged. Chokes on multi-gigabit lanes are reported by `HS-9`.

The defaults of `pair_impedance` and `series_max` are chosen values: no source states them.

**Fix.** A choke specified for the interface.

**References.** TDK, *Common mode filters for automotive signal lines, ACT45B type*, stray inductance of 0.05 to 0.20 µH (p. 1); Coilcraft document 1009, *Common Mode Filter Chokes for High Speed Data Interfaces*.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-36"]`, or for one run with `--set PAS-36.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-36.pair_impedance` | 100 ohm | the differential impedance of a pair, which sets the cut-off frequency with the leakage inductance |
| `PAS-36.series_max` | 100 ohm | the largest resistance between a choke and the transceiver of its pair |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-36` reports on it.

### `pas-36_choke_for_a_slow_bus`

<div class="berc-sheet" markdown>
![The test schematic pas-36_choke_for_a_slow_bus](../../assets/schematics/pas-36_choke_for_a_slow_bus.svg#only-light){ width="1051" }
![The test schematic pas-36_choke_for_a_slow_bus](../../assets/schematics/pas-36_choke_for_a_slow_bus-dark.svg#only-dark){ width="1051" }
</div>

```text
  warning    PAS-36 #x76    common-mode choke L1 puts 150 nH of leakage inductance in a pair for 480 Mbit/s: it cuts the signal off from 212.207 MHz, and half the bit rate has to pass
                            part L1
                            related: net /A_CN, net /A_CP, net /A_N, net /A_P, part U1
                            leakage inductance = 150 nH (datasheet ACT45B p. 1, 51 µH type at 100 kHz)
                            bit rate = 480 Mbit/s (datasheet USB3315-2.1 p. 1, high speed)
                            fix: a common-mode choke that its datasheet specifies for this interface
                            input in1:98380b91796444e4
  warning    PAS-36 #v65    common-mode choke L4 puts 200 nH of leakage inductance in a pair for 480 Mbit/s: it cuts the signal off from 159.155 MHz, and half the bit rate has to pass
                            part L4
                            related: net /D_CN, net /D_CP, net /D_N, net /D_P
                            leakage inductance = 200 nH (datasheet ACT45B p. 1, 100 µH type at 100 kHz)
                            bit rate = 480 Mbit/s (derived the speed the project file states for the line)
                            fix: a common-mode choke that its datasheet specifies for this interface
                            input in1:ca5096f5fe708ad1
```

<!-- berc:generated-end -->

# `RATE-18` Relay, solenoid or motor current above its driver's rating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-5, CFG-2, NET-10 |

**Missing:** package total, start and stall current unless stated, dual transistors.

**Data it needs:** graph, part classes, rails, rail voltages, pin roles, part data.

<!-- berc:facts-end -->

**Looks at.** Each net between a load and the one thing that switches it. The load is a relay whose coil resistance is in the [part database](../../part-database.md), or a relay, solenoid or motor on a net with `nets.NET.current` in the project file. A stated current wins. Otherwise the current is the highest voltage of the supply over the lowest coil resistance, summed over the coils on the net. It is compared with the continuous current of the transistor (`switch_current_max`), or with the maximum output current of the IC pin (`current_max`). The transistors of a half bridge are judged one by one. The check is quiet on a coil with no data, on a driver with no rating, and where two drivers share the load.

**What it catches.** An inductive or high-current load (relay coil, solenoid, motor) driven by something rated for less: a GPIO driving a relay coil directly, a small BJT below the coil current, a driver channel over its per-channel or package rating.

**Why it matters.** The driver overheats or fails, often slowly: a GPIO driving 70 mA works on the bench and fails in the field. Motors draw several times their running current at start and stall, and a driver sized for running current fails at the first blocked rotor.

**Example.** A 5 V relay with a 70 Ω coil (about 71 mA) on an MCU pin rated around 20 mA: the pin's output sags, the relay may not pull in, and the MCU's IO structure is stressed. A ULN2003A channel (500 mA peak per output) handles it, but seven channels at 300 mA together exceed what the package can dissipate.

**How to check.** Follow the load back to its driver. Compute the load current from the coil resistance and the supply, or state it in the project file: for a motor, use the current at start or stall. Compare it with the rating of the transistor, the driver channel or the GPIO. Compare the sum of all channels that are on together with the limit of the package by hand.

**Fix.** A transistor or driver rated for the current (with a freewheeling diode for inductive loads), parallel channels where the driver allows, or a load that draws less.

**References.** TI ULN200x datasheet (SLRS027T): 500 mA per output, package dissipation ([ti.com/lit/ds/symlink/uln2003a](https://www.ti.com/lit/ds/symlink/uln2003a.pdf)); AoE3 chapter 2 (BJT switches with inductive loads).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-18` reports on it.

### `rate-18_load_current`

<div class="berc-sheet" markdown>
![The test schematic rate-18_load_current](../../assets/schematics/rate-18_load_current.svg#only-light){ width="2794" }
![The test schematic rate-18_load_current](../../assets/schematics/rate-18_load_current-dark.svg#only-dark){ width="2794" }
</div>

```text
  warning    RATE-18 #0fb   K1 draws up to 31.2 mA from +5V through U1.3 (PA0), which is rated for 20 mA
                            part K1, pin U1.3
                            related: net +5V, net /K1_LOW
                            +5V voltage = 5 V (derived voltage from the net name)
                            K1 coil resistance = 160.2 Ω (R7002 non-latch coil specifications p. 9, 20 °C, ±10 %) (partdb builtin:kemet/ec2-ee2.toml EC2/EE2 5 V, non-latching)
                            U1.3 (PA0) rated current = 20 mA (partdb builtin:st/stm32g474.toml STM32G474)
                            fix: a transistor or driver channel rated for the current, with a freewheeling diode for the coil
                            input in1:b05c8468f4403f7b
  warning    RATE-18 #8dn   M1 draws the 1.2 A of /M1_LOW through Q2 (MMBT3904LT1G), which is rated for 200 mA
                            part M1, part Q2
                            related: net /M1_LOW
                            /M1_LOW current = 1.2 A (project rate-18_load_current.berc.toml nets."/M1_LOW".current)
                            Q2 (MMBT3904LT1G) rated current = 200 mA (MMBT3904LT1 maximum ratings p. 1) (partdb builtin:onsemi/mmbt3904l.toml MMBT3904L)
                            fix: a transistor or driver channel rated for the current, with a freewheeling diode for the coil
                            input in1:9d96b03694f5889c
  warning    RATE-18 #3fk   M3 draws the 700 mA of /M3_LOW through U2.16 (1C), which is rated for 500 mA
                            part M3, pin U2.16
                            related: net /M3_LOW
                            /M3_LOW current = 700 mA (project rate-18_load_current.berc.toml nets."/M3_LOW".current)
                            U2.16 (1C) rated current = 500 mA (partdb builtin:ti/uln2003a.toml ULN2003A)
                            fix: a transistor or driver channel rated for the current, with a freewheeling diode for the coil
                            input in1:bf7137349597fee8
```

<!-- berc:generated-end -->

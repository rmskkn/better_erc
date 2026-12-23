# I2C checks

The `I2C` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **UM10204** · NXP, *I²C-bus specification and user manual*, Rev. 7.0 (October 2021). The bus standard; section and table numbers below refer to it (fetched 21 Oct 2026 through a headless browser, nxp.com refuses plain HTTP clients). [nxp.com/docs/en/user-guide/UM10204.pdf](https://www.nxp.com/docs/en/user-guide/UM10204.pdf)
- **SLVA689** · TI, *I2C Bus Pullup Resistor Calculation* (2015). [ti.com/lit/an/slva689](https://www.ti.com/lit/an/slva689/slva689.pdf)
- **SLVA704** · TI, *Understanding the I2C Bus* (2015). [ti.com/lit/an/slva704](https://www.ti.com/lit/an/slva704/slva704.pdf)
- **SCPA054** · TI, *Why, When, and How to use I2C Buffers* (2018). [ti.com/lit/an/scpa054](https://www.ti.com/lit/an/scpa054/scpa054.pdf)
- **SMBus 3.1** · SBS-IF, *System Management Bus (SMBus) Specification*, v3.1 (2018). [smbus.org/specs](http://smbus.org/specs/SMBus_3_1_20180319.pdf)
- **Wikipedia, I²C** · a readable overview with the reserved-address table and the SMBus differences. [en.wikipedia.org/wiki/I²C](https://en.wikipedia.org/wiki/I%C2%B2C)
- **AoE3** · Horowitz & Hill, *The Art of Electronics*, 3rd ed. (Cambridge, 2015), chapter 14 (serial buses).

## Shared settings

[I2C-8](i2c-8.md), [I2C-15](i2c-15.md) and [I2C-21](i2c-21.md) judge the same estimate of a line's capacitance against the limits of one bus speed. Their settings go in the `[i2c]` table of the [project file](../../project-file.md), once for the board, or on the command line as `--set i2c.NAME=VALUE`:

```toml
[i2c]
bus_speed = "400k"
cable_capacitance = 100
```

| Setting | Default | What it does |
|---|---|---|
| `i2c.bus_speed` | `100k` | `100k`, `400k` or `1M`: the SCL frequency of the buses, which sets the longest rise time (1000, 300 or 120 ns) and the most capacitance on a line (400 pF, 550 pF at `1M`) |
| `i2c.pin_capacitance` | 10 pF | assumed capacitance of an IC or transistor pin on a line |
| `i2c.trace_capacitance` | 1.5 pF/cm | assumed capacitance of the routed trace, counted when the board file is there |
| `i2c.cable_capacitance` | 0 pF | capacitance of the cable, and of what is behind it, on each line of a bus that reaches a connector |

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`I2C-1` No pull-ups on an I2C bus](i2c-1.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`I2C-2` I2C multiple pull-ups](i2c-2.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`I2C-3` Pull-up from two series resistors to nowhere (part of I2C-1)](i2c-3.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`I2C-4` Pull-up to a non-rail net (resistor with only two pins connected)?](i2c-4.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`I2C-5` I2C address collision (needs addresses in the library, maybe AI can pull them out)](i2c-5.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`I2C-6` I2C going to a connector that isn't FPC or fine pitch B2B: suggest another interface, keep I2C on board?](i2c-6.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`I2C-7` Series tie resistor on an I2C line too high (over 100 Ω)](i2c-7.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`I2C-8` Pull-up too weak for the bus speed: Rp > tr_max / (0.847 · Cb), tr (30-70 %) max 1000 ns at 100k, 300 ns at 400k, 120 ns at 1M; Cb estimated from the pins on the net (or a project setting). Measured on a bench: ~135 pF per line, 10k gives 1170 ns (fails 100k), 2.2k 277 ns (meets 400k), 1M needs ≤ 1.05k](i2c-8.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`I2C-9` Pull-up value outside the recommended range (2.2k-10k): too strong for the sink current (3 mA, 20 mA in Fm+), too weak for the edges ≈ I2C-8](i2c-9.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`I2C-10` SCL and SDA pull-ups of different value](i2c-10.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`I2C-11` I2C device whose supply can be off while the bus is on, without fail-safe (Ioff) inputs: it feeds itself through its ESD diodes and clamps both lines to ~0.6 V, the whole bus is dead ≈ BKF-8](i2c-11.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`I2C-12` SMBus device on an I2C bus: it times out when the clock drops under 10 kHz or a transfer stalls over 25-35 ms, and its fixed thresholds (0.8 / 2.1 V in SMBus 2.0, 0.8 / 1.35 V in 3.0) do not match I2C's 0.3 / 0.7 VDD on 5 V and 1.8 V buses](i2c-12.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`I2C-13` Static-offset bus buffers (P82B96, PCA9600, PCA9515 class) in series, or one facing a device with a low VIL: the buffer's ~0.5 V low is never seen as low, the bus locks](i2c-13.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`I2C-14` Push-pull auto-direction shifter (TXB010x class) on I2C: its direction sensing fails on open-drain lines and with pull-ups under ~50k. Edge-accelerated open-drain parts (TXS01xx) work but their one-shots can glitch slow edges; a plain open-drain shifter (PCA9306, BSS138 pair) is the safe choice ≈ LVL-11](i2c-14.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`I2C-15` I2C mux or switch whose channels, joined by firmware, carry devices with the same address, or whose summed capacitance exceeds the limit](i2c-15.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`I2C-16` Device at a reserved address: 0x00-0x07 (general call, CBUS, Hs master codes) or 0x78-0x7F (10-bit prefix, device ID)](i2c-16.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`I2C-17` Address straps (A0-A2, ADDR, SA0) floating: the address is undefined, or read at power-up only](i2c-17.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`I2C-18` Bus segment behind a translator, isolator, buffer or mux with no pull-ups of its own ≈ I2C-1](i2c-18.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`I2C-19` Pull-ups of a segment to a rail that can be off while the rest of the bus is on ≈ BKF-12](i2c-19.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`I2C-20` Device that stretches the clock for its conversions on a master known not to support stretching (BCM2835 and its errata)](i2c-20.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`I2C-21` Estimated bus capacitance over 400 pF (long cable, many devices): needs a buffer or a slower mode ≈ I2C-8](i2c-21.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`I2C-22` Several masters on one bus: all controllers must support multi-master arbitration, and the firmware must handle bus-busy](i2c-22.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |

<!-- berc:checks-end -->

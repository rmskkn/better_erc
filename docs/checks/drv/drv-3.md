# `DRV-3` PWM from MCU or SoC pins driving transistors directly

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-12 |

**Data it needs:** graph, part classes, values, rails, pin roles, pin functions, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The gate charge of each MOSFET (part data), the MCU pin that drives its gate directly or through resistors, the current of that pin, and the PWM frequency.

**What it catches.** A timer or PWM output of an MCU or SoC wired to the gate of a power MOSFET with no driver in between, where the pin is too weak to switch it quickly.

**Why it matters.** A GPIO sources and sinks a few milliamps to a few tens of milliamps; a power FET's gate charge is tens of nanocoulombs. The edges become microseconds long, the FET spends that time in its linear region at every switching event and heats, and the drain's dV/dt couples back into the pin through the Miller capacitance. A fault in the FET (gate-drain short) puts the load voltage on the MCU pin.

**Example.** A 20 kHz PWM from a timer pin into an IRLZ44N driving a 12 V heater: the FET runs hot at half load, the switching losses rather than RDS(on) dominate; a gate driver (UCC27517 class) fixes it.

**How to check.** The pin moves the gate charge at its highest output current, and that sets the shortest possible edge. The check reports a pin when one edge takes more than `edge_share_max` (2 %) of the PWM period. MOSFETs in parallel on one pin count together. The frequency is the `speed` that the project file states for the net, or else `pwm_frequency` (20 kHz). The current is the absolute maximum in the part data, or else `pin_current` (20 mA). A finding that rests on one of these two defaults is an estimate.

Nearly every MCU pin has a timer channel, so the check needs a sign that the pin carries a PWM: a timer function chosen on the symbol, a net name such as `FAN_PWM` or `TIM3_CH1`, or a `speed` in the project file. It reports nothing for a MOSFET without a gate charge in the part data, for an MCU without pin data, for a gate net that another IC also drives, or for a bipolar transistor.

The defaults of `edge_share_max`, `pwm_frequency`, and `pin_current` are chosen values, not datasheet figures.

**Fix.** A gate driver, or a series resistor plus a gate-source pull-down for slow PWM; keep the pin off the gate directly.

**References.** SLUA618 §3.1 "PWM Direct Drive", §3.1.2 "Driver Protection", §2.3 "MOSFET Critical Parameters" (Miller effect); AN11158 §2.6.2.1 "Gate charge".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRV-3"]`, or for one run with `--set DRV-3.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRV-3.edge_share_max` | 0.02 | how long one switching edge may take, as a fraction of the PWM period |
| `DRV-3.pwm_frequency` | 20000 Hz | the PWM frequency taken for a net without a `speed` in the project file |
| `DRV-3.pin_current` | 0.02 A | the output current taken for a pin without one in the part data |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-3` reports on it.

### `drv-3_pwm_gate`

<div class="berc-sheet" markdown>
![The test schematic drv-3_pwm_gate](../../assets/schematics/drv-3_pwm_gate.svg#only-light){ width="2150" }
![The test schematic drv-3_pwm_gate](../../assets/schematics/drv-3_pwm_gate-dark.svg#only-dark){ width="2150" }
</div>

```text
  warning    DRV-3 #9tq     PWM pin U1.11 (PA0) drives the gate of Q1 without a gate driver: at 15 mA an edge takes 3.2 µs, 6 % of the period at 20 kHz, and the transistor heats in each (estimate)
                            net /HEATER_PWM, part Q1
                            related: pin U1.11
                            Q1 gate charge = 48.0 nC (IRLZ44N p. 2, at 5 V) (partdb builtin:infineon/irlz44n.toml IRLZ44N)
                            U1.11 current = 15 mA (partdb builtin:st/stm32g0b1.toml STM32G0B1)
                            PWM frequency = 20 kHz (assumed `pwm_frequency` of DRV-3)
                            fix: a gate driver between the pin and the gate, or a MOSFET with less gate charge; for a slower PWM state its `speed` on the net in the project file
                            input in1:6cb71517529e4707
  warning    DRV-3 #e8r     PWM pin U1.12 (PA1) drives the gate of Q2 without a gate driver: at 15 mA an edge takes 3.2 µs, 6 % of the period at 20 kHz, and the transistor heats in each
                            net /PUMP, part Q2
                            related: pin U1.12
                            Q2 gate charge = 48.0 nC (IRLZ44N p. 2, at 5 V) (partdb builtin:infineon/irlz44n.toml IRLZ44N)
                            U1.12 current = 15 mA (partdb builtin:st/stm32g0b1.toml STM32G0B1)
                            PWM frequency = 20 kHz (project drv-3_pwm_gate.berc.toml nets."/PUMP".speed)
                            fix: a gate driver between the pin and the gate, or a MOSFET with less gate charge; for a slower PWM state its `speed` on the net in the project file
                            input in1:b5d4d73704626682
```

<!-- berc:generated-end -->

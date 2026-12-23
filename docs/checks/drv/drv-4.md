# `DRV-4` Several gates on one driver: charge-pump capacity

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, CFG-5 |

**Missing:** controllers without data; pumps with a reservoir capacitor.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The drivers whose datasheet gives the current of their charge pump (`gate_current` in the part database), and the MOSFETs whose gates their output reaches, directly or through gate resistors up to `gate_resistor_max`. For two MOSFETs or more it adds up the gate charges, and the current that resistors from the gates to the sources or to ground take at full gate voltage.

**What it catches.** Several gates on the charge pump of an ideal-diode, hot-swap or high-side controller, if charging them takes longer than `turn_on_max` (1 ms) or the resistors at the gates take more than `load_share_max` (half) of the lowest current the datasheet gives for the pump. Both limits are chosen values, not datasheet figures. An ideal-diode controller turns on slowly by design, its load current in the body diode meanwhile: raise `turn_on_max` where that is acceptable.

**What it leaves out.** A driver without data in the part database, and a charge pump that supplies its gates from a reservoir capacitor: there the capacitor counts, not the current. A single MOSFET is not judged. A MOSFET without a gate charge in the part database adds nothing to the time, so the real time is longer.

**Why it matters.** A charge pump supplies microamps to a few hundred microamps. Each extra gate adds its charge and its leakage (and that of any gate TVS or pull-down): turn-on slows from microseconds to milliseconds, the FETs sit in their linear region meanwhile, and a gate-source resistor sized for one FET may hold the gate below full enhancement.

**Example.** An ideal-diode controller whose datasheet assumes one FET, given two in parallel for current: the turn-on time doubles, and a 100 kΩ gate pull-down per FET (two in parallel, 50 kΩ) takes enough of the charge pump's current that the gates never reach their full drive.

**How to check.** Divide the sum of the gate charges by the driver's gate current for the turn-on time. Divide the gate drive voltage by the gate-source resistors in parallel for their current, and compare it with the lowest gate current in the datasheet.

**Fix.** Check the driver's charge-pump current against the total; use a driver with a stronger pump or a separate supply, or fewer, larger FETs.

**References.** AN11158 §2.6.2.1 "Gate charge"; SLVAE57 §6.6.1 "Back-to-Back FET Driving Ideal Diode Controllers"; the driver's datasheet (charge-pump current).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRV-4"]`, or for one run with `--set DRV-4.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRV-4.turn_on_max` | 0.001 s | the longest time that the driver's current may take to charge all of its gates |
| `DRV-4.load_share_max` | 0.5 | the largest share of the driver's lowest current that the resistors at the gates may take |
| `DRV-4.gate_resistor_max` | 1000 ohm | the largest resistor between the driver and a gate that counts as a gate resistor |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-4` reports on it.

### `drv-4_charge_pump_gates`

<div class="berc-sheet" markdown>
![The test schematic drv-4_charge_pump_gates](../../assets/schematics/drv-4_charge_pump_gates.svg#only-light){ width="2571" }
![The test schematic drv-4_charge_pump_gates](../../assets/schematics/drv-4_charge_pump_gates-dark.svg#only-dark){ width="2571" }
</div>

```text
  warning    DRV-4 #m84     U1.5 (GATE) gives 32 µA to the gates of Q1 and Q2: it takes 3 ms to charge their 96 nC
                            part Q1, part Q2, pin U1.5
                            U1 gate current = 32 µA (datasheet SNVS629F table 6.6 p. 5, at 12 V to 75 V)
                            Q1 gate charge = 48 nC (datasheet IRLZ44N p. 2, at 5 V)
                            Q2 gate charge = 48 nC (datasheet IRLZ44N p. 2, at 5 V)
                            fix: a driver with a stronger charge pump, fewer MOSFETs with a lower gate charge, or larger resistors at the gates
                            input in1:b654491919391499
  warning    DRV-4 #pd9     U2.5 (GATE) gives 32 µA to the gates of Q3 and Q4: R3 and R4 take 240 µA at full gate voltage, of 20 µA that the driver gives at least
                            part Q3, part Q4, pin U2.5
                            related: part R3, part R4
                            U2 gate current = 32 µA (datasheet SNVS629F table 6.6 p. 5, at 12 V to 75 V)
                            U2 gate drive = 12 V (datasheet SNVS629F table 6.6 p. 5, at 12 V to 75 V)
                            fix: a driver with a stronger charge pump, fewer MOSFETs with a lower gate charge, or larger resistors at the gates
                            input in1:e967f42a27584968
  warning    DRV-4 #twd     U5.5 (GATE) gives 32 µA to the gates of Q8 and Q9: R5 takes 12 µA at full gate voltage, of 20 µA that the driver gives at least
                            part Q8, part Q9, pin U5.5
                            related: part R5
                            U5 gate current = 32 µA (datasheet SNVS629F table 6.6 p. 5, at 12 V to 75 V)
                            U5 gate drive = 12 V (datasheet SNVS629F table 6.6 p. 5, at 12 V to 75 V)
                            fix: a driver with a stronger charge pump, fewer MOSFETs with a lower gate charge, or larger resistors at the gates
                            input in1:e2dfce3cc64a519b
```

<!-- berc:generated-end -->

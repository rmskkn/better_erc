# Calculations of lookup.kicad_sch

Power state: everything on

## Consumption

### +5V current

| Figure | Value | Lowest to highest |
| --- | --- | --- |
| Counted current | 166.7 µA | 158.7 µA to 175.4 µA |
| Total current | 166.7 µA | 158.7 µA to 175.4 µA |
| Counted power | 833.3 µW | 793.7 µW to 877.2 µW |

Consumers:

| Part | Rail | What | Current |
| --- | --- | --- | --- |
| R1 | +5V | R1, R2 | 166.7 µA (158.7 µA to 175.4 µA) |

In the power state `everything on`.

The figures rest on:

| Input | Value | Source |
| --- | --- | --- |
| +5V | 5 V | derived voltage from the net name |
| R1 | 10 kΩ | sch lookup.kicad_sch |
| R1 tolerance | 5 % | assumed 5 %, no source states the tolerance |
| R2 | 20 kΩ | sch lookup.kicad_sch |
| R2 tolerance | 5 % | assumed 5 %, no source states the tolerance |

**2 entries without a known figure**

Missing most often, in 2 of 2: No source states the supply current of U1: the project file can state the `current` of +3V3. The same holds for U2.

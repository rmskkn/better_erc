# Calculations of lookup.kicad_sch

Power state: everything on

## Voltage dividers

### /VBUS_SENSE from +5V

| Figure | Value | Lowest to highest |
| --- | --- | --- |
| Tap voltage | 3.333 V | 3.22 V to 3.443 V |
| Top voltage | 5 V |  |
| Ratio | 0.6667 | 0.6441 to 0.6885 |
| Coefficient | 1.5 | 1.452 to 1.553 |
| Source impedance | 6.667 kΩ | 6.333 kΩ to 7 kΩ |
| Divider current | 166.7 µA | 158.7 µA to 175.4 µA |
| Shift by leakage | unknown: No source states the leakage current of U1.3: a part file for its MPN would. |  |
| Highest voltage, resistors | unknown: No source states the working voltage of R1: an MPN with data in the parts snapshot or a part file would. |  |
| Highest voltage, pins | unknown: No source states the highest voltage of U1.3: a part file for its MPN would. |  |

Resistors:

| Part | Value | Voltage | Power | Highest top voltage |
| --- | --- | --- | --- | --- |
| R1 | 10 kΩ (9.5 kΩ to 10.5 kΩ) | 1.667 V (1.557 V to 1.78 V) | 277.8 µW (255.3 µW to 301.6 µW) | unknown: No source states the working voltage of R1: an MPN with data in the parts snapshot or a part file would. |
| R2 | 20 kΩ (19 kΩ to 21 kΩ) | 3.333 V (3.22 V to 3.443 V) | 555.6 µW (529.1 µW to 584.8 µW) | unknown: No source states the working voltage of R2: an MPN with data in the parts snapshot or a part file would. |

The figures rest on:

| Input | Value | Source |
| --- | --- | --- |
| +5V | 5 V | derived voltage from the net name |
| R1 | 10 kΩ | sch lookup.kicad_sch |
| R1 tolerance | 5 % | assumed 5 %, no source states the tolerance |
| R2 | 20 kΩ | sch lookup.kicad_sch |
| R2 tolerance | 5 % | assumed 5 %, no source states the tolerance |

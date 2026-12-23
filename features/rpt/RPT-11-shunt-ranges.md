---
id: RPT-11
title: Shunt ranges
status: done
summary: "Shunt voltages with optional amplifier: resulting values and current ranges."
code:
  - erc_calc/src/shunt.rs
  - erc_calc/tests/it/shunt.rs
---

A shunt is a resistor below 1 Ω, or parallel ones, that a current-sense amplifier, an op-amp stage (non-inverting, inverting or difference) or an ADC reads. Each reader gives an entry: shunt voltage, power, gain, output, measured current range and the current of one ADC step, with the ends that the tolerances allow. A monitor without an output pin is taken to measure both directions, which a note says. A shunt that nothing readable measures has its voltage and power only. The offset and the bias current of the amplifier are not in the figures, nor is the gain that filter resistors take from a sense amplifier; a note names those resistors. `berc calc --only shunt` and the Calculations page show them.

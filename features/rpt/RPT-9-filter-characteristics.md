---
id: RPT-9
title: Filter characteristics
status: done
summary: "RC and LC filters: corner frequencies, pass-band gain, resonance and its peak, gain and phase over frequency."
code:
  - erc_calc/src/filter.rs
  - erc_calc/tests/it/filter.rs
---

Signal filters lead from one source to the pins that read them, also in front of a differential input. Supply filters are a resistor, inductor or bead in front of a rail or a supply pin. The inputs `source`, `load` and `at` give the resistance of the source and of the load, and a frequency to work out the gain at. The types are low-pass, high-pass, band-pass, band-stop, and a step between two gains.

A bead without a stated inductance counts with the one that its impedance at 100 MHz gives, marked as assumed. Capacitors count without their series resistance, and what a filtered rail feeds further on is not part of the filter. Antenna matching and common-mode chokes give no entry. Filters between two pins that may both drive, and balanced dividers, get a note instead of an entry.

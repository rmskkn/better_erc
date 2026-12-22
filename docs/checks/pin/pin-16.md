# `PIN-16` No undervoltage lockout on a power input whose source can sag

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on CFG-2, NET-7 |

<!-- berc:facts-end -->

**Looks at.** Inputs from a source that can sag (battery, long cable), the UVLO of the regulators on them.

**What it catches.** An input from a battery or through a long cable where no UVLO (the regulator's own, an EN-pin divider, a supervisor, an eFuse) stops the board at a defined voltage with hysteresis.

**Why it matters.** As the source sags, the regulator runs out of headroom and its output follows the input down; the MCU sees a slow brown-out and may write corrupt flash. With a high-impedance source the regulator turning on pulls the input below its threshold, turns off, lets it recover and turns on again: a restart loop that looks like a firmware crash. Hysteresis bigger than the drop at turn-on is what stops it.

**Example.** A board on 3 m of thin cable from a 12 V supply: at turn-on the load current drops 1.5 V across the cable, the buck's UVLO hysteresis is only 0.3 V, and the board chatters on and off until the bulk capacitors happen to carry it through. An AP64060 with its EN tied to VIN has only its internal UVLO (about 3.8 V) to define when it starts: enough for a USB supply, a decision to revisit if the board ever runs from a cable or a battery.

**How to check.** Which sources can sag is a project setting (battery, cable length: `CFG-2`); the regulator's UVLO threshold and hysteresis come from part data (`NET-7`), an EN divider from the netlist. Flag inputs where the threshold is below the lowest safe input or the hysteresis below the expected drop.

**Fix.** An EN-pin divider (with hysteresis resistor) to set the start and stop voltages, a supervisor driving EN, or an eFuse with adjustable UVLO.

**References.** SLVA769A §1 (the need for UVLO, battery applications), §3 (hysteresis and UVLO "bouncing", long cables); `BAT-6` for the battery-drain side.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

# `LAY-12` Big THT pads into a plane without thermal relief

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** Zone connection settings per zone and pad, pad sizes.

**What it catches.** Large through-hole pads (connector pins, screw terminals, power THT parts) connected solidly to a copper plane on one or more layers.

**Why it matters.** The plane draws heat out of the joint faster than the iron or the wave can put it in: the solder does not wet the barrel, the joint is cold or needs so much heat that the part or the board is damaged. Thermal spokes limit the heat flow while keeping the electrical connection.

**Example.** The ground pins of a DB-9 connector connect solidly to the plane: soldering them by hand is hard, and thermal relief on those pins fixes it.

**How to check.** For each THT pad above a size threshold and connected to a zone, read the effective zone connection (zone setting, footprint or pad override); report "solid" connections, with the number of planes involved.

**Fix.** Thermal relief connections on THT pads; solid connection only for high-current or RF pads where it is needed, with the extra soldering effort planned.

**References.** Wikipedia, Thermal relief ([en.wikipedia.org/wiki/Thermal_relief](https://en.wikipedia.org/wiki/Thermal_relief)); KiCad PCB "Working with zones".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

# `LAY-14` Creepage and clearance across high voltage and isolation barriers

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Copper geometry, net voltages and the isolation requirement per barrier.

**What it catches.** Copper on two sides of an isolation barrier (digital isolator, optocoupler, transformer, isolated DC-DC) or between high-voltage nets closer than the required clearance (through air) or creepage (along the surface).

**Why it matters.** An isolated interface is only as isolated as its narrowest copper gap. A ground pour that creeps under an isolator, a via placed in the barrier, or a trace routed across it reduces the creepage to whatever the layout left, and the board fails its hipot test or, worse, passes it new and fails in a dirty, humid installation. The barrier is also a safety feature on mains- or high-voltage-connected products.

**Example.** An isolated CAN interface with a digital isolator whose wide-body package is specified with about 8 mm creepage pin to pin: a ground pour on the bus side extended under the package to within 1.5 mm of a logic-side pad reduces the board's creepage to 1.5 mm, whatever the isolator is rated for.

**How to check.** Take the barrier from the parts that form it and the net sets on each side (the project gives the required clearance and creepage per barrier, `CFG-2`); compute the minimum copper-to-copper distance between the sets on each layer and along the surface (slots count). Report distances below the requirement.

**Fix.** A copper keep-out across the full barrier on all layers, a slot under the part where creepage is short, parts with the right package rating; the required distances from the applicable safety standard.

**References.** IPC-2221B (conductor spacing by voltage); IEC 62368-1 (creepage and clearance for insulation), by title; KiCad PCB "Rule areas (keepouts)".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

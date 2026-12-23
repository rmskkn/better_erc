# `WIRE-7` No-connect flag on a pin that also has a wire

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3 |

**Data it needs:** graph, schematic drawing, drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (no-connect flags, wires, labels, pin positions) and the nets of the flagged pins.

**What it catches.** A pin with a no-connect flag whose net also reaches another pin or a power symbol, or a flag sitting on a pin that has a wire or a label at the same point.

**Why it matters.** The flag says "deliberately unconnected", the wire says the opposite. One of the two is stale: either the pin was later put to use and the flag forgotten (harmless to the copper, but it hides the next real open pin from review), or the flag is right and the wire joins something that must not be there.

**Example.** An unused comparator output flagged no-connect, later wired to a spare GPIO for a test: the flag stays and the review checklist "all NC pins are intended" passes over a pin that now drives a net.

**How to check.** Compare each flag's position with pin ends and wire ends, then look at the net of the pin found. Pins stacked at one point of one symbol count as one pin. A flag on the far end of a stub that reaches no other pin is fine, with or without a label on the stub: it marks the stub as open on purpose. KiCad reports connected flags too.

**Fix.** Delete the flag or the wire, whichever is stale.

**References.** KiCad "A pin with a "no connection" flag is connected" (`no_connect_connected`), section "No-connection flags".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only WIRE-7` reports on it.

### `wire-7_flag_on_wired_pin`

<div class="berc-sheet" markdown>
![The test schematic wire-7_flag_on_wired_pin](../../assets/schematics/wire-7_flag_on_wired_pin.svg#only-light){ width="1242" }
![The test schematic wire-7_flag_on_wired_pin](../../assets/schematics/wire-7_flag_on_wired_pin-dark.svg#only-dark){ width="1242" }
</div>

```text
  error      WIRE-7 #xr1    R5.2 has a no-connect flag and also connects to the power net GND
                            net GND, pin R5.2
                            fix: delete the flag or the connection, whichever is stale
  error      WIRE-7 #a87    J1.1 (Pin_1) has a no-connect flag and also connects to R1.1
                            pin J1.1
                            related: pin R1.1
                            fix: delete the flag or the connection, whichever is stale
  error      WIRE-7 #wab    J2.2 (Pin_2) has a no-connect flag and also connects to the label `SPARE`
                            pin J2.2
                            fix: delete the flag or the connection, whichever is stale
  error      WIRE-7 #evh    R2.1 has a no-connect flag and also connects to R3.1
                            pin R2.1
                            related: pin R3.1
                            fix: delete the flag or the connection, whichever is stale
  error      WIRE-7 #2jd    U1.3 (OUT) has a no-connect flag and also connects to R6.1
                            pin U1.3
                            related: pin R6.1
                            fix: delete the flag or the connection, whichever is stale
```

WIRE-7 also fires on the test schematics of other checks: `bom-19_odd_one_out`, `wire-9_flagged_required_pins`.

<!-- berc:generated-end -->

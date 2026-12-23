# `PIN-3` Power outputs on connectors from nets used on board

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5 |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Connector pins on rails, the loads on the same rail.

**What it catches.** A connector pin that hands a board rail to the outside world (a header, an expansion connector, a sensor port) with nothing between the pin and the rail that the board's own parts run from, or only a slow polyfuse.

**Why it matters.** Whatever is plugged in can short the pin: a miswired cable, a dead adapter card, a probe slip. The short pulls down the rail the MCU runs on, so the board browns out instead of reporting the fault, and a polyfuse takes from milliseconds to seconds to trip, which is long enough to reset everything and sometimes to latch a regulator off.

**Example.** A header's 3.3 V output pin is the board's own `+3V3` rail through a polyfuse with 100 mA hold and 300 mA trip current. A short on the pin drags the MCU's 3.3 V down until the polyfuse heats up. A current-limited load switch avoids that but takes board space. Leaving it out is a decision, and the check exists so it is made on purpose.

**How to check.** A connector pin on a rail of the power structure (`NET-5`) that also feeds on-board loads, where the path from the pin to the rail contains no IC (load switch, eFuse, current-limited switch): a graph query. The message lists only the parts in series between the pin and the supply that feeds the rail. Report the polyfuse-only case at a lower severity.

**Fix.** A current-limited load switch or eFuse per output (TPS2553, TPS25947 class), with its fault output read by the MCU; or a separate regulator for the outputs so a short does not touch the board's own rail.

**References.** SLVA862A §3.2 (overcurrent protection), §3.3 (short-circuit protection), §1 (PTC reaction time); Wikipedia, Resettable fuse.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-3` reports on it.

### `pin-3_series_parts`

<div class="berc-sheet" markdown>
![The test schematic pin-3_series_parts](../../assets/schematics/pin-3_series_parts.svg#only-light){ width="2153" }
![The test schematic pin-3_series_parts](../../assets/schematics/pin-3_series_parts-dark.svg#only-dark){ width="2153" }
</div>

```text
  warning    PIN-3 #cqc     J2.1 (Pin_1) hands /5V_EXT out to the connector through FB1 only: a short there pulls down the rail U1 run from
                            net /5V_EXT, pin J2.1
                            related: part FB1, part U1
                            fix: a current-limited load switch or eFuse per output (TPS2553, TPS25947 class) with its fault output read by the MCU, or a separate regulator for the outputs
```

### `pin-3_unprotected_outputs`

<div class="berc-sheet" markdown>
![The test schematic pin-3_unprotected_outputs](../../assets/schematics/pin-3_unprotected_outputs.svg#only-light){ width="2555" }
![The test schematic pin-3_unprotected_outputs](../../assets/schematics/pin-3_unprotected_outputs-dark.svg#only-dark){ width="2555" }
</div>

```text
  warning    PIN-3 #1km     J3.1 (Pin_1) hands +3V3 out to the connector directly: a short there pulls down the rail U2 and U3 run from
                            net +3V3, pin J3.1
                            related: part U2, part U3
                            fix: a current-limited load switch or eFuse per output (TPS2553, TPS25947 class) with its fault output read by the MCU, or a separate regulator for the outputs
  suggestion PIN-3 #q99     J2.1 (Pin_1) hands +3V3_OUT out to the connector through F2 only: a short there pulls down the rail U2 and U3 run from
                            net +3V3_OUT, pin J2.1
                            related: part F2, part U2, part U3
                            fix: a current-limited load switch or eFuse per output (TPS2553, TPS25947 class) with its fault output read by the MCU, or a separate regulator for the outputs
  suggestion PIN-3 #fzd     J2.2 (Pin_2) hands +5V0_OUT out to the connector through F1 and F3 only: a short there pulls down the rail U1 and U4 run from
                            net +5V0_OUT, pin J2.2
                            related: part F1, part F3, part U1, part U4
                            fix: a current-limited load switch or eFuse per output (TPS2553, TPS25947 class) with its fault output read by the MCU, or a separate regulator for the outputs
```

PIN-3 also fires on the test schematics of other checks: `bat-3_load_on_battery`, `bat-6_low_lockout`, `bkf-11_terminal_block`, `bkf-9_driven_while_off`, `conn-11_contact_current`, `dbg-13_card_without_warning`, `dbg-13_watched_input`, `mem-12_card_power`, `name-8_moving_rails`, `pin-10_polyfuse_hold`, `pin-12_joined_sources`, `pin-13_series_diode`, `rail-13_disabled_boost`, `rail-21_derated_output_caps`, `rail-26_slow_rectifiers`, `rate-28_inductor_heating`, `seq-3_card_supply`, `seq-9_switched_supplies`, `wire-14_ground_pin_not_ground`.

<!-- berc:generated-end -->

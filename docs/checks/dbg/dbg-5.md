# `DBG-5` No error flag LEDs when flags aren't routed to IOs

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on `NET-7` |

**Data it needs:** graph, part classes, rails, pin roles.

<!-- berc:facts-end -->

**Looks at.** Fault outputs of ICs (`FAULT`, `FLT`, `FLG`, `OC`, `ERR`, by the pin model and the name) and the status outputs of battery chargers (`CHG`, `STAT`, `PG`), with everything on their nets and behind resistors and jumpers on them. ICs on an I2C or SPI bus are left out: a controller can read their state there.

**What it catches.** A part whose fault or status outputs are all left open, or go to nothing but a pull-up. The power-good output of a regulator is not reported: its rail shows the same. An interrupt or alert output is not a fault flag.

**Why it matters.** A load switch that trips, a charger that stops on a timer fault, a regulator that never reaches power-good: the part knows and says so on a pin, and nobody listens. Without a GPIO or an LED the failure looks like "the board does nothing" and is found with a scope after an hour.

**Example.** A TI BQ24075 charger whose open-drain CHG and PGOOD outputs, meant to drive LEDs, are left unconnected: a battery that never charges cannot be told from a charger that was never powered.

**How to check.** For each such output, look for a GPIO, an LED, a connector or a test point on its net or one or more resistors away. None on any flag of the part is one finding for the part. A flag tied to a rail or ground counts as decided, and so does one wired to any other part. An LED or test point that is not fitted counts too: it can be fitted when the fault is looked for.

**Fix.** Route the flag to a GPIO; when pins are short, put an LED (open-drain flags can sink it directly) or at least a test point.

**References.** The part's datasheet (pin description of the flag); catalogue `RAIL-14`, `IO-15`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-5` reports on it.

### `dbg-5_silent_flags`

<div class="berc-sheet" markdown>
![The test schematic dbg-5_silent_flags](../../assets/schematics/dbg-5_silent_flags.svg#only-light){ width="2643" }
![The test schematic dbg-5_silent_flags](../../assets/schematics/dbg-5_silent_flags-dark.svg#only-dark){ width="2643" }
</div>

```text
  suggestion DBG-5 #bkq     U1.4 (~{FLT}) reaches no GPIO, LED, connector or test point: when U1 trips, nothing on the board shows it
                            part U1, pin U1.4
                            U1.4 = fault output (derived pin name `~{FLT}` on a load switch)
                            fix: a GPIO; without a free one, an LED with its resistor from the rail, or at least a test point with a pull-up
  suggestion DBG-5 #mcb     U20.5 (~{OC}) reaches no GPIO, LED, connector or test point: when U20 trips, nothing on the board shows it
                            part U20, pin U20.5
                            U20.5 = fault output (derived pin name `~{OC}` on a load switch)
                            fix: a GPIO; without a free one, an LED with its resistor from the rail, or at least a test point with a pull-up
  suggestion DBG-5 #tn8     U22.5 (nFLTB) reaches no GPIO, LED, connector or test point: when U22 trips, nothing on the board shows it
                            part U22, pin U22.5
                            U22.5 = fault output (derived pin name `nFLTB` on a load switch)
                            fix: a GPIO; without a free one, an LED with its resistor from the rail, or at least a test point with a pull-up
  suggestion DBG-5 #bac     U2.4 (~{FLT}) reaches no GPIO, LED, connector or test point: when U2 trips, nothing on the board shows it
                            part U2, pin U2.4
                            U2.4 = fault output (derived pin name `~{FLT}` on a load switch)
                            fix: a GPIO; without a free one, an LED with its resistor from the rail, or at least a test point with a pull-up
  suggestion DBG-5 #rty     U8.4 (~{CHG}) and U8.5 (~{PGOOD}) reach no GPIO, LED, connector or test point: when U8 stops charging, nothing on the board shows it
                            part U8, pin U8.4, pin U8.5
                            U8.5 = status output (derived pin name `~{PGOOD}` on a regulator)
                            fix: a GPIO; without a free one, an LED with its resistor from the rail, or at least a test point with a pull-up
```

DBG-5 also fires on the test schematics of other checks: `draw-12_right_to_left`, `draw-24_small_text`, `lib-10_exposed_pads`, `lib-4_pin_types`, `mem-12_card_power`, `rail-6_current_limit`, `seq-9_switched_supplies`, `usb-1_no_rd`, `usb-3_sbu_pull_downs`, `usb-7_two_terminations`, `wire-9_flagged_required_pins`.

<!-- berc:generated-end -->

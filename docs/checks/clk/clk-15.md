# `CLK-15` One reset net shared by the MCU and its peripherals

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on IMP-1 |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Reset pins of all parts on the net.

**What it catches.** The MCU's reset pin and the reset inputs of peripherals on one net.

**Why it matters.** Any reset of the MCU (debugger, watchdog, software reset, which on STM32 all drive NRST low, AN5096 §1.3.2) then resets every peripheral: configurations are lost on each firmware restart, a debugger reset during bring-up takes the whole board down, and a peripheral the MCU needs during recovery is held in reset (the same trap as `IO-13`).

**Example.** An MCU and an Ethernet PHY on one `NRST` net: every software reset re-runs the PHY's strap latch and auto-negotiation, dropping the link for two seconds on each firmware update.

**How to check.** Nets that carry the reset pin of a controller and reset pins of other parts (`IMP-1`).

**Fix.** Give peripherals their own reset from a GPIO (with a pull, `IO-13`) or from the power supervisor, and keep the MCU's NRST for the MCU and the debugger.

**References.** AN5096 §1.3.2; USB251xB §5.5.1 (what a hub loses on reset).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-15` reports on it.

### `clk-15_shared_reset`

<div class="berc-sheet" markdown>
![The test schematic clk-15_shared_reset](../../assets/schematics/clk-15_shared_reset.svg#only-light){ width="2925" }
![The test schematic clk-15_shared_reset](../../assets/schematics/clk-15_shared_reset-dark.svg#only-dark){ width="2925" }
</div>

```text
  warning    CLK-15 #r31    U1 shares its reset /NRST with U2: every debugger, watchdog or software reset resets them too
                            net /NRST, pin U1.3, pin U2.3
                            fix: a reset of their own for the peripherals, from a GPIO with a pull (IO-13) or the supervisor; NRST for the MCU and the debugger
```

CLK-15 also fires on the test schematics of other checks: `boot-2_shared_straps`, `leak-3_spare_pins`, `mux-4_reset_pin_as_gpio`.

<!-- berc:generated-end -->

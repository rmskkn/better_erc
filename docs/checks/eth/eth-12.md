# `ETH-12` PHY reset released before its clock is stable

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-8, NET-10 |

**Missing:** resets delayed by an RC, clocks from a generator IC.

**Data it needs:** graph, part classes, values, rails, pin roles, part data, signal following.

<!-- berc:facts-end -->

**Looks at.** The PHY's clock input and what drives it, the enable of an oscillator there, and the pulls, capacitors and drivers on the PHY's reset pin.

**What it catches.** A PHY reset that rises before the PHY's clock runs: the clock comes from an MCU output, or from an oscillator that an MCU has to enable, and nothing holds the reset low until then.

**Why it matters.** The PHY samples its straps and starts its PLL when reset is released; without a clock it latches garbage or never starts. The LAN8720A needs a hardware reset after power-up, held for at least 100 µs, with the clock already present on XTAL1/CLKIN; the DP83867 wants XI stable for at least 1 µs during the reset pulse. A floating reset follows whatever the MCU pin does in its own reset and boot.

**Example.** LAN8720A clocked from an STM32's MCO output, nRST wired to a GPIO with no pull-down: the PHY comes out of power-on reset with no clock, MCO starts only when firmware configures it, and link works only after a soft reset of the PHY that the firmware happens to do.

**How to check.** Follow the clock input of each PHY to its source. A crystal or an oscillator that runs with the supply passes. An MCU pin with a clock output among its functions gives no clock before firmware sets it up, and an oscillator with its enable pulled to off gives none before an MCU pin enables it. In those two cases the reset pin has to be held low by a pull-down, or set by another part such as a supervisor. A capacitor to ground on the reset delays it, and is not judged, as the time that firmware takes is not known. A reset pin without a pull-up is `CLK-5`.

**Fix.** Pull the PHY reset low and release it from firmware after the clock runs, or use a free-running crystal on the PHY; add an RC or supervisor if no GPIO is free.

**References.** LAN8720A §3.8.5.1 (hardware reset required after power-up, clock during reset), §5.5.3 (trstia 100 µs); DP83867 §6.6 (power-up timing), §6.7 (reset timing, T4: XI stable during reset); SNLA079 §11.1.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ETH-12` reports on it.

### `eth-12_reset_before_clock`

<div class="berc-sheet" markdown>
![The test schematic eth-12_reset_before_clock](../../assets/schematics/eth-12_reset_before_clock.svg#only-light){ width="3367" }
![The test schematic eth-12_reset_before_clock](../../assets/schematics/eth-12_reset_before_clock-dark.svg#only-dark){ width="3367" }
</div>

```text
  warning    ETH-12 #g7z    R1 holds up U1.15 (~{RST}), so the PHY leaves its reset with the supply, while its clock at U1.5 (XTAL1/CLKIN) comes from U9.67 (PA8), which gives none before firmware sets it up: it reads its straps and starts its PLL without a clock
                            pin U1.15
                            related: part R1, pin U1.5, pin U9.67
                            clock output of U9.67 = off in reset (vendor MCU pin data)
                            fix: a pull-down on the PHY's reset and a GPIO that releases it once the clock runs, or a crystal or a free-running oscillator for the PHY
  warning    ETH-12 #95d    nothing on the board holds U2.15 (~{RST}), so the PHY leaves its reset with the supply, while its clock at U2.5 (XTAL1/CLKIN) comes from X1, off until U9.81 (PD0) enables it at X1.1 (EN): it reads its straps and starts its PLL without a clock
                            pin U2.15
                            related: part X1, pin U2.5, pin U9.81, pin X1.1
                            enable of X1 = off in reset (derived the pull on its enable)
                            fix: a pull-down on the PHY's reset and a GPIO that releases it once the clock runs, or a crystal or a free-running oscillator for the PHY
```

<!-- berc:generated-end -->

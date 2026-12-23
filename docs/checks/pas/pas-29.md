# `PAS-29` NTC inrush limiter without a bypass or on a supply that restarts quickly

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, NET-23 |

**Missing:** a restart within the cooling time.

**Data it needs:** graph, part classes, values, rails, signal following, passive roles, pin roles.

<!-- berc:facts-end -->

**Looks at.** The thermistor between two rails, and what else connects them.

**What it catches.** A power NTC in series with a supply input to limit inrush, with no relay or FET that bypasses it once running, or on a supply that can be switched off and on within the NTC's cooling time.

**Why it matters.** An inrush NTC limits current only while it is cold. Running, it sits hot at a low resistance and dissipates continuously; switched off and on quickly it is still hot and does not limit the second inrush. Its energy rating is finite (Vishay AS352R035: 700 J recommended, 1400 J to failure).

**Example.** A 2 Ω NTC in a 48 V input of a motor controller that is power-cycled by a contactor: the second inrush after a short off-time blows the fuse.

**How to check.** For NTCs in the role `InrushLimiter`, report when no switch element (relay contact, FET) is in parallel; the energy check against its rating is `RATE-27`.

better_erc (`erc_checks/src/pas/pas_29.rs`) takes the NTC thermistors in series between two rails and reports one when no transistor, relay, switch or IC has a pin on both of its nets. Any such part counts as the bypass, except an IC that only measures there (a current monitor); a diode, a TVS or an LED across the thermistor is no bypass. Whether it is switched on in time is not judged. A limiter with a bypass on a supply that restarts within the cooling time is not found.

**Fix.** A bypass relay or FET that shorts the NTC after start-up, or an active inrush limiter.

**References.** V-ICL.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-29` reports on it.

### `pas-29_inrush_bypass`

<div class="berc-sheet" markdown>
![The test schematic pas-29_inrush_bypass](../../assets/schematics/pas-29_inrush_bypass.svg#only-light){ width="2837" }
![The test schematic pas-29_inrush_bypass](../../assets/schematics/pas-29_inrush_bypass-dark.svg#only-dark){ width="2837" }
</div>

```text
  suggestion PAS-29 #8ha    TH1 (5 Ω) limits the inrush current from +48V to +48V_A and nothing bridges it afterwards: it stays hot while the supply runs, and still hot it does not limit the next inrush when the supply comes back soon (estimate)
                            part TH1
                            related: net +48V, net +48V_A
                            role = inrush limiter (assumed passive role: inrush limiter)
                            fix: a relay contact or a transistor across it that closes once the supply is up, or an active inrush limiter
                            input in1:aacc2ca18189cd6c
  suggestion PAS-29 #nb6    TH4 (5 Ω) limits the inrush current from +48V to +48V_D and nothing bridges it afterwards: it stays hot while the supply runs, and still hot it does not limit the next inrush when the supply comes back soon (estimate)
                            part TH4
                            related: net +48V, net +48V_D
                            role = inrush limiter (assumed passive role: inrush limiter)
                            fix: a relay contact or a transistor across it that closes once the supply is up, or an active inrush limiter
                            input in1:aacc2ca18189cd6c
  suggestion PAS-29 #1cf    TH5 (5 Ω) limits the inrush current from +48V to +48V_E and nothing bridges it afterwards: it stays hot while the supply runs, and still hot it does not limit the next inrush when the supply comes back soon (estimate)
                            part TH5
                            related: net +48V, net +48V_E
                            role = inrush limiter (assumed passive role: inrush limiter)
                            fix: a relay contact or a transistor across it that closes once the supply is up, or an active inrush limiter
                            input in1:aacc2ca18189cd6c
  suggestion PAS-29 #4pa    TH6 (5 Ω) limits the inrush current from +48V to +48V_F and nothing bridges it afterwards: it stays hot while the supply runs, and still hot it does not limit the next inrush when the supply comes back soon (estimate)
                            part TH6
                            related: net +48V, net +48V_F
                            role = inrush limiter (assumed passive role: inrush limiter)
                            fix: a relay contact or a transistor across it that closes once the supply is up, or an active inrush limiter
                            input in1:aacc2ca18189cd6c
```

<!-- berc:generated-end -->

# `LEAK-5` Indicator LED permanently on a battery rail

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, CFG-2 |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** The battery rails (batteries' positive terminals, rails named `VBAT` or `+BATT`, and rails they feed through parts that always conduct), LEDs and resistors.

**What it catches.** An LED with its resistor between a battery-powered rail and ground, with no switch or GPIO in the path: a power-on indicator that is on whenever the battery is.

**Why it matters.** An indicator is typically 1-5 mA, three orders of magnitude above a sleep budget. Bench boards need it; battery products lose days or weeks of standby to it. A GPIO-driven LED that blinks briefly gives the same information for a fraction of the charge.

**Example.** A green LED with 1 kΩ on a Li-ion `VBAT` (3.7 V, Vf 2.1 V): 1.6 mA, 38 mAh a day, a 1000 mAh cell empty in under four weeks with the device "off".

**How to check.** Start from the battery rails: the net of a battery's positive terminal, a rail whose name says battery (`NET-5`), and the rails these reach through a fuse, ferrite, inductor, net tie, forward diode or a resistor up to 100 Ω. A MOSFET that nothing can turn off, such as one against reverse polarity, passes the battery on too. A rail behind a switched transistor, a switch, a jumper or a regulator does not count, nor does one named as switched (`VBAT_SW`, `VBAT_OUT`). From each, follow fitted LEDs and resistors in series, at most `max_chain` (4, a chosen value), to a ground. The path counts when its LEDs point forward and nothing on the nets between could switch it: an IC pin, a transistor or a resistor to another signal keeps the check quiet. The current is stated as an upper limit when the rail's voltage is known, from its name or the project file (`CFG-2`).

**Fix.** Drive it from a GPIO, put it after the power switch, or use a jumper or DNP so only bench units have it.

**References.** Wikipedia, LED circuit "Series resistor"; catalogue `DRV-17`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LEAK-5"]`, or for one run with `--set LEAK-5.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LEAK-5.max_chain` | 4 | the most LEDs and resistors in series followed from a battery rail to a ground |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LEAK-5` reports on it.

### `leak-5_battery_leds`

<div class="berc-sheet" markdown>
![The test schematic leak-5_battery_leds](../../assets/schematics/leak-5_battery_leds.svg#only-light){ width="2901" }
![The test schematic leak-5_battery_leds](../../assets/schematics/leak-5_battery_leds-dark.svg#only-dark){ width="2901" }
</div>

```text
  suggestion LEAK-5 #aav    D1 between +BATT and GND with no switch or IO pin in the path: on as long as the battery is, at most 3.7 mA
                            net +BATT, part D1
                            related: net GND, part R1
                            rail voltage = 3.7 V (project leak-5_battery_leds.berc.toml nets."+BATT".voltage)
                            current, at most = 3.7 mA (derived rail voltage / series resistance, the LED's forward voltage left out)
                            fix: drive it from an IO pin, put it after the power switch, or fit it on bench units only (a jumper, DNP)
  suggestion LEAK-5 #faj    D10 between /VPROT and GND with no switch or IO pin in the path: on as long as the battery is
                            net /VPROT, part D10
                            related: net GND, part Q10, part R20
                            fix: drive it from an IO pin, put it after the power switch, or fit it on bench units only (a jumper, DNP)
  suggestion LEAK-5 #w2k    D2 between /VSYS and GND with no switch or IO pin in the path: on as long as the battery is
                            net /VSYS, part D2
                            related: net GND, part F1, part R2
                            fix: drive it from an IO pin, put it after the power switch, or fit it on bench units only (a jumper, DNP)
```

<!-- berc:generated-end -->

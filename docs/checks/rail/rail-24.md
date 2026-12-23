# `RAIL-24` Regulator EN pin floating on a part without an internal pull

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-9 |

**Data it needs:** graph, part classes, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The enable and shutdown pins of regulators and load switches whose part data says that the pin must not be left open and gives no internal pull: whether a rail, a ground, a resistor, a driving pin or a connector sets the level, and whether the only drivers are high-impedance from power-up until firmware sets them.

**What it catches.** A regulator or load switch EN pin on a single-pin net, driven only by a GPIO that is high-impedance at reset with no external pull, or only pulled low by a transistor or an open-drain output, on a part without a documented internal pull.

**What it leaves out.** A part without data on its open enable: many regulators have an internal pull, so an open pin alone proves nothing. A driver whose state at reset is not in the part data is taken to hold the pin. A button that pulls the pin low is `IO-8`'s, a power-good output `RAIL-14`'s and an interrupt output `IO-15`'s.

**Why it matters.** A floating CMOS EN picks up whatever couples into it: the regulator starts on some boards, not on others, or turns on when a finger comes near. Driven by a GPIO that is an input at reset, the rail's state during boot is undefined.

**Example.** The RT5760: "Do not leave this pin floating". The AOZ1375DI: "The EN pin must be driven to a logic high or logic low state to guarantee operation". An AOZ1375DI that switches VBUS, with EN on a GPIO and a 10 kΩ pull-down, does it right: VBUS is off at reset.

**How to check.** EN pins (`NET-7`) with nothing on the net that sets a level, or with only a tristate-at-reset driver and no resistor to a rail or ground (`NET-9`), on parts whose data forbids an open pin and gives no internal pull.

**Fix.** Tie EN to its rail (within `RAIL-15`), or a pull to the state wanted at reset.

**References.** RT5760 pin description (EN); AOZ1375DI Detailed Description, "Enable".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-24` reports on it.

### `rail-24_open_enables`

<div class="berc-sheet" markdown>
![The test schematic rail-24_open_enables](../../assets/schematics/rail-24_open_enables.svg#only-light){ width="2610" }
![The test schematic rail-24_open_enables](../../assets/schematics/rail-24_open_enables-dark.svg#only-dark){ width="2610" }
</div>

```text
  error      RAIL-24 #3wv   U1.3 (EN) of RT5760A is open and has no internal pull: the part may start or not
                            pin U1.3
                            open pin = not allowed (DS5760-04 p. 9 and 10, open pin p. 3) (partdb builtin:richtek/rt5760.toml RT5760)
                            fix: a pull to the state the rail needs at reset, or a tie to the input supply if the pin allows its voltage
                            input in1:7801686c82f1cd0a
  error      RAIL-24 #c4j   U2.3 (EN) of RT5760A is open and has no internal pull: the part may start or not
                            pin U2.3
                            open pin = not allowed (DS5760-04 p. 9 and 10, open pin p. 3) (partdb builtin:richtek/rt5760.toml RT5760)
                            fix: a pull to the state the rail needs at reset, or a tie to the input supply if the pin allows its voltage
                            input in1:7801686c82f1cd0a
  error      RAIL-24 #8fp   U9.3 (EN) of RT5760A floats whenever Q9.3 (D) does not pull it low: neither the part nor the board has a pull on it
                            pin U9.3
                            related: pin Q9.3
                            open pin = not allowed (DS5760-04 p. 9 and 10, open pin p. 3) (partdb builtin:richtek/rt5760.toml RT5760)
                            fix: a pull to the state the rail needs at reset, or a tie to the input supply if the pin allows its voltage
                            input in1:7801686c82f1cd0a
```

<!-- berc:generated-end -->

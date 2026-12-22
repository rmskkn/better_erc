# `CLK-13` Oscillator or clock buffer output-enable / standby pin floating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The enable, output-enable and standby pins of oscillators and clock buffers, whether the part database says that they must not be left open (`when_open`), and what is on their nets.

**What it catches.** The OE, ~ST or EN pin of a crystal oscillator or clock buffer left unconnected where the part needs it driven or pulled.

**Why it matters.** Many oscillators share pin 1 between output-enable, standby and no-connect, chosen by the ordering code. The SiT8008 in OE or standby mode asks for a pull-up of 10 kΩ or less if the pin is not driven; only the NC variant may float (SiT8008 Table 2). A floating OE gives a clock that stops at random or never starts.

**Example.** A SiT8008 ordered as the standby variant on a footprint that left pin 1 open (drawn for an NC-pin oscillator): the clock sleeps on some boards.

**How to check.** A pin that the part database marks `when_open = "forbidden"`, with no net, or on a net that reaches no rail, ground or part able to set a level: only capacitors, test points, other inputs, and resistors that lead nowhere. A pull resistor that is not fitted does not count. The database entry is chosen by the part number, so the variant without a function on the pin is not reported. Many oscillators hold the pin themselves, so a part without the statement is not reported either.

**Fix.** Tie or pull to the enabling level, or order the NC variant.

**References.** SiT8008 Table 2; Johnson & Graham chapter 12.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-13` reports on it.

### `clk-13_oscillator_enable`

<div class="berc-sheet" markdown>
![The test schematic clk-13_oscillator_enable](../../assets/schematics/clk-13_oscillator_enable.svg#only-light){ width="2346" }
![The test schematic clk-13_oscillator_enable](../../assets/schematics/clk-13_oscillator_enable-dark.svg#only-dark){ width="2346" }
</div>

```text
  error      CLK-13 #nqk    X1.1 (OE) floats: nothing drives, pulls or ties it, and the datasheet does not allow it open; the clock may stop at random or never start
                            part X1, pin X1.1
                            open pin = forbidden (SiT8008B input characteristics p. 2, table 2 note 1 p. 2) (partdb builtin:sitime/sit8008b.toml SiT8008B)
                            fix: tie or pull the pin to its enabling level, or order the variant whose pin has no function
  error      CLK-13 #eg2    X2.1 (~{ST}) floats: nothing drives, pulls or ties it, and the datasheet does not allow it open; the clock may stop at random or never start
                            part X2, pin X2.1
                            open pin = forbidden (SiT8008B input characteristics p. 2, table 2 note 1 p. 2) (partdb builtin:sitime/sit8008b.toml SiT8008B)
                            fix: tie or pull the pin to its enabling level, or order the variant whose pin has no function
  error      CLK-13 #np6    X7.1 (OE) floats: nothing drives, pulls or ties it, and the datasheet does not allow it open; the clock may stop at random or never start
                            part X7, pin X7.1
                            open pin = forbidden (SiT8008B input characteristics p. 2, table 2 note 1 p. 2) (partdb builtin:sitime/sit8008b.toml SiT8008B)
                            fix: tie or pull the pin to its enabling level, or order the variant whose pin has no function
```

<!-- berc:generated-end -->

# `RATE-24` LED reverse voltage exceeded

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, CFG-5 |

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The rails that reach an LED's cathode and anode with every transistor off, and the LED's reverse voltage rating from the part database.

**What it catches.** An LED that can see more reverse voltage than its rating: across an AC signal, on a supply that can be reversed, or with its cathode pulled up to a rail far above the one that feeds it.

**Why it matters.** LEDs have a reverse voltage rating of about 5 V and are not meant to block; above it they leak and degrade, and on a reversed 12 V or 24 V supply they fail. Indicators on connector power pins (a "power OK" LED on an input that can be connected backwards) are the usual case.

**Example.** A power indicator, an APT1608SGC (reverse voltage 5 V maximum) with a 2.2 kΩ resistor, across a 24 V input that is not reverse-protected: wired backwards, the LED sees almost the full 24 V in reverse.

**How to check.** The reverse voltage is the highest voltage at the cathode less the lowest one at the anode. A pull-up to a higher rail at the cathode counts, and so does a net that the project file gives a negative voltage. For an AC signal or an input that can be connected backwards, state the range in the project file, such as `voltage = { min = -24, max = 24 }`.

The check says nothing about an LED with a diode or another LED antiparallel to it, an LED in series with another diode, an LED between two ends of the same rail, or an LED without a reverse voltage rating in the part database.

**Fix.** A diode in series or anti-parallel with the LED, reverse protection on the input, or a bicolour/anti-parallel LED pair for AC indication.

**References.** Kingbright APT1608SGC datasheet, absolute maximum ratings (reverse voltage 5 V) ([kingbrightusa.com](https://www.kingbrightusa.com/images/catalog/SPEC/APT1608SGC.pdf)); Wikipedia, Light-emitting diode "Electrical polarity".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-24` reports on it.

### `rate-24_led_reverse_voltage`

<div class="berc-sheet" markdown>
![The test schematic rate-24_led_reverse_voltage](../../assets/schematics/rate-24_led_reverse_voltage.svg#only-light){ width="2668" }
![The test schematic rate-24_led_reverse_voltage](../../assets/schematics/rate-24_led_reverse_voltage-dark.svg#only-dark){ width="2668" }
</div>

```text
  warning    RATE-24 #8xn   D1 (150060RS75000) sees up to 12 V in reverse, with its cathode at GND and its anode at /AC_IN, above its reverse voltage rating of 5 V
                            part D1
                            related: net /AC_IN, net GND
                            /AC_IN voltage = -12 V (project rate-24_led_reverse_voltage.berc.toml nets."/AC_IN".voltage)
                            reverse voltage rating = 5 V (150060RS75000 absolute maximum ratings p. 1) (partdb builtin:wurth/wl-smcw-red-green.toml 150060RS75000)
                            fix: a diode antiparallel to the LED, or one in series that blocks the reverse voltage
                            input in1:0958941a7b87d4a2
  warning    RATE-24 #79k   D3 (150060RS75000) sees up to 20.7 V in reverse, with its cathode at +24V and its anode at +3V3, above its reverse voltage rating of 5 V
                            part D3
                            related: net +3V3, net +24V
                            +24V voltage = 24 V (derived voltage from the net name)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            reverse voltage rating = 5 V (150060RS75000 absolute maximum ratings p. 1) (partdb builtin:wurth/wl-smcw-red-green.toml 150060RS75000)
                            fix: a diode antiparallel to the LED, or one in series that blocks the reverse voltage
                            input in1:6dd23f0986a05deb
```

<!-- berc:generated-end -->

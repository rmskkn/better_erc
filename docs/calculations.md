# Calculations

A schematic shows two resistors, but the question is usually a different one: what voltage does the microcontroller see, and how far can it be off? better_erc finds such circuits in a design by itself and works out their figures. Each figure comes with its tolerance and with the source of every value it was computed from.

A **calculation** covers one kind of circuit, such as voltage dividers. Each circuit that it finds is an **entry**: a title, the parts and nets it is about, and its figures.

## Calculations on the command line

`berc calc` shows the figures of a design. The design is the current directory unless you name one:

```sh
berc calc hw/board --only divider
```

```text
Power state: everything on

Voltage dividers

  /VBUS_SENSE from +5V
    Tap voltage                 3.333 V   3.22 V to 3.443 V
    Top voltage                 5 V
    Ratio                       0.6667    0.6441 to 0.6885
```

These options choose what you see:

| Option | What it does |
|---|---|
| `--list` | lists the calculations with their inputs, without reading a design |
| `--only NAME` | shows one calculation; repeat it for more |
| `--part R12` | shows only the circuits with this part |
| `--net VBUS_SENSE` | shows only the circuits with this net |
| `--all` | shows the entries without a known figure too, instead of only their number and what they lack |
| `--state NAME` | takes the voltages of a power state from the [project file](project-file.md) |
| `--variant NAME` | counts the parts that this variant fits |
| `--set KEY=VALUE` | gives an input to the one calculation in `--only` |
| `--format text`, `json`, or `md` | selects text for the terminal, JSON for a program, or Markdown for a design document |

An input replaces a value that the design would give. For example, this command shows the dividers with 5.25 V on top:

```sh
berc calc --only divider --set top=5.25
```

## Calculations in the app

The Calculations page (Ctrl+9) has the same figures. The list on the left groups the entries by calculation. A click on an entry shows it on the right and selects its parts and nets in every other view. The names on the right work in the same way, one part or net at a time.

A click on the title of a calculation shows its inputs. Type a value and press Enter. An input that takes a net or a part can also use the one that is selected in another view. The figures hold in the power state chosen in the top bar.

## How to read a figure

The first number is the nominal value: every part has exactly the value that is written on it. The two numbers after it are the lowest and the highest values when every part is somewhere within its tolerance. A figure without them has no tolerance.

Each entry ends with the values it rests on. A resistance usually comes from the schematic, and a tolerance comes from a field of the symbol, the order code, or the [part facts](parts.md). When no source states the tolerance of a resistor, better_erc assumes 5 % and says so. State the tolerance in the schematic to get narrower ends.

A figure that better_erc cannot work out is `unknown`, and the reason stands beside it. The reason names the missing value and where you can state it. An unknown figure is never shown as zero.

## Entries without a known figure

Some circuits lack so much data that better_erc cannot work out any figure for them. These entries come last and are folded into one group for each calculation, so that they do not hide the entries that have results. The group shows how many entries it holds and which data most of them lack:

```text
  3 entries without a known figure (--all shows them)
    Missing most often, in 3 of 3: No source gives the voltage of +BATT: the project file can state it as `voltage` of the net.
```

State the missing data where the line says, and the entries move up to the others. To see the entries themselves, use `--all` on the command line, or click the group on the Calculations page. The options `--part` and `--net` and the filter of the page also show them.

The JSON output always has every entry. Its field `has_known` is `false` for an entry without a known figure, and the field `missing` of a calculation has the line about the missing data.

## Voltage dividers

A voltage divider is a chain of resistors from a net down to the ground, with an integrated circuit that reads a net between them. That net is the **tap**, and the net at the upper end is the **top**. The entry `/VBUS_SENSE from +5V` is the divider that makes `/VBUS_SENSE` out of `+5V`.

| Figure | What it means |
|---|---|
| Tap voltage | the voltage on the tap without a load |
| Top voltage | the voltage that the divider divides |
| Ratio | the tap voltage as a share of the top voltage |
| Coefficient | the factor from the tap voltage back to the top voltage, for firmware that measures the tap |
| Source impedance | the resistance that the pin on the tap sees: both sides of the divider in parallel |
| Divider current | the current that the divider takes from the top |
| Shift by leakage | how far the leakage current of the pins on the tap can move the tap voltage |
| Highest voltage, resistors | the highest top voltage at which every resistor stays within its working voltage and its power |
| Highest voltage, pins | the highest top voltage at which every pin on the tap stays within its limit |

The two highest voltages take the tolerances at their worst. They matter most on high-voltage inputs, where one resistor of a chain can exceed its working voltage long before it gets warm. A table lists each resistor with its voltage, its power, and the top voltage that it allows.

The input `top` sets the voltage of the top. Use it when the design states no voltage for that net, or to see the divider at another voltage.

## Filters

A filter passes some frequencies and weakens the others. better_erc finds resistors, capacitors, inductors, and ferrite beads between one source and the pins that read the result. The entry `/ADC from /SENSE` is the filter that makes `/ADC` out of `/SENSE`. These circuits count:

- RC and LC filters in a signal, with one stage or several
- voltage dividers with a capacitor
- filters in front of a differential input, such as the one of a current-sense amplifier
- a resistor, an inductor, or a bead in front of a supply, with the capacitors behind it

A pull-up with a capacitor to ground gives no entry, because no signal passes it. The same holds for the feedback of an amplifier, the inductor of a converter, and the matching network of an antenna.

A note replaces the entry in two cases: when the pins at both ends may drive the filter, and when its parts cancel out, as in a balanced divider.

| Figure | What it means |
|---|---|
| Corner | the frequency at which 70.7 % of the voltage is left, 3 dB less than in the pass band. A band-pass and a band-stop have a lower and an upper corner |
| Type | which frequencies pass: low-pass, high-pass, band-pass, band-stop, or a step between two gains |
| Notch | the frequency that a band-stop weakens the most |
| Pass-band gain | how much of the voltage is left where the filter passes it, in decibels |
| Time constant | the time in which the output gets 63 % of the way to a new level, for a low-pass with one capacitor |
| Rise time | the time from 10 % to 90 % of a step, for the same filters |
| Resonance | the frequency at which an inductor and a capacitor swing against each other |
| Characteristic impedance | the impedance of both at the resonance |
| Peak | how much stronger than in the pass band the signal gets at the resonance |
| Gain at the given frequency | the gain at the frequency of the input `at` |

Two curves show the gain and the phase over frequency. A table lists the parts with their values.

The peak depends on what damps the filter. It is `unknown` when no source states the DC resistance of the inductor and nothing else damps it. A bead usually states only its impedance at 100 MHz. better_erc then estimates the inductance from it and says so.

The filter counts with a source of 0 Ω and without a load. These inputs change that:

| Input | What it sets |
|---|---|
| `source` | the output resistance of what drives the filter |
| `load` | the resistance that the filter drives |
| `at` | a frequency to work out the gain at, such as that of a PWM output |

## Op-amps

An **op-amp stage** is an op-amp with the resistors and capacitors around its inputs. They set its **mode**: follower, non-inverting, inverting, summing or difference amplifier, integrator, differentiator, or transimpedance amplifier, which turns a current into a voltage. The entry `U1, /OUT` is the stage of `U1` that drives `/OUT`.

| Figure | What it means |
|---|---|
| Mode | what the stage does with its input |
| Gain | the change of the output voltage per volt at the input, at 0 Hz; a stage with several inputs has one gain for each |
| Common-mode gain | what a difference amplifier makes of a voltage that both inputs have in common |
| Noise gain | the factor from an error at the op-amp's inputs to the output |
| Largest gain | the gain for the signals that the capacitors let through, when it differs from the gain at 0 Hz |
| Lower corner, Upper corner | the frequencies where the capacitors make the gain 3 dB lower than its largest value |
| Unity-gain frequency | where an integrator or a differentiator has a gain of 1 |
| Bandwidth | the upper 3 dB frequency by the op-amp and the capacitors together |
| Output offset | how far the offset voltage of the op-amp can move the output |
| Shift by input current | how far the current of the input pins can move the output |
| Lowest output, Highest output | the range that the output reaches between its supplies |
| Lowest voltage at the inputs, Highest voltage at the inputs | the range in which the op-amp's input pins work |
| Rail-to-rail output, Rail-to-rail input | whether these ranges extend to both supplies, for the output to within 0.1 V |
| Output voltage | the output without a signal |
| Lowest input, Highest input | how far the input may go before the output or the op-amp's inputs leave their range |

The gain comes from the whole network around the op-amp. A feedback of several resistors, a filter, or a load behind a resistor at the output therefore needs no setting. A table lists each net that feeds the stage with its gain and its voltage. One curve shows the output over the input, and another shows the gain over the frequency.

An op-amp without feedback, with more positive than negative feedback, or with a transistor in its loop gets no entry. A note names it and gives the reason. An unused channel gets a note too.

The ranges come from the part files: `in_footroom`, `in_headroom`, `out_footroom`, and `out_headroom`. The part files cannot state the offset voltage and the gain-bandwidth product, so take these from the datasheet. The input `offset` sets the offset voltage, and `gbw` sets the gain-bandwidth product. The input `bias` sets the current of an input pin and replaces the leakage current in the part data. The input `capacitance` sets the capacitance at the inverting input of a transimpedance amplifier: that of the photodiode and of the op-amp's input. Without it, the bandwidth of such a stage is unknown. These four apply to every op-amp shown, so name one with the input `part`.

## Current shunts

A shunt is a resistor below 1 Ω, or several in parallel, that something measures a current across: a current-sense amplifier or monitor, an op-amp with its resistors (non-inverting, inverting or as a difference amplifier), or an ADC input directly. Sense lines may go through filter resistors, and a four-terminal `Device:R_Shunt` is read by its sense pins. Each amplifier or ADC input on a shunt has an entry of its own. A small resistor in series with a load that nothing reads has an entry with its voltage and power only. A resistor in series with a capacitor, a 0 Ω link and a joint of two grounds are no shunts.

| Figure | Meaning |
| --- | --- |
| Current | The current that the other figures are for |
| Shunt voltage | The voltage across the shunt at that current |
| Power | The heat in all resistors of the shunt together |
| Resistance | The shunt, with parallel resistors as one |
| Highest current, resistors | Where the first resistor reaches its rated power |
| Gain | How much the output moves for each volt across the shunt |
| Output at the current | What the amplifier would give, also where it cannot get there |
| Output without current | The zero: 0 V, or what the reference pins set |
| Measured range | From the current at the lowest output that is read to the one at the highest |
| Highest measured current | Where the output reaches the end of what is read |
| Range used | The current as a share of the highest measured current |
| Current per ADC step | The smallest change that the ADC can tell apart |

A table lists the share of each resistor, and a curve shows the output over the current. The output ends at the supply of the amplifier less its headroom, or at the reference of the ADC when that is lower. Offset, bias current and the effect of filter resistors on the gain of a sense amplifier are left out.

| Input | Without it |
| --- | --- |
| `current` | `current` of the net at the shunt in the project file |
| `gain` | The part data of the sense amplifier, or the resistors around the op-amp |
| `full_scale` | The supply of the amplifier and the reference of the ADC |
| `bits` | The current per ADC step is unknown |

The rated power needs an MPN with data or a `Power` field. The gain and `out_headroom` of an amplifier come from the part database or a part file.

## Zeners across dividers

A zener diode or a TVS diode often protects the pin on the tap of a divider. It also changes the reading: below its zener voltage it leaks, and the leakage pulls the tap down. The higher the resistances of the divider, the larger the shift. The entry `D1 across /VBUS_SENSE` is the diode `D1` from the tap to the ground. A diode behind a series resistor at the pin counts too. A diode on the divider of a feedback pin has no entry: there the regulator holds the voltage of the tap, and the leakage raises its output instead.

| Figure | What it means |
|---|---|
| Shift | how far the diode moves the voltage that the pin reads; a negative shift is a reading that is too low |
| Shift in percent | the shift as a share of the voltage without the diode |
| Voltage without the diode | the voltage that the divider alone gives |
| Voltage with the diode | the voltage that is left with the current of the diode |
| Diode current | the current that the diode takes from the divider |
| Source impedance | the resistance that feeds the diode |
| Top voltage | the voltage that the divider divides |
| Zener voltage | the voltage of the diode at its test current |
| Highest top voltage, leakage only | the highest top voltage at which the diode stays below the voltage of its stated leakage |
| Top voltage at the zener voltage | the top voltage at which the diode holds the pin at the zener voltage |

Two curves show the shift and the voltage at the pin over the top voltage. Between the two points that a datasheet states, the leakage and the zener voltage, the current of the diode is a model: a straight line on a logarithmic axis.

A datasheet states the leakage as a limit. The shift is that of a diode at this limit, and most diodes shift the reading less.

The shift needs the leakage from the datasheet of the diode, which no part data states yet. Without it the shift is unknown, and the curves show an ideal diode:

```sh
berc calc --only zener --set part=D1 --set leakage=1u --set leakage_volts=2
```

| Input | What it sets |
|---|---|
| `part` | shows only this diode |
| `top` | the voltage on top of the divider |
| `zener` | the zener voltage, or the breakdown voltage of a TVS |
| `test_current` | the current at which the datasheet states the zener voltage; 5 mA is assumed for a zener and 1 mA for a TVS |
| `leakage` | the reverse leakage current |
| `leakage_volts` | the voltage at which the datasheet states the leakage; for a TVS, the standoff voltage of the part data counts without it |

## Revision resistors

Two resistors on an ADC input can tell the firmware which revision of the board it runs on. One resistor stays the same, and the other has another value on each revision. better_erc finds these dividers by the name of the net between the resistors, such as `BOARD_ID`, `HW_REV`, or `RID_REV`. A net such as `REV_DET` is not taken, because `REV` there means a reverse polarity. The input `net` takes one with another name.

| Figure | What it means |
|---|---|
| Revision | the revision whose window in the table has the voltage of this board |
| Voltage | the voltage that the ADC reads |
| Share of the top voltage | the voltage as a share of the voltage on top, which does not change with the supply |
| ADC code | the result of an ideal ADC whose reference is the voltage on top |
| Top voltage | the voltage on top; when a pin switches the resistors on, the supply of that pin counts |
| Source impedance | the resistance that the ADC sees |
| Smallest margin | how far the voltages of the table stay from the ends of their windows at the worst tolerances |

The table lists a resistor for each revision with its voltage, its ADC codes, and its margin. It divides the range of the ADC into equal windows and puts each revision in the middle of one. The table is a proposal: it holds only when the firmware uses the same windows. If a board already has its own windows, trust the voltage and the ADC code, not the name of the revision. With more revisions than the ADC has codes, some windows stay without a code, and the entry says so.

When the value of a resistor is left open in the schematic, the revision is unknown, and the table still shows the values to choose from.

| Input | What it sets |
|---|---|
| `net` | the net between the two resistors |
| `revisions` | how many revisions there are, 8 without it |
| `names` | `alpha` for A, B, C or `numeric` for 1, 2, 3 |
| `varies` | which resistor changes: `bottom`, `top`, or `auto`, which takes the one without a value and otherwise the lower one |
| `series` | the series of the resistors: `e12`, `e24`, or `e96` |
| `tolerance` | the tolerance of the resistors in the table, 1 % without it |
| `bits` | the resolution of the ADC, 12 bits without it |
| `top` | the voltage on top of the resistors |

## DC-DC converters

A switching converter stores energy in an inductor and passes it on, many thousand times a second. A **step-down** converter makes a lower voltage, a **step-up** converter a higher one. The net between its switch and the inductor is the **switching node**. The entry `+3V3 from +12V by U1` is the converter around `U1` that makes `+3V3` out of `+12V`.

The calculation finds converters with the switches inside, and controllers that drive MOSFETs outside. It leaves out converters that step the voltage both up and down, ones that make a negative voltage, ones with two inductors or a transformer, and modules with the inductor inside. A note names each converter left out and why.

| Figure | What it means |
|---|---|
| Duty cycle | the share of each period that the main switch is on |
| Inductance for the usual ripple | the inductance that gives the ripple that the datasheet recommends, else 30 % of the inductor current |
| Ripple current | how far the inductor current rises and falls in each period |
| Peak inductor current | the highest current in the inductor and the switch |
| Saturation margin | how far the saturation current of the inductor is above that peak; below zero it saturates |
| Current limit | the current at which the converter turns its own switch off |
| Inductor copper loss, core loss | the heat in the winding and in the core of the inductor |
| Output ripple | the ripple of the output voltage from the capacitance alone |
| Output ripple by resistance | what the series resistance of the output capacitors adds at most |
| Input ripple | the ripple of the input voltage when the input capacitors carry the whole ripple current |
| Input and output capacitor current | the RMS current that heats the capacitors |
| Diode loss | the heat in the diode that carries the current while the switch is off |
| MOSFET losses | the heat in all MOSFETs outside the converter together |

A table lists each capacitor with the capacitance left under its DC voltage and the ripple current that it carries. Compare that current with the rated ripple current beside it. A second table lists the losses of each MOSFET outside the converter: in its on-resistance, in switching, in its gate and in its body diode. It leaves out the reverse recovery of the body diode and the charge of the output capacitance, so the real loss is higher.

The formulas are for a converter without losses whose inductor current does not stop. A note says when the ripple is so large that the current would stop.

The inputs `input`, `output`, `current` and `frequency` set the working point. Use `current` when the project file states no current for the output. Without either, a step-down converter is computed at the largest current that it is rated for, and a note says so. The input `converter` picks one converter; the other inputs hold for every converter that is shown.

The inputs `gate`, `edge`, `dead` and `hot` are for MOSFETs outside the converter. `gate` is the gate drive voltage. `edge` is how long voltage and current overlap at each switching, and `dead` how long both MOSFETs are off. No part data state these two times, so the total loss is unknown until you give them, in seconds: `edge=20e-9`. `hot` is how many times higher the on-resistance is in a warm MOSFET; without it, 1.5 is assumed.

## Decoupling

A decoupling capacitor sits between a supply net (a **rail**) and its ground. It supplies the short current peaks of the parts on that rail. A ceramic capacitor loses capacitance when a DC voltage is across it, so a rail often has much less capacitance than the values in the schematic add up to. The entry `+3V3` has all capacitors between `+3V3` and its ground.

| Figure | What it means |
|---|---|
| Capacitance at the rail voltage | what is left of the capacitance when the rail has its voltage |
| Capacitance | the values of all capacitors added up, without a loss |
| At most at the rail voltage | the most that can be left: every capacitor without a bias curve counts in full |
| Share left | the capacitance at the rail voltage as a share of the values added up |
| Rail voltage | the DC voltage across the capacitors |

A **bias curve** shows how much capacitance is left at each voltage. better_erc takes it from the [part data](part-database.md). When a capacitor has several order codes, the one that keeps the least counts.

A ceramic capacitor without a curve is assumed to lose 50 % at its rated voltage, and less in proportion below it. This is an estimate, and a large value in a small case can lose much more. State the rated voltage in a `Voltage` field: without it, the loss of a ceramic capacitor of 1 µF or more is unknown. Class 1 ceramic (C0G), film, and electrolytic capacitors keep their value.

Nets that a 0 Ω resistor, a closed jumper, or a net tie joins are one rail. A ferrite bead or an inductor separates two rails, and each has its own entry. A capacitor to another ground, such as the chassis, does not count, and a note names it. Another note names each rail that supplies a part but has no capacitor.

The input `bias_loss` sets the loss at the rated voltage in percent, for the capacitors without a bias curve:

```sh
berc calc --only decoupling --set bias_loss=80
```

## Rails that fall

The voltage of a supply does not always stay where it should. A battery empties, and a long cable loses voltage under load. This calculation shows what stops first while a supply falls. The entry `+BATT as it falls` covers `+BATT`, the nets that follow it through switches and diodes, and the rails that its converters make.

Each part behind the supply has a **limit**, which is the voltage at which it leaves the range it works in. A microcontroller has a lowest supply voltage. A linear regulator no longer holds its output when its input comes closer to the output than its **dropout**, the voltage that it needs for itself. The calculation carries each limit back to the supply. A microcontroller that needs 2.7 V behind a regulator with a dropout of 0.2 V needs 2.9 V at the battery.

| Figure | What it means |
|---|---|
| First known limit | the highest voltage of the supply at which a part leaves its range |
| First to stop | the part that reaches its limit first, and what happens to it |
| Supply voltage | the voltage of the supply on this board |
| Falls to | the lowest voltage of the supply that the entry looks at |
| Headroom | how far that voltage stays above the first known limit |

The table "What stops first" lists every limit in the order in which the parts stop. A part without a known limit is at the end with the reason, and a note names it, because it may stop earlier than the others. The table "Rails behind it" and the curve show the voltage of each rail as the supply falls.

A boost converter holds its output until it turns off, so the parts behind it have no limit of their own. The highest duty cycle of a buck converter counts as 100 % when its part data states none, and the figure names that assumption.

The input `rail` picks one supply by any of its nets. The input `low` sets the voltage that the supply falls to. Without it, the lowest voltage of the rail counts.

## Consumption

This calculation adds up the current that each supply gives in the chosen power state. The entry `+3V3 current` lists the consumers on `+3V3`: resistors down to a ground or a lower supply, LEDs, converters with the load on their output, and integrated circuits.

The part data does not state what an integrated circuit draws, so that current is unknown at first. The total then says which parts are missing, and the counted current is the least that the supply gives. To close the gap, state the `current` of the net in the project file. It counts in place of the parts on that net and behind it.

| Figure | What it means |
|---|---|
| Counted current | the sum of the currents that are known |
| Total current | the current of everything on the supply and behind it; unknown while one part is |
| Counted power | the voltage of the supply times the counted current |
| Stated current | the current that the project file states for the net |
| Switched loads | what LEDs and pull-ups add while a pin or switch turns all of them on |

A linear regulator takes the current of its load from its input. A switching converter takes the power of its load, divided by its efficiency.

The input `efficiency` sets that efficiency for all switching converters. Without it, 85 % is assumed. The input `ic` gives one supply current to count for each integrated circuit and each converter, for example 1 mA for a first estimate.

## Resistance between nets

The resistance between two nets is what an ohmmeter shows between them on a board without its integrated circuits. It passes resistors, inductors, ferrite beads, fuses, switches, jumpers and MOSFETs. Every way that conducts counts, not only the shortest. The entry `+12V to /MOTOR` is the resistance from `+12V` to `/MOTOR`.

| Figure | What it means |
|---|---|
| Resistance | the resistance between the two nets with every way that conducts |
| At least | the lowest value it can have, shown when the resistance of a part is not known |
| Lowest way | the sum of the resistances along the one way with the least resistance |
| With every switch off | the resistance that stays when no switch, jumper or MOSFET conducts |

The switches on the lowest way count as on, and so do the MOSFETs that turn on together with them. All others count as off. A note names those that are on. The on-resistance of a MOSFET comes from its part file, for 25 °C and the gate voltage in the note. Where the datasheet gives no lowest value, the low end is 0 Ω; the same holds for the winding of an inductor or a bead. A table lists the parts with their share of the resistance.

A part without a stated resistance makes the figure unknown, unless its value hardly changes the result. Diodes, Zener diodes and bipolar transistors have no fixed resistance: notes name them, and the figures leave them out. The contacts of mated connectors and the copper of the board are not counted. Relays, load switches and potentiometers are not followed. Elements of one resistor array or dual MOSFET in parallel make the figure unknown.

The inputs `from` and `to` name the two nets, and both are needed. The input `contact` sets the resistance of a closed switch or jumper. Without it, 50 mΩ is assumed, from 0 Ω to 100 mΩ.

## Passive parts

This calculation works out what wears out, warms up or drifts in a passive part. It gives one entry for each part and each thing that can go wrong with it:

| Entry | The parts it is for |
|---|---|
| `C1 life` | aluminium electrolytic capacitors: wet, polymer and hybrid |
| `C1 leakage` | capacitors whose maker limits the leakage, and capacitors in a circuit that a small current upsets, such as a soft start |
| `R1 drift` | resistors that set or measure something: dividers, SET pins, shunts and gains |
| `TH1 self-heating` | NTC thermistors that divide a voltage with resistors |
| `R1 charges +48V`, `R1 discharges +12V` | resistors that carry the whole charge of a rail's capacitors at once |
| `R1 snubber` | the resistor of an RC snubber at the switching node of a converter |

To work out one part whatever it does on the board, name it:

```sh
berc calc --only passive --set part=C12
```

| Figure | What it means |
|---|---|
| Life | how long an electrolytic capacitor lasts at the highest ambient temperature, at most 15 years |
| Core temperature | the temperature inside the capacitor: the ambient temperature and the heat of the ripple current |
| Leakage current | the most that the maker allows to flow through the capacitor at its voltage and the highest ambient temperature |
| Drift | how far a resistance can move, up or down, by temperature and age together |
| Resistance over life | the lowest and highest resistance with tolerance, temperature and age at their worst |
| Highest self-heating | how much too warm a thermistor reads, at the ambient temperature where that is worst |
| Pulse energy | the heat in a resistor while the capacitors charge or empty |
| Pulse length | the length of a pulse of constant power with the same energy, to read the maker's pulse curves at |
| Share of the allowed power | the peak power against the maker's curve for a single pulse: above 100 % the pulse can damage the resistor |
| Power | the heat in the resistor of a snubber |

State the ambient temperature and the product life in the [project file](project-file.md). Without an ambient temperature, better_erc assumes -5 °C to 55 °C and says so. The design does not tell the ripple current of a capacitor, so the life counts none until you give it: `--set ripple=0.8`. The true life is shorter. The other inputs are `ambient`, `volts`, `hours` (the hours in a year that the product is on) and `frequency` (of the converter at a snubber).

The rated life, leakage limits, temperature coefficients and pulse curves come from the order code or a part file. A part without them has unknown figures.

## Logic truth tables

A logic circuit is a group of gates, buffers, and inverters in which the output of one drives an input of another. An entry shows what the whole group does, so you do not have to work through each gate by hand. The entry `/Y from /A, /B` is the group that makes `/Y` out of `/A` and `/B`.

A net that something outside the group drives, such as a microcontroller or a connector, is an **input**. A net that a gate drives and that leaves the group is an **output**. Two gates that only share an input are separate circuits.

| Figure | What it means |
|---|---|
| Function of an output | when the output is high, as a formula of the inputs, for example `not (/A and /B)` |
| Inputs | how many nets decide the outputs |
| Gates in series | the most gates that a signal passes from an input to an output; each adds its delay |

The table **Truth table** has a row for each combination of the inputs, with the nets between the gates and the outputs. Circuits with more than six inputs have the formula only. The table **Gates** lists each gate with its function and its nets.

A level is `0`, `1`, or `Z`. The letter `Z` means that nothing drives the net: a tri-state output is disabled, or an open-drain output lets go and the net has no pull-up resistor. An input on a rail or a ground, or with only a pull resistor on it, always has the same level. It has no column, and a note names it.

A level is unknown where the inputs do not decide it. In a latch of two NAND gates, for example, the outputs are known while an input is low, and unknown while both inputs are high, because the latch then keeps its last state.

The function of a gate comes from the type number in the manufacturer part number (MPN), such as `SN74LVC1G08DBVR`. Without an MPN, the value, the symbol, and the description have to agree. When they disagree, the function is unknown and the reason names both. Add the field `MPN` to the symbol to decide it.

Flip-flops, registers, counters, decoders, and multiplexers have no truth table. A note lists the logic parts that were left out.

This calculation has no inputs of its own to set.

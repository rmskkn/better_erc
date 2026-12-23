# `PAS-38` Inductor DCR current sensing without temperature compensation

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-6, NET-7, NET-23, CFG-5 |

**Missing:** controllers that compensate internally are reported too.

**Data it needs:** graph, part classes, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** A resistor and a capacitor in series across a converter's inductor, the pin that reads the net between them, the thermistors around the controller.

**What it catches.** A converter controller that senses current across the inductor's DC resistance (an RC network across the inductor into CS+ and CS−) without a temperature-compensating NTC network.

**Why it matters.** Copper's resistance rises about 0.4 %/K (a 9 mΩ winding is 11 mΩ at 85 °C). The sensed current and the current limit move by the same factor, and an inductor runs 40 to 80 K above ambient at full load: the limit trips early hot, or the over-current protection is set loose to avoid it. DCR tolerance (often ±10 %) adds to it.

**Example.** A multiphase buck with DCR sensing and no NTC: current balance and the over-current threshold drift with load.

**How to check.** For regulators with an RC across the inductor into current-sense pins, report when no NTC is in the sense network.

better_erc (`erc_checks/src/pas/pas_38.rs`) starts at each switching node: an inductor to the output, and a resistor to a net from which a capacitor goes to the same output, directly or through one resistor. The finding comes when a pin whose function is a current or voltage sense (`CSP`, `ISENSE`, `SNS`) reads that net, directly or through one more resistor. A thermistor on any signal net of the controller keeps the check quiet, and so does a thermistor pin of the controller that is connected. A network that feeds a ripple into the feedback pin is no current sensing. A controller that corrects for the temperature by itself, without a thermistor, is reported too: accept that finding with a waiver.

**Fix.** The NTC network from the controller's datasheet, or a sense resistor.

**References.** LTC3855 data sheet, inductor DCR sensing and NTC compensated DCR sensing (p. 17-19) ([analog.com](https://www.analog.com/media/en/technical-documentation/data-sheets/3855f.pdf)).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-38` reports on it.

### `pas-38_dcr_sensing`

<div class="berc-sheet" markdown>
![The test schematic pas-38_dcr_sensing](../../assets/schematics/pas-38_dcr_sensing.svg#only-light){ width="2831" }
![The test schematic pas-38_dcr_sensing](../../assets/schematics/pas-38_dcr_sensing-dark.svg#only-dark){ width="2831" }
</div>

```text
  warning    PAS-38 #884    U1.5 (CSP) reads the current of L1 across its winding, through C13 and R13, and U1 has no thermistor to correct it: copper gains about 0.4 % of resistance per kelvin, and the current limit falls as much when L1 warms up
                            part L1, part U1
                            related: part C13, part R13, pin U1.5
                            current sensing = C13 and R13 across L1, into U1.5 (CSP) (derived a resistor and a capacitor in series across the inductor, and a sense pin between them)
                            fix: the thermistor network that the controller's datasheet gives for DCR sensing, or a sense resistor in series with the inductor
  warning    PAS-38 #8c3    U5.5 (CSP) reads the current of L5 across its winding, through C53 and R53, and U5 has no thermistor to correct it: copper gains about 0.4 % of resistance per kelvin, and the current limit falls as much when L5 warms up
                            part L5, part U5
                            related: part C53, part R53, pin U5.5
                            current sensing = C53 and R53 across L5, into U5.5 (CSP) (derived a resistor and a capacitor in series across the inductor, and a sense pin between them)
                            fix: the thermistor network that the controller's datasheet gives for DCR sensing, or a sense resistor in series with the inductor
```

<!-- berc:generated-end -->

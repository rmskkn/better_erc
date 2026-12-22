# `ANA-5` Reference or bias input fed from a divider

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, RPT-6 |

<!-- berc:facts-end -->

**Looks at.** REF/VBIAS pins, divider impedance, pin input current (part data).

**What it catches.** A REF, VREF, VBIAS or VOCM pin of an amplifier, in-amp or ADC fed from a plain resistor divider, without a buffer, where the pin's input current or input resistance is not negligible against the divider.

**Why it matters.** In a difference amplifier or current-sense amplifier the REF pin is the bottom of an internal resistor network, so current flows in or out of it, and that current depends on the input common-mode voltage. A divider's Thevenin resistance turns it into a reference shift, which appears 1:1 at the output as an offset; the resistance in series with REF also unbalances the internal network and degrades common-mode rejection. A capacitor on the divider removes noise, not this DC error.

**Example.** An INA181A2 takes its REF from a 1 kΩ / 1 kΩ divider off 3.3 V with 4.7 µF: 500 Ω source resistance. The datasheet gives more than 500 kΩ from each input to REF; with the inputs on a USB VBUS of 5 to 20 V, the current into REF is roughly 7 to 37 µA, a shift of a few mV to about 18 mV. With a 5 mΩ shunt (0.25 V/A) this reads as 15 to 70 mA of current that is not there and moves with the PD voltage. The INA181 datasheet asks for a buffered reference for exactly this reason.

**How to check.** Pins of the reference class (by name and part data) whose net is the midpoint of two resistors between a rail and ground, with no op-amp output on it; compute the Thevenin resistance (`RPT-6`) and multiply by the pin's input current from the part data.

**Fix.** Buffer the divider with an op-amp follower, use a reference IC, or drive REF from a low-impedance source (the ADC's own reference buffer, where it is offered); at least lower the divider values and recompute.

**References.** INA181 §7.4.2 ("buffer the reference voltage connected to the REF pin"), §7.4.5 (500 kΩ input network to OUT and REF); Kitchin, "Correctly providing in-amp reference voltage" and "Supplying reference voltages for in-amps, op amps, and ADCs" (Figures 8, 9); MT-068.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

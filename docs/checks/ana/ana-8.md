# `ANA-8` Op-amp input driven beyond its supply with no series resistance

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, CFG-2 |

**Missing:** supplies that can be off while the input is driven (NET-8).

**Data it needs:** graph, part classes, values, rails, rail voltages.

<!-- berc:facts-end -->

**Looks at.** Op-amp inputs, the voltage on their nets or at the end of a series resistor chain, the resistor values, and the op-amp's supply pins.

**What it catches.** An op-amp input that can see a voltage beyond its supply rails (from a connector, from another power domain, or because the op-amp's own supply can be off) with no resistor between the source and the pin to limit the current.

**Why it matters.** The inputs are diode-clamped to the rails; above V+ + 0.5 V or below V− − 0.5 V those diodes conduct and only the source impedance limits the current. Datasheets allow about 10 mA; a stiff source delivers amps. Before damage, some parts show phase reversal: the output slams to the opposite rail, which in a control loop is positive feedback. An unpowered op-amp with signals on its inputs is the same case: the clamps then back-power its supply rail.

**Example.** The 5 V supply of a TLV9004 input buffer has no source, so every input driven by an external device feeds the op-amp supply through the input clamps. An input with only 255 Ω in series lets a 5 V logic output push up to about 17 mA through, above the TLV9004's 10 mA input current rating; 1.25 kΩ in series keeps the current below it.

**How to check.** For each op-amp input, take the voltage of its net, from the project file (`CFG-2`: one voltage or a range) or a rail name (`NET-5`), or that of the net at the end of up to `max_chain` series resistors. A net on the way that holds anything but op-amp inputs, capacitors and test points (a divider, a clamp, a feedback resistor) ends the search: the input's voltage is then not known. Flag the input when the voltage goes beyond the highest positive or lowest negative supply by more than `margin` and no resistance is in the way, or so little that the current through the clamp exceeds `max_input_current`. An input whose source has no stated voltage, such as a bare connector pin, is not judged, nor is a part whose description says its inputs are protected. An op-amp whose own supply is off while its inputs are driven waits for power states (`NET-8`).

The defaults of `margin` and `max_chain` are chosen values, not datasheet figures.

**Fix.** A series resistor sized for the fault voltage (1-10 kΩ, within the noise budget), external clamps to the rails or a Zener, a part with over-voltage-protected inputs; keep the op-amp powered whenever its inputs can be.

**References.** MT-036 (output phase reversal, input over-voltage protection); TLV9004 §7.1 (input current ±10 mA, note 2: inputs diode-clamped to the rails); AoE3 chapter 4.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ANA-8"]`, or for one run with `--set ANA-8.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ANA-8.margin` | 0.5 V | how far beyond its supply an input may go before its clamp diodes conduct |
| `ANA-8.max_input_current` | 0.01 A | the current an input's clamp diodes take: 10 mA is the usual absolute maximum |
| `ANA-8.max_chain` | 3 | the most resistors in series followed from an input to a net of known voltage |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-8` reports on it.

### `ana-8_input_beyond_supply`

<div class="berc-sheet" markdown>
![The test schematic ana-8_input_beyond_supply](../../assets/schematics/ana-8_input_beyond_supply.svg#only-light){ width="2954" }
![The test schematic ana-8_input_beyond_supply](../../assets/schematics/ana-8_input_beyond_supply-dark.svg#only-dark){ width="2954" }
</div>

```text
  warning    ANA-8 #nnn     U1.3 (+) sees 12 V from +12V, above U1's supply (5 V): nothing limits the current through its input clamp, and some parts reverse their output's phase
                            part U1, pin U1.3
                            related: net +12V
                            voltage of +12V = 12 V (derived voltage from the net name)
                            margin = 500 mV (derived ANA-8 default)
                            fix: a series resistor sized for the fault voltage (1-10 kΩ within the noise budget), clamps to the rails, or a part with overvoltage-protected inputs
  warning    ANA-8 #9c3     U1.5 (+) sees 12 V from +12V through R1 (100 Ω), above U1's supply (5 V): about 65 mA flows through its input clamp, more than 10 mA
                            part U1, pin U1.5
                            related: net +12V, net /IN1B, part R1
                            voltage of +12V = 12 V (derived voltage from the net name)
                            margin = 500 mV (derived ANA-8 default)
                            max_input_current = 10 mA (derived ANA-8 default)
                            fix: a series resistor sized for the fault voltage (1-10 kΩ within the noise budget), clamps to the rails, or a part with overvoltage-protected inputs
  warning    ANA-8 #yd3     U2.5 (+) sees -10 V to 10 V from /BIPOLAR through R3 (0 Ω), below U2's supply (0 V): nothing limits the current through its input clamp, and some parts reverse their output's phase
                            part U2, pin U2.5
                            related: net /BIPOLAR, net /IN2B, part R3
                            voltage of /BIPOLAR = -10 V to 10 V (project ana-8_input_beyond_supply.berc.toml nets."/BIPOLAR".voltage)
                            margin = 500 mV (derived ANA-8 default)
                            fix: a series resistor sized for the fault voltage (1-10 kΩ within the noise budget), clamps to the rails, or a part with overvoltage-protected inputs
```

<!-- berc:generated-end -->

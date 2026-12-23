# `RAIL-10` Switching regulator bootstrap capacitor missing or off value

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The part data's required capacitor between a bootstrap pin (BST, BOOT, CB) and the switching node, and the capacitors on the board between the nets of these two pins, also through a series resistor or ferrite. A part without an entry in the part data is not checked.

**Split.** Five checks read the parts a datasheet requires at a pin, and each requirement belongs to one of them: bootstrap capacitors to `RAIL-10`; capacitors and resistors at soft-start, compensation and timing pins to `RAIL-16`; VCAP capacitors of an MCU to `DEC-3`; other capacitors to `DEC-5`; other resistors to `DEC-13`.

**What it catches.** A buck with a BST / BOOT pin and no capacitor from it to SW, a capacitor to ground instead of to SW, the two pins wired together, or a value outside the datasheet's range. Where the datasheet gives only a typical value, a value more than `value_factor_max` (3) times smaller or larger.

**Why it matters.** The high-side N-MOSFET needs a gate voltage above Vin; the bootstrap capacitor, refreshed while SW is low, provides it. Without it the high side never turns fully on: no output, or a hot regulator in linear mode. To ground it is simply wrong; far too small and it sags during long on-times.

**Example.** An AP64060 with 100 nF from BST (pin 1) to SW (pin 6) is wired as the datasheet asks. A copy of the symbol with BST to GND would give a buck that never starts.

**How to check.** For each required bootstrap capacitor of the part data, add up the capacitors from the pin's net to the net of the pin the entry names; compare the sum with the entry's range or typical value. The factor of 3 (`value_factor_max`) is a chosen value.

**Fix.** A ceramic of the datasheet value (typically 100 nF) between BST and SW, close to the pins.

**References.** AP64060 pin description (BST) and "Bootstrap Capacitor and Low-Dropout (LDO) Operation".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-10"]`, or for one run with `--set RAIL-10.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-10.value_factor_max` | 3 | how many times smaller or larger than the datasheet's typical value the bootstrap capacitor may be, where the datasheet gives no range |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-10` reports on it.

### `rail-10_bootstrap_capacitors`

<div class="berc-sheet" markdown>
![The test schematic rail-10_bootstrap_capacitors](../../assets/schematics/rail-10_bootstrap_capacitors.svg#only-light){ width="3573" }
![The test schematic rail-10_bootstrap_capacitors](../../assets/schematics/rail-10_bootstrap_capacitors-dark.svg#only-dark){ width="3573" }
</div>

```text
  error      RAIL-10 #jss   U3.1 (BST) has C3 to GND and no capacitor to SW; the datasheet asks for a capacitor of 100 nF to SW
                            part C3, pin U3.1
                            related: net GND
                            required at BST = a capacitor of 100 nF to SW (DS44123 p. 3) (partdb builtin:diodes/ap64060.toml AP64060)
                            fix: a ceramic capacitor of the datasheet's value between the bootstrap pin and the switching node, close to both pins
                            input in1:98c92eecd81513ab
  error      RAIL-10 #2v1   C4 at U4.1 (BST): 1 nF; the datasheet asks for a capacitor of 100 nF to SW
                            part C4, pin U4.1
                            required at BST = a capacitor of 100 nF to SW (DS44123 p. 3) (partdb builtin:diodes/ap64060.toml AP64060)
                            C4 = 1 nF (sch rail-10_bootstrap_capacitors.kicad_sch)
                            fix: a ceramic capacitor of the datasheet's value between the bootstrap pin and the switching node, close to both pins
                            input in1:9acdb44b11139cce
  error      RAIL-10 #a3h   C7 at U7.1 (CB): 10 nF; the datasheet asks for a capacitor of 100 nF to 1 µF to SW
                            part C7, pin U7.1
                            required at CB = a capacitor of 100 nF to 1 µF to SW (SNVSA49B section 8.2.2.5.1 p. 13) (partdb builtin:ti/lv2862.toml LV2862)
                            C7 = 10 nF (sch rail-10_bootstrap_capacitors.kicad_sch)
                            fix: a ceramic capacitor of the datasheet's value between the bootstrap pin and the switching node, close to both pins
                            input in1:26dae03d07137bb2
  error      RAIL-10 #2td   U2.1 (BST) is connected to nothing; the datasheet asks for a capacitor of 100 nF to SW
                            pin U2.1
                            required at BST = a capacitor of 100 nF to SW (DS44123 p. 3) (partdb builtin:diodes/ap64060.toml AP64060)
                            fix: a ceramic capacitor of the datasheet's value between the bootstrap pin and the switching node, close to both pins
                            input in1:98c92eecd81513ab
```

RAIL-10 also fires on the test schematics of other checks: `lib-4_pin_types`.

<!-- berc:generated-end -->

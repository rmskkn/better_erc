# `LEAK-4` Divider or pull through a normally closed switch

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following.

<!-- berc:facts-end -->

**Looks at.** The contacts of switches and buttons, whether they are closed at rest (pin names `COM` and `NC`, or the symbol's description and keywords), the resistors at both sides, and the rail voltages.

**What it catches.** A pull-up or divider whose current path closes through a normally closed contact (switch, button, reed sensor, interlock), so current flows in the rest state.

**Why it matters.** A pull-up against a normally open button costs nothing until someone presses it. Against a normally closed one it costs V / R all the time the device sits there, which is nearly always. The mistake comes from picking an NC contact for "fail-safe" detection without moving the sense resistor.

**Example.** A lid interlock (NC reed switch, closed while the lid is shut) to GND with a 10 kΩ pull-up to 3.3 V: 330 µA for as long as the lid is closed, about 8 mAh a day, in a product meant to sleep for a year on a 2000 mAh cell (it lasts eight months instead).

**How to check.** For each contact that is closed at rest, find the rail or ground at each side, directly or through a pull, and divide the voltage between them by the resistors in series. The check reports more than `max_current`: 100 µA, a chosen value for a battery product; set the current the project can spare. A changeover switch is judged on its `NC` throw. A part with one contact is normally closed when its value, description or keywords say `normally closed`, `push-to-open` (KiCad's `SW_Push_Open`), `opener`, `break contact` or `NC` as a word. A switch that says nothing is taken as normally open and is not reported, and so is a pull that a transistor switches.

**Fix.** Use the normally open contact and invert the logic, raise the pull-up to the 1 MΩ class, or switch the pull-up on only to read the contact.

**References.** AN4899 §5.1.3 "GPIO current consumption" (static current is mainly pull-ups on pins held low).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LEAK-4"]`, or for one run with `--set LEAK-4.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LEAK-4.max_current` | 0.0001 A | the current a closed contact may draw at rest (the project's budget) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LEAK-4` reports on it.

### `leak-4_closed_contacts`

<div class="berc-sheet" markdown>
![The test schematic leak-4_closed_contacts](../../assets/schematics/leak-4_closed_contacts.svg#only-light){ width="2201" }
![The test schematic leak-4_closed_contacts](../../assets/schematics/leak-4_closed_contacts-dark.svg#only-dark){ width="2201" }
</div>

```text
  warning    LEAK-4 #shq    SW1 is closed at rest: R1 (10 kΩ) from +3V3 to GND through it draws 330 µA all the time
                            part R1, part SW1
                            related: net +3V3, net GND
                            SW1 contact = normally closed (derived the switch's description or keywords say `push-to-open`)
                            resistance = 10 kΩ (derived the Value fields along the path, in series)
                            max_current = 100 µA (derived LEAK-4 default)
                            +3V3 voltage = 3.3 V (sch leak-4_closed_contacts.kicad_sch)
                            fix: the normally open contact with the logic inverted, a larger resistor, or a pull-up that is switched on only to read the contact
                            input in1:bdd27cc0ac6f3140
  warning    LEAK-4 #vb5    SW3 is closed at rest: R3 (10 kΩ) from +3V3 to GND through it draws 330 µA all the time
                            part R3, part SW3
                            related: net +3V3, net GND
                            SW3 contact = normally closed (derived pin names NC and COM or C)
                            resistance = 10 kΩ (derived the Value fields along the path, in series)
                            max_current = 100 µA (derived LEAK-4 default)
                            +3V3 voltage = 3.3 V (sch leak-4_closed_contacts.kicad_sch)
                            fix: the normally open contact with the logic inverted, a larger resistor, or a pull-up that is switched on only to read the contact
                            input in1:bdd27cc0ac6f3140
  warning    LEAK-4 #r6t    SW5 is closed at rest: R5 and R6 (9.4 kΩ) from +5V to GND through it draws 531.915 µA all the time
                            part R5, part R6, part SW5
                            related: net +5V, net GND
                            SW5 contact = normally closed (derived the switch's description or keywords say `push-to-open`)
                            resistance = 9.4 kΩ (derived the Value fields along the path, in series)
                            max_current = 100 µA (derived LEAK-4 default)
                            +5V voltage = 5 V (derived voltage from the net name)
                            fix: the normally open contact with the logic inverted, a larger resistor, or a pull-up that is switched on only to read the contact
                            input in1:87cb8a1a7f9215d3
  warning    LEAK-4 #9sk    SW7 is closed at rest: R8 (10 kΩ) from +3V3 to GND through it draws 330 µA all the time
                            part R8, part SW7
                            related: net +3V3, net GND
                            SW7 contact = normally closed (derived the switch's description or keywords say `NC`)
                            resistance = 10 kΩ (derived the Value fields along the path, in series)
                            max_current = 100 µA (derived LEAK-4 default)
                            +3V3 voltage = 3.3 V (sch leak-4_closed_contacts.kicad_sch)
                            fix: the normally open contact with the logic inverted, a larger resistor, or a pull-up that is switched on only to read the contact
                            input in1:bdd27cc0ac6f3140
```

<!-- berc:generated-end -->

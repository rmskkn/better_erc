# `PAS-39` Iron-powder inductor run hot: thermal ageing

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-24, CFG-2, RPT-3 |

**Missing:** AC winding loss; only one inductor series has core loss figures.

**Data it needs:** graph, part classes, values, rail voltages, pin roles, signal following, passive technology, part data, project file: intent.ambient, project file: intent.life_years.

<!-- berc:facts-end -->

**Looks at.** The core material of each inductor, the current and the core loss that heat it, and the ambient temperature and product life that the project file states.

**What it catches.** Inductors with iron-powder cores bound by an organic binder (and moulded composite parts of that construction) whose core runs hot (ambient plus core and copper losses) for long, especially with high core loss.

**Why it matters.** The organic binder ages at temperature: eddy-current loss rises, permanently, after hundreds or thousands of hours, and the rising loss heats the core further, up to thermal runaway. Micrometals asks for it to be considered at or above 75 °C; Coilcraft reports competitors' iron-powder parts with five times the core loss after 1500 h at 155 °C; Würth notes the effect passes AEC-Q200 tests unnoticed because inductance stays within ±20 % while Q drops. Ferrite and some composite materials do not age this way.

**Example.** An iron-powder inductor in a 105 °C ambient converter with core loss comparable to copper loss: after two years in the field its losses have tripled.

**How to check.** State `ambient` and `life_years` under `[intent]` in the project file. The check does not run without them.

The check takes the inductors whose part data gives `core = "powder_iron"`. The core temperature starts from the highest ambient temperature. The winding adds its rated temperature rise, `irms_rise`, times the square of the current over the rated current `irms`. The core adds its own loss where the maker gives figures for it, as in `PAS-31`. The current comes from the load that you state as `current` of the output net under `[nets]`.

A core above `max_temperature`, 100 °C by default, is reported. Heat that is not known is left out, so the true temperature may be higher than the one in the message. The limit is the same for every product life; the finding states the life so that you can judge the ageing with the maker's curves.

An inductor whose maker states that its core does not age is cleared with `thermal_ageing = false` in its part data. With `thermal_ageing = true`, the check also judges a core of another material.

**Fix.** A core material without thermal ageing, a larger part with lower loss, or a lower core temperature.

**References.** MMcat; CC1192; WE128.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-39"]`, or for one run with `--set PAS-39.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-39.max_temperature` | 100 °C | the highest core temperature of an iron-powder inductor over the product's life |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-39` reports on it.

### `pas-39_thermal_ageing`

```text
  warning    PAS-39 #1qw    the core of L1 SRP7050TA-100M gets to about 110 °C at 70 °C ambient, over 100 °C: iron powder with an organic binder ages at that temperature, and in 10 years its core loss rises for good
                            part L1
                            related: net +5V_A
                            ambient = 70 °C (project pas-39_thermal_ageing.berc.toml intent.ambient)
                            product life = 10 years (project pas-39_thermal_ageing.berc.toml intent.life_years)
                            max_temperature = 100 °C (derived PAS-39 default)
                            L1 SRP7050TA-100M core = iron powder (datasheet Bourns data sheet: SRP1265CC series, shielded power inductors, p. 1)
                            L1 SRP7050TA-100M heating current = 4 A (datasheet Bourns data sheet: SRP7050TA series, shielded power inductors, p. 1)
                            L1 SRP7050TA-100M temperature rise at that current = 40 K (datasheet Bourns data sheet: SRP7050TA series, shielded power inductors, p. 1)
                            +5V_A current = 4 A (project pas-39_thermal_ageing.berc.toml nets."+5V_A".current)
                            fix: an inductor with a ferrite core or one whose maker states no thermal ageing, a larger one with less loss, or a cooler place
                            input in1:db0b01f9313cf4cf
```

<!-- berc:generated-end -->

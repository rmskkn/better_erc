# `PAS-39` Iron-powder inductor run hot: thermal ageing

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-24, CFG-2, RPT-3 |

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
<!-- berc:generated-end -->

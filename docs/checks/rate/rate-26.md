# `RATE-26` Electrolytic capacitor lifetime at the board's temperature below the product's life

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on CFG-2, CFG-5, CFG-7, RPT-3, RPT-26 |

<!-- berc:facts-end -->

**Looks at.** The rated life and temperature of each aluminium electrolytic capacitor, its ripple current, and the ambient temperature and product life that the project file states.

**What it catches.** Wet aluminium, polymer and hybrid electrolytic capacitors whose expected life at their core temperature (the board's ambient plus ripple self-heating) is shorter than the life the board's intent states.

**Why it matters.** Electrolytics wear out: the electrolyte dries through the seal, capacitance falls and ESR rises (CDE: it doubles by the end of life). Wet aluminium life doubles for every 10 K below the rated temperature and halves for every 10 K above (Nichicon, Würth SN008); polymer and OS-CON life grows tenfold per 20 K (Vishay 90017). A 2000 h at 105 °C part at a 75 °C core lasts about 16000 h, under two years of continuous operation.

**Example.** A 24/7 industrial controller rated for 10 years at 60 °C ambient with 85 °C 1000 h electrolytics on its 24 V input.

**How to check.** State both in the project file:

```toml
[intent]
ambient = { min = -20, max = 60 }
life_years = 10
```

The check starts from the rated life `L0` at the rated temperature `T0`, which are `lifetime` and `temperature_max` in the part data. The life at the core temperature `T` is `L0 × 2^((T0 − T)/10)` for a wet capacitor and `L0 × 10^((T0 − T)/20)` for a polymer or hybrid one. No life counts as more than `max_years`, 15 by default, as the makers ask.

The core is at the highest ambient temperature, plus the heat of the ripple current for a wet capacitor. That heat is `ripple_rise`, 5 K by default, at the rated ripple current, and it grows with the square of the current. `RATE-25` describes how the ripple current is found; it needs the load of the converter as `current` under `[nets]`. Where the ripple current is not known, only the ambient temperature counts, and the true life is shorter than the computed one.

The product counts as powered all the time at its highest ambient temperature. For one that is on for part of the day, set `hours_per_year`: 2920 for eight hours a day. A capacitor without a rated life in the part data is not judged.

**Fix.** A higher temperature or long-life series, a polymer or hybrid capacitor, ceramics, or less ripple and heat.

**References.** Keys of the [PAS page](../pas/index.md) reference list: NIC-AL; CDE-AL; VIS-OSCON; WE-SN008 (Würth Elektronik SN008, *Expected Lifetime of Aluminum Electrolytic and Aluminum Polymer Capacitor*, [we-online.com](https://www.we-online.com/components/media/o173043v410%20SN008a%20EN.pdf)); EAT-SC for supercapacitors.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

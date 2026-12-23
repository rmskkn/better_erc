# `BAT-5` Battery connector polarity vs the common convention

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | judgement, depends on netlist |

**Data it needs:** graph, rails, project file: connectors.positive_pin.

<!-- berc:facts-end -->

**Looks at.** The battery connectors whose positive pin the project file states, and the nets of their pins.

**What it catches.** A battery connector whose pin assignment differs from the convention most packs for that connector use: the positive pin of a JST PH battery socket, the centre of a barrel jack.

**Why it matters.** There is no standard for which pin of a JST PH battery plug is positive, and both versions are sold. A pack plugged into a board with the other convention reverses the battery on the board: without reverse protection (`PIN-1`) the charger and the regulator die, and a lithium cell is shorted through their diodes.

**Example.** A board whose 2-pin JST PH socket has pin 1 as positive, to match a hobby pack bought online; the LiPo packs from Adafruit, SparkFun and Particle use the other assignment (looking at the pack's plug with the key up and the holes towards you, positive is on the right). The first customer with an Adafruit pack sees smoke.

**How to check.** Look at the packs that you will ship with, and state the pin that their positive terminal meets in the project file:

```toml
[connectors.J1]
positive_pin = "1"
```

The check reports the connector when that pin is on a ground, and when it is on no battery rail while another pin of the connector is. The convention itself is yours to choose. The check does not run on a project that states no `positive_pin`, and it does not judge a connector without the key.

**Fix.** Choose the convention of the packs you will ship with and write it on the silkscreen next to the connector, and add reverse protection in any case (`PIN-1`).

**References.** Particle community, *Why isn't battery polarity always the same in JST pins?* (2018: no standard; Particle, SparkFun and Adafruit use the same polarity) [community.particle.io](https://community.particle.io/t/why-isnt-battery-polarity-always-the-same-in-jst-pins/44474); DigiKey TechForum, *Polarity standard for JST PH connectors on LiPo batteries* (2026) [forum.digikey.com](https://forum.digikey.com/t/polarity-standard-for-jst-ph-connectors-on-lipo-batteries/64548); Adafruit, Li-Ion & LiPoly Batteries ("Do NOT install the battery in reverse polarity").

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BAT-5` reports on it.

### `bat-5_battery_polarity`

```text
  suggestion BAT-5 #cdy     the packs for J1 have their positive pole on pin 1, and the board has that pin on GND and pin 2 on +BATT: a pack is connected in reverse
                            pin J1.1
                            related: net +BATT, net GND, pin J1.2
                            positive pin of the pack = 1 (project bat-5_battery_polarity.berc.toml connectors.J1.positive_pin)
                            fix: swap the pins of the connector, or state the pin of the packs that ship with the product; print the polarity beside the connector
  suggestion BAT-5 #dba     the packs for J3 have their positive pole on pin 2, and the board has that pin on /NTC and pin 1 on +BATT: a pack is connected in reverse
                            pin J3.2
                            related: net +BATT, net /NTC, pin J3.1
                            positive pin of the pack = 2 (project bat-5_battery_polarity.berc.toml connectors.J3.positive_pin)
                            fix: swap the pins of the connector, or state the pin of the packs that ship with the product; print the polarity beside the connector
```

<!-- berc:generated-end -->

# `BAT-5` Battery connector polarity vs the common convention

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | judgement, depends on netlist |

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
<!-- berc:generated-end -->

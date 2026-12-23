# `CONN-11` Connector pin current rating below the current on that pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on CFG-2 |

**Data it needs:** graph, part classes, values, rails, signal following, project file: nets.current, project file: connectors.contact_current.

<!-- berc:facts-end -->

**Looks at.** The contact rating of each connector (`contact_current` under `[connectors.REF]` in the project file), the current of each net (`current` under `[nets]`), and the number of contacts on each net.

**What it catches.** A power or ground net whose current, divided over the pins that carry it, exceeds the contact rating of the connector.

**Why it matters.** The rating is the current at which the contact rises a set temperature (usually 30 °C) above ambient, often measured with a single contact in free air. In a housing full of loaded contacts, in a warm box, and after years of mating cycles the usable current is lower. A pin above its rating heats, oxidises, its resistance rises, and it heats more: a melted housing months after shipping.

**Example.** A 1.0 mm-pitch wire-to-board connector whose series datasheet rates 1 A per contact, carrying a 2 A motor supply on one pin and its return on one more: both pins run at twice their rating.

**How to check.** The stated current of a net, divided by the number of the connector's contacts on it, is compared with the contact rating as written. Shell and mounting pins do not count as contacts.

The check uses a current only if all of it goes through the connector. Either the connector is the only source of the rail, or one other part is on the net besides capacitors, test points, clamps and large resistors. A rail that also feeds parts on the board, or that goes to a second connector, is not judged. The largest supply current that the connector brings in also comes back through its ground contacts, when it has one ground net.

A connector without a rating and a net without a current are not judged. The rating is not derated: state the value that holds for the number of loaded contacts and the ambient temperature.

**Fix.** More pins in parallel (`CONN-6`), a connector series with higher-rated contacts, or a separate power connector.

**References.** TE, Specifying Current (single-contact ratings, t-rise, loading density, end of design life); Johnson & Graham §9.9.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CONN-11` reports on it.

### `conn-11_contact_current`

<div class="berc-sheet" markdown>
![The test schematic conn-11_contact_current](../../assets/schematics/conn-11_contact_current.svg#only-light){ width="1517" }
![The test schematic conn-11_contact_current](../../assets/schematics/conn-11_contact_current-dark.svg#only-dark){ width="1517" }
</div>

```text
  warning    CONN-11 #tvt   J1 is rated 1 A per contact: +12V_A puts 2 A on its one contact and GND puts 2 A on its one contact
                            net +12V_A, net GND, part J1
                            J1 contact rating = 1 A (project conn-11_contact_current.berc.toml connectors.J1.contact_current)
                            +12V_A current = 2 A (project conn-11_contact_current.berc.toml nets."+12V_A".current)
                            GND current = 2 A (derived the current of +12V_A comes back through the connector's ground)
                            fix: more contacts in parallel, a connector with higher-rated contacts, or a power connector of its own
                            input in1:e0bb5c004780de3c
  warning    CONN-11 #8nr   J3 is rated 1 A per contact: /MOT_A puts 1.5 A on its one contact
                            net /MOT_A, part J3
                            J3 contact rating = 1 A (project conn-11_contact_current.berc.toml connectors.J3.contact_current)
                            /MOT_A current = 1.5 A (project conn-11_contact_current.berc.toml nets."/MOT_A".current)
                            fix: more contacts in parallel, a connector with higher-rated contacts, or a power connector of its own
                            input in1:db2a31afa65e0df5
```

CONN-11 also fires on the test schematics of other checks: `conn-6_spare_contacts`.

<!-- berc:generated-end -->

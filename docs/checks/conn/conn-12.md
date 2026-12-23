# `CONN-12` Connector voltage rating below the net it carries

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, CFG-2 |

**Data it needs:** graph, part classes, rails, rail voltages.

<!-- berc:facts-end -->

**Looks at.** The rated voltage of each connector (`rated_voltage` under `[connectors.REF]` in the project file, else the lowest rating of its MPNs in the parts snapshot) and the highest voltage of the nets on its contacts.

**What it catches.** A connector whose rated voltage is below the highest voltage of any net on it.

**Why it matters.** Fine-pitch connectors are rated for low voltages because their contacts sit a fraction of a millimetre apart: above the rating the insulation, creepage and clearance inside the housing are not qualified, and with humidity, dust or a transient the gap can track or arc. It is also a safety question once the voltage leaves the extra-low range.

**Example.** A 48 V PoE supply (a PSE output reaches 57 V) routed to a daughterboard over a 0.5 mm FPC connector rated 50 V AC/DC.

**How to check.** The voltage of a net comes from the project file, the net's name or the regulator that makes it. The highest one on the connector, positive or negative, must not exceed the rated voltage times `supply_tolerance`. The default of 1.05 accepts a 24 V connector on a 24 V supply that may reach 25.2 V; it is a chosen value.

A connector without a rating and a net without a known voltage are not judged. The voltage between two nets of opposite polarity is not added up.

**Fix.** A connector rated for the voltage, or the high-voltage net moved to its own connector.

**References.** The connector's datasheet (rated voltage); IEC 62368-1 (clearance and creepage); IPC-2221 (conductor spacing).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."CONN-12"]`, or for one run with `--set CONN-12.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `CONN-12.supply_tolerance` | 1.05 | the highest voltage of a net over the rated voltage: the tolerance of a supply whose nominal voltage is the rated one |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CONN-12` reports on it.

### `conn-12_connector_voltage`

<div class="berc-sheet" markdown>
![The test schematic conn-12_connector_voltage](../../assets/schematics/conn-12_connector_voltage.svg#only-light){ width="539" }
![The test schematic conn-12_connector_voltage](../../assets/schematics/conn-12_connector_voltage-dark.svg#only-dark){ width="539" }
</div>

```text
  warning    CONN-12 #pxw   J1 is rated for 50 V and carries +48V, which reaches 57 V
                            net +48V, part J1
                            J1 rated_voltage = 50 V (project conn-12_connector_voltage.berc.toml connectors.J1.rated_voltage)
                            +48V voltage = 57 V (project conn-12_connector_voltage.berc.toml nets."+48V".voltage)
                            supply_tolerance = 1.05 (derived CONN-12 default)
                            fix: a connector rated for the voltage, or the net on a connector of its own
                            input in1:c819bc79fcf02598
  warning    CONN-12 #kgg   J4 is rated for 50 V and carries +48V, which reaches 57 V
                            net +48V, part J4
                            J4 Mpn1.rated_voltage = 50 V (partdb parts.lock.toml EX200-02 rated_voltage (manual))
                            +48V voltage = 57 V (project conn-12_connector_voltage.berc.toml nets."+48V".voltage)
                            supply_tolerance = 1.05 (derived CONN-12 default)
                            fix: a connector rated for the voltage, or the net on a connector of its own
                            input in1:92a093158b1c41d1
```

<!-- berc:generated-end -->

# `PIN-11` Fuse or polyfuse rated above the connector, cable or trace it protects

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-2 |

**Missing:** cables, traces, a connector behind a transistor or diode.

**Data it needs:** graph, part classes, values, rails, project file: connectors.contact_current.

<!-- berc:facts-end -->

**Looks at.** The rated current of each fuse, or the hold current of a polyfuse, and the contact rating the project states for the connectors in the same path.

**What it catches.** A fuse whose rating is above the current the connector contacts, the cable or the trace behind it can carry.

**Why it matters.** A fuse protects the wiring, not the load. If it is rated above the weakest conductor in its path, an overload just below the fuse's opening current heats that conductor instead: a header's contacts discolour and loosen, a thin trace delaminates, a cable's insulation softens, and the fuse never notices.

**Example.** A 3 A fuse feeding an output on a 2.54 mm pin header whose contacts the datasheet rates at 1 A: a 2 A overload on that output runs for hours, well under the fuse's opening current and twice the contact rating.

**How to check.** The fuse's rated current comes from its part data, its order code or its value; a polyfuse counts with its hold current from the part database. The contact rating is `contact_current` under `[connectors.REF]` in the project file, times the contacts of that connector on the fused net. The fuse must not carry more than the contacts do.

A connector is in the path when only beads, inductors, closed jumpers, switches, net ties and resistors up to `shunt_ohms` (0.1 Ω, a chosen value) lie between it and the fuse. Behind a second fuse, that one protects it. A connector on the supply side counts when the board has no source of its own there. The check says nothing about connectors without a stated contact rating, about a connector behind a transistor or a diode, or about the cable and the trace, whose limits no source states.

**Fix.** A fuse rated at or below the weakest conductor, or a heavier connector and cable. Size traces with IPC-2152 (by title: *Standard for Determining Current Carrying Capacity in Printed Board Design*).

**References.** Fuseology "Selection Factors" 1 and 4; Wikipedia, Fuse (electrical); IPC-2152.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PIN-11"]`, or for one run with `--set PIN-11.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PIN-11.shunt_ohms` | 0.1 Ω | a resistor of up to this between fuse and connector does not limit an overload |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-11` reports on it.

### `pin-11_fuse_above_contacts`

<div class="berc-sheet" markdown>
![The test schematic pin-11_fuse_above_contacts](../../assets/schematics/pin-11_fuse_above_contacts.svg#only-light){ width="2689" }
![The test schematic pin-11_fuse_above_contacts](../../assets/schematics/pin-11_fuse_above_contacts-dark.svg#only-dark){ width="2689" }
</div>

```text
  warning    PIN-11 #kjt    F1 between +5V and /VOUT2 carries 3 A for good, and the one contact of J2 in its path is rated for 1 A: an overload heats the contacts and the fuse does not open
                            part F1, part J2
                            related: net +5V, net /VOUT2
                            F1 value = 3 A (sch pin-11_fuse_above_contacts.kicad_sch)
                            J2 contact rating = 1 A (project pin-11_fuse_above_contacts.berc.toml connectors.J2.contact_current)
                            fix: a fuse rated at or below what the contacts carry, or more contacts in parallel or a connector with a higher rating
                            input in1:daebdb84d33e98c5
  warning    PIN-11 #3fy    F2 between +5V and /VOUT3 carries 1.1 A for good, and the one contact of J3 in its path is rated for 500 mA: an overload heats the contacts and the fuse does not open
                            part F2, part J3
                            related: net +5V, net /VOUT3
                            MF-MSMF110/16 hold current = 1.1 A (datasheet MFMSMF electrical characteristics p. 1, 23 °C)
                            J3 contact rating = 500 mA (project pin-11_fuse_above_contacts.berc.toml connectors.J3.contact_current)
                            fix: a fuse rated at or below what the contacts carry, or more contacts in parallel or a connector with a higher rating
                            input in1:e5cd35787197bf8a
  warning    PIN-11 #c43    F5 between +12V and +12V_IN carries 5 A for good, and the one contact of J1 in its path is rated for 3 A: an overload heats the contacts and the fuse does not open
                            part F5, part J1
                            related: net +12V, net +12V_IN
                            F5 value = 5 A (sch pin-11_fuse_above_contacts.kicad_sch)
                            J1 contact rating = 3 A (project pin-11_fuse_above_contacts.berc.toml connectors.J1.contact_current)
                            fix: a fuse rated at or below what the contacts carry, or more contacts in parallel or a connector with a higher rating
                            input in1:8e42ef520bcc601f
```

<!-- berc:generated-end -->

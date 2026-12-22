# `NAME-8` Fixed-voltage name on a net that is not fixed

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on `NET-5`, `CFG-2` |

<!-- berc:facts-end -->

**Looks at.** Rail sources and what can change them (PD, switches; `NET-5`, `CFG-2`).

**What it catches.** A net named with a fixed voltage (`+5V`) whose source is not fixed: USB VBUS behind a PD sink, a battery, an adjustable regulator, an external supply.

**Why it matters.** Everyone downstream trusts the name: parts get rated for 5 V, a header pin is labelled 5 V, a user plugs a 5 V-only device into it. With PD the port can negotiate up to 20 V. better_erc's checks also take the name's voltage as fact.

**Example.** A header pin is named and silkscreened `+5V`, but it is the VBUS of a USB-C receptacle behind a switch: 5 V by default, up to 20 V after PD. A name such as `VBUS_SW`, on the net and the silkscreen, promises no voltage.

**How to check.** Rails named with a voltage whose source is a USB receptacle with a PD controller, a battery, an adjustable regulator or a connector the project marks as variable; report the name with the range.

**Fix.** Name the net by what it is (`VBUS_SW`, `VBAT`, `VIN`), and rate everything on it for the full range (`RATE-19`).

**References.** Catalogue `RAIL-3`, `RATE-19`.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

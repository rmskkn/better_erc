# Connectors, modules and linked boards

Read when design has dev boards, fan or debug headers, mezzanine, user's own second board, or test fixture, or when CONN-13, CONN-14, RAIL-18, LOGIC-7, DRV-14 or TEST-8..11 fire. Full reference: `docs/part-internals.md`.

## Pin roles from a pinout or module

Symbol field `Internals`, or `[parts.REF] internals = "..."` in project file, says what connector or module is, so checks see each pin's role:

| Field | Meaning |
|---|---|
| `pc-fan-4pin` | part is that connector; pins pair by number |
| `bluepill:P4` | header `P4` of module, as module's own schematic names it |
| `bluepill@B:P4` | same on second module (instance `B`) |
| `bluepill` | whole module |

Roles: `ground`, `supply_in`, `supply_out`, `supply`, `regulator_out`, `input`, `output`, `open_collector`, `bidirectional`, `passive`, `shield`, `nc`. Extra pin keys: `signal`, `volts`, `load = "inductive"`, `pull = "up"|"down"`, `net`. Override per pin with `[parts.J5.pins] 3 = { role = "open_collector", signal = "TACH" }`. `value` and `footprint` under `[parts.REF]` record what part was, so re-annotation shows in notes.

Built-ins (pc fans, servo, qwiic, mikrobus, pmod-12, swd-10, jtag-20, tc2030, usb-a/c/micro-b, lipo-jst-ph-2, ftdi-uart-6, bluepill, blackpill-f411, arduino-nano, nucleo-32, rpi-pico(-w), esp32 devkits, teensy-40, feather) listed in `docs/part-internals.md`. Define own under `[internals.NAME]` with `headers` and `pins`; built-in name refused.

## Linked boards

To check two of user's own boards as one system, link other board instead of describing its pins:

```toml
[internals.sensor]
project = "../sensor"          # or: schematic = "boards/probe.kicad_sch"
```

Host header gets `Internals = sensor:J1` (mates with `J1` on sensor board). Two links to one board need instances: `sensor@A:J1`, `sensor@B:J1`.

- Nets join only through mated pins. Linked parts and nets carry board name (`sensor/U1`, `sensor/+3V3`).
- Electrical checks run once on joined boards. Drawing, library, BOM and naming checks run per board.
- Finding on linked-board items also points at host connector, where KiCad fork puts its marker.

Pin pairing on host part, `[parts.J1]`:

| Key | Use |
|---|---|
| `map = "by-number"` (default), `"reversed"`, or table `{ "1" = "4", ... }` | fixed pin order |
| `mate = "usb-c"` or `"unkeyed"` | connector mates more than one way; every orientation checked, findings end with `(J1: plug flipped)` |
| `cable = { type = "same-side", contacts = ["top", "top"] }`, optional `sides` | FFC/FPC between boards |

CONN-13 reports supply clashes across link and names clash-free pairing; CONN-14 same for flat cables.

## Fixture needles

`[links.NAME]` places board on breakout's needles by position, reading both `.kicad_pcb` files: `breakout`, `board`, `at = [x, y]`, `rotation`, `side = "bottom"`, `origin = "page"|"aux"`, `tolerance_mm = 0.3`, `needles = ["TP*"]`. TEST-8 to TEST-11 report needles on no pad, near edge, sharing pad, or on pad without net. Report ends with needle table.

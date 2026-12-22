# Probe access

During bring-up you want to put a probe on a net, and the board is already built. `berc probe-access` lists every net of a board with where a hand probe reaches it, from the top and from the bottom: test points, connector pins, the pads of ordinary parts, and vias. Run it on a layout before ordering boards, to find the nets you could not reach.

The `DBG` and `TEST` checks ask for a test point or a connector on important nets; `DBG-14`, `DBG-18` and `TEST-5` use the connector rule below. Probe access counts more than they do, because a hand probe also touches the pads of a resistor or a SOIC.

## A first run

Point it at a KiCad project with a board file:

```console
$ berc probe-access hw/board
net      top  bottom  vias  access
+3V3     yes  yes     0     R1.1 (top), R5.2 (bottom)
/A/IN    yes  -       1     R1.2 (top)
/CTL.EN  -    -       0
/DATA2   -    -       0
GLOB     -    yes     0     R5.1 (bottom)
GND      yes  -       1     TP1.1 (top)
top: 3 of 6 nets without access
bottom: 4 of 6 nets without access
```

Each row is one net. The `top` and `bottom` columns say whether a probe reaches it from that side: `yes`, `series` when only through a series part, or `-`. Then come the number of vias on the net and the pads a probe can touch, best first. The last two lines count the nets without access on each side.

Here `/CTL.EN` and `/DATA2` have no access at all. They need a test point, or a via opened for probing.

## What counts as access

A pad counts when a hand probe can land on it safely. The rules, from the most obvious to the least:

1. **Test points and connectors**, by their part class from the schematic, fitted or not: a DNP header's footprint is still there to touch.
2. **Pads KiCad marks as test points** (pad property `pad_prop_testpoint`). Without a schematic, these are the only access.
3. **Two-terminal passives** (resistor, capacitor, inductor, ferrite, diode, LED, fuse) of case size 0402 and larger. The size is the case code in the footprint name, such as `R_0402_1005Metric`. A footprint without one, such as `D_SOD-523`, counts when its pad centres are at least 0.8 of the minimum size's body length apart: 0.8 mm for 0402.
4. **Leads of any other part** (an IC, a transistor, a crystal, a switch) when the nearest two pads of different numbers are at least 0.65 mm apart. SOT, SOIC and 0.65 mm TSSOP count; a 0.5 mm pitch does not. A footprint with a single pad number has no pitch and counts.

Some pads never count:

- **Connectors that are shielded or fine pitch by nature**: USB (A, B, micro, C), HDMI, RJ45, card sockets, FPC and FFC, coax. Any other connector, such as a pin header, a terminal block or a board-to-board connector, counts only when its nearest two numbered pads are at least 1.27 mm apart.
- **Pads under the part's body**: every pad of a bottom-terminated package, by the words `QFN`, `DFN`, `SON`, `LGA`, `BGA` or `CSP` in the footprint's library or name. In any other footprint, a surface-mount pad enclosed on all four sides by pads of other numbers, such as an exposed thermal pad, and its thermal vias.

A pad that does not count is still listed, with the reason.

A footprint without a part in the schematic, such as a board-only mounting hole, counts only through a pad marked as a test point.

## Sides and series parts

A pad is on a side when it has copper and a mask opening there. A surface-mount pad is on its footprint's side; a through-hole pad is on both.

When a net has no pad of its own, a pad one series part away still helps: a series resistor, ferrite, net tie or jumper. That side's reach is then `series`. A pull to a rail or ground is not a series path. A net tie joins copper of one net, so access through a net tie is marked `tied` and counts as direct.

## Change the limits

The three limits are options:

```sh
berc probe-access hw/board --passive-size-min 0603 --part-pitch-min 1.27
```

| Option | Default | What counts |
|---|---|---|
| `--connector-pitch-min MM` | 1.27 | a connector whose nearest two pads are at least this far apart |
| `--passive-size-min SIZE` | 0402 | a two-terminal passive of this case size or larger |
| `--part-pitch-min MM` | 0.65 | any other part whose nearest two leads are at least this far apart |

## JSON output

`--format json` gives the full result, for scripts that open vias or plan a test fixture:

```json
{
  "schema": 1,
  "board": "board.kicad_pcb",
  "schematic": true,
  "nets": [
    {
      "net": "/SDA",
      "power": null,
      "pads": 4,
      "top": "series",
      "bottom": "none",
      "access": [
        { "reference": "TP3", "pad": "1", "kind": "test_point", "sides": ["top"], "series": "R12", "tied": false,
          "pitch_mm": null, "size": null, "not_counted": null },
        { "reference": "J4", "pad": "A8", "kind": "connector", "sides": ["top"], "series": null, "tied": false,
          "pitch_mm": 0.5, "size": null, "not_counted": { "why": "kind", "kind": "UsbC" } },
        { "reference": "U1", "pad": "21", "kind": "part_pad", "sides": ["top"], "series": null, "tied": false,
          "pitch_mm": null, "size": null, "not_counted": { "why": "under_body" } }
      ],
      "vias": [
        { "at_mm": [131.78, 87.95], "drill_mm": 0.3, "kind": "through", "sides": ["top", "bottom"] }
      ]
    }
  ]
}
```

| Field | Meaning |
|---|---|
| `power` | `rail` or `ground` from the power analysis, else `null` |
| `pads` | the pads on the net, of any footprint; a net of one pad has nothing to probe between |
| `top`, `bottom` | `direct`, `series` or `none` |
| `access[].kind` | `test_point`, `connector` or `part_pad` |
| `access[].series` | the series part the access is behind, else `null` |
| `access[].tied` | true when the access is through a net tie |
| `access[].pitch_mm` | the pitch the pad was judged by, else `null` |
| `access[].size` | the case code a passive was judged by (`"0402"`), else `null` |
| `access[].not_counted` | `null` when the pad counts, else why (below) |
| `vias[].sides` | the outer copper layers the via reaches; a blind via from the top reaches only `top` |

| `why` | Other fields | Meaning |
|---|---|---|
| `kind` | `kind`, such as `"UsbC"` | a kind of connector that never counts |
| `pitch` | `pitch_mm`, `min_mm` | finer than the minimum pitch |
| `size` | `size`, `min` | a passive below the minimum case size |
| `under_body` | none | a pad under the part's body |

`schema` changes when a field changes meaning or goes away. New fields, access kinds and reasons may appear without it, so a reader should ignore fields it does not know and not require a known `kind` or `why`.

The exit code is 0 when the nets are listed, and 2 on a usage or read error, or when there is no board file.

## From Rust

```rust
let opts = better_erc::probe::ProbeOptions::default();
let p = better_erc::probe::probe_access(std::path::Path::new("hw/board"), &opts)?;
for n in p.nets.iter().filter(|n| n.top == better_erc::probe::Reach::None) {
    println!("{} has no access on top, {} vias", n.net, n.vias.len());
}
```

`better_erc::probe::of(design, board, config, &opts)` does the same on a design already open.

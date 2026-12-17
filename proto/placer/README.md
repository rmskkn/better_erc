# placer: cluster pass prototype

A Python prototype of PCB placement (TOOL-25), mode 1: the cluster pass. It places nothing on the board. For each anchor (an IC, a regulator, a connector) it builds a compact block of the parts that belong at its pins, lays the blocks out beside the board outline and groups each block as a KiCad group named after its anchor, so a designer can drag each block onto the board.

## Running

KiCad 10's `pcbnew` Python module must import with the system Python (3.14). The project uses that Python through uv.

```sh
cd proto/placer
uv run python -m placer BOARD.kicad_pcb OUT_DIR
uv run python -m placer BOARD.kicad_pcb OUT_DIR --only U401,U2101 --layers 2
uv run pytest
```

Where pcbnew sits elsewhere, `KICAD_PYTHONPATH` names its folder. The input board is read and never written. `OUT_DIR` receives:

| File | Content |
|---|---|
| `BOARD.kicad_pcb` | the board with every block beside the outline, one group per block (`.kicad_pro` and `.kicad_dru` copied alongside) |
| `report.md`, `report.json` | per part: the rule that placed it and its distance to its target; per block: size and escape check; totals against the input placement |
| `layout.png`, `clusters/*.png` | the blocks beside the outline; each block with its 2-layer escape routes |

## How a block is built

Fixed parts (locked, bottom side, logos without pads) stay where they are. Every other part joins one block:

1. Anchors: ICs and modules, connectors, relays, transistors, and other non-passive parts with at least 5 connected pads.
2. Satellites, by the priority cascade (first rule wins; a part claimed by two anchors goes to the stronger relation):

| Rank | Rule | Placed at |
|---|---|---|
| 2 | decoupling | the power pin, smallest value closest, ground pad towards a ground pin |
| 3 | switcher | input cap at VIN and PGND, inductor at SW, bootstrap cap, output cap at the inductor, feedback divider at FB away from SW |
| 4 | crystal | the oscillator pins; load caps at the crystal |
| 5 | ESD | the connector pin, on the board side of the connector |
| 6 | series, pull, pin part | the driving pin |
| 7 | attached, rest | a short net to a block; the rest form small blocks per sheet |

3. Placement: the anchor at the origin; each satellite in cascade order takes the cheapest legal spot on a 0.25 mm grid and four rotations. Legal means no courtyard overlap, nothing over another pin's escape channel, and no net walled off (checked on the escape grid).
4. Escape check: a grid router (track plus clearance pitch, A* with bend and via costs, negotiated congestion) routes each block's nets inside its frame, on the top layer alone and on two layers with vias. Signals route first; ground drops to a pour through a via on two layers. Failing nets are named in the report.

## Tests

`uv run pytest` runs synthetic boards built in code (a buck, an MCU with decoupling, a crystal, a connector with ESD), the router on a fine-pitch QFN and a pcbnew round trip. Boards that are not open source stay outside the repo: `PLACER_BOARDS=a.kicad_pcb:b.kicad_pcb` adds them, each run on a temporary copy.

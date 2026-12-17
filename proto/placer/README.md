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
| `report.md`, `report.json` | per part: the rule that placed it and its distance to its target; per block: size, rows and columns, same-size rows, escape check; totals against the input placement |
| `layout.png`, `clusters/*.png` | the blocks beside the outline; each block with its 2-layer escape routes |

## How a block is built

Fixed parts stay where they are: locked parts, bottom-side parts, logos without pads, and every part already inside the board outline. Only parts outside the outline join blocks (`--all-parts` takes the parts inside it too, to compare with a finished board). An anchor already on the board keeps its spot: its block is built around a copy of it at its board rotation, and the group carries the anchor's courtyard outline and reference on Dwgs.User to drag onto it.

1. Anchors: ICs and modules, connectors, relays, transistors, and other non-passive parts with at least 5 connected pads.
2. Satellites, by the priority cascade (first rule wins; a part claimed by two anchors goes to the stronger relation):

| Rank | Rule | Placed at |
|---|---|---|
| 2 | switcher | inductor at SW first, then the input cap across VIN and PGND, bootstrap cap, output cap at the inductor, feedback divider at FB away from SW |
| 3 | decoupling | the power pin, smallest value closest, ground pad towards a ground pin |
| 4 | crystal | the oscillator pins; load caps at the crystal |
| 5 | ESD | the connector pin, on the board side of the connector |
| 6 | series, pull, pin part | the driving pin |
| 7 | attached, rest | a short net to a block; the rest form small blocks per sheet |

3. Placement: the anchor at the origin; each satellite in cascade order takes the cheapest legal spot on a 0.25 mm grid and four rotations, plus the spots that line it up with parts already placed. Legal means no courtyard overlap, nothing over another pin's escape channel, and no net walled off (checked on the escape grid). The cost is the distance to the target pins, plus:
   - facing: a two-pad part drawn by one pad turns that pad towards its target;
   - alignment: a spot whose centre shares a row or column with a placed part of the same size and orientation (0402 with 0402) costs less, more again when the two abut; any shared centre line or courtyard edge counts a little. Alignment never takes a part past its rule's distance limit;
   - orientation: a turn other than that of the same-size parts within 3 mm costs a little, so each side of an IC keeps one orientation.
4. Escape check: a grid router (track plus clearance pitch, A* with bend and via costs, negotiated congestion) routes each block's nets inside its frame, on the top layer alone and on two layers with vias. Signals route first; ground drops to a pour through a via on two layers. Failing nets are named in the report.

## Tests

`uv run pytest` runs synthetic boards built in code (a buck, an MCU with decoupling, a crystal, a connector with ESD), the router on a fine-pitch QFN and a pcbnew round trip. Boards that are not open source stay outside the repo: `PLACER_BOARDS=a.kicad_pcb:b.kicad_pcb` adds them, each run on a temporary copy.

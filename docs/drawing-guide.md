# Schematic drawing guide

A reviewer who cannot read a sheet quickly misses what is wrong on it. This guide explains how to draw a KiCad schematic sheet that reads at a glance: where the signal enters and leaves, which way power flows, what every part is and why it was chosen. Read it before drawing a new board, or when a review keeps tripping over the same sheets.

The guide goes from the whole sheet down to single wires and words. Each rule comes with its reason and, where better_erc can measure it, the check that does. The `DRAW` checks ([overview](checks/draw/index.md)) cover the drawing, and the `WIRE` checks ([overview](checks/wire/index.md)) cover connectivity hygiene such as labels and flags. Most numbers in this guide are settings with defaults, which a project can change in its [project file](project-file.md).

KiCad names in this guide follow KiCad 10.0; most of it holds for KiCad 8 and 9. [KiCad settings and shortcuts](kicad-tips.md) lists the commands that apply each rule quickly.

## Plan the sheet

### One function per sheet

Each sheet holds one function: the power input, a regulator group, the MCU, one interface. Split a sheet before it gets crowded. A reviewer then checks a sheet against one datasheet in one pass. ([DRAW-18](checks/draw/draw-18.md))

### Paper: A4 or A3, one size per project

Use A4 or A3 landscape, one size for the whole project, and split a function that does not fit an A3. Anything bigger does not print readably on a desk printer. ([DRAW-21](checks/draw/draw-21.md))

### Centre the drawing and fill the sheet

Centre the circuit with even margins, and pick a paper size it fills about half of. Nothing touches the frame or the title block. A circuit in one corner prints small and gets lost. ([DRAW-16](checks/draw/draw-16.md), [DRAW-17](checks/draw/draw-17.md))

### Name sheets by their function

Name a sheet `USB-C input`, not `Sheet1`, and name its file after it. A project of more than three or four sheets starts with an index sheet. The sheet name is the navigator entry, the PDF bookmark and the page title. ([DRAW-25](checks/draw/draw-25.md))

### A title block on every sheet

Every sheet shows the title, revision, date, paper size and company. Set the revision once for the project and show it through `${REVISION}`, since a printed page is read alone. ([DRAW-19](checks/draw/draw-19.md), [DRAW-20](checks/draw/draw-20.md))

Reference a shared drawing sheet from the library rather than copying it into each project, so a change reaches every board. Keep notes about the sheet in a note box, not in the title block's comment fields: those are one short line each.

## Group parts into sections

A sheet's parts fall into groups by function: a filter, a regulator, a clamp. Draw each group as a section, so the reader sees what a group is before working it out from its parts.

1. Leave a clear gap between sections, at least `drawing.section_gap` (10 mm) and more than the gaps inside a section. The gap says where a section ends. ([DRAW-44](checks/draw/draw-44.md))
2. Put a heading above each section's top-left corner that names the function: `DC-DC 3V3`, `Low-pass filter`, `Clamp bus`. ([DRAW-31](checks/draw/draw-31.md))
3. When the section has numbers a reviewer checks first, such as an output voltage, a corner frequency or a trip current, list them in a small Spec note under the heading, one per line.
4. Line sections up: sections side by side share their heading row, and sections stacked share their left edge. ([DRAW-45](checks/draw/draw-45.md))

In this test schematic, `First` and `Second` sit too close together to read as two sections, while `Far off` is clearly apart:

<div class="berc-sheet" markdown>
![Three sections, two of them closer than the section gap](assets/schematics/draw-44_section_gap.svg#only-light){ width="733" }
![Three sections, two of them closer than the section gap](assets/schematics/draw-44_section_gap-dark.svg#only-dark){ width="733" }
</div>

A heading is free text in the default font, 2.54 mm and bold, 2.54 mm above the section's top edge. The checks take any free text at heading size as a heading, bold or not. The Spec note is a note box like any other ([note box geometry](#note-box-geometry)), in the Spec green, right under the section heading. Put the section heading, the Spec heading and the box in one group (KiCad 10 groups), not a group inside a group, so they move together and the checks see the box as the section's.

## Lay out the flow

### Signals run left to right

Put inputs on the left, outputs on the right, and feedback above or below the forward path. The sheet then reads like a sentence, and a missing part in the path stands out. ([DRAW-12](checks/draw/draw-12.md))

### Power flows left to right, from high to low voltage

Put the power input on the left and the rails it makes to the right, in falling voltage. The sheet then reads as the power tree.

### Connectors at the edge, protection beside them

Place a connector at the sheet edge its signals come from, with its TVS, fuse or series resistor right next to it, between the connector and the rest. The reviewer sees at once that every line passes its protection first. ([DRAW-14](checks/draw/draw-14.md))

### Keep the library's orientation

Draw an IC or a multi-pin part the way the library drew it: library symbols put inputs left and outputs right. Rotate two-pin parts freely, and mirror symmetric parts and transistors freely. Mirroring or turning a multi-pin part is still fine when it makes the flow read better, such as a level shifter whose line side faces its connector. The check is a hint only, because the drawer sees the flow better than the tool. ([DRAW-12](checks/draw/draw-12.md))

### Sheet pins: inputs left, outputs right

On a hierarchical sheet symbol, put input pins on the left edge, outputs on the right and power at the top. The parent sheet then reads as signal flow too. ([DRAW-13](checks/draw/draw-13.md))

## Draw power and ground

### Ground points down, supplies point up

Place a ground symbol below its pin pointing down, a positive supply above its pin pointing up, and a negative supply pointing down. The vertical axis then reads as voltage. ([DRAW-1](checks/draw/draw-1.md), [DRAW-2](checks/draw/draw-2.md))

### Power net names: +VOLTAGE_SOURCE { #power-net-names-voltage_source }

Name a power net `+<voltage>_<source or group>`, with `V` as the decimal point. The suffix says where the rail comes from (`LDO`, `BUCK`, `USB`, `IN`, `REF`) or which group it feeds (`MCU`, `ANA`, `ETH`).

Good names: `+3V3_LDO`, `+3V3_BUCK`, `+1V8_REF`, `+5V_USB`, `-5V_CP`, `+VIO_ADJ`. Names to avoid: `VCC`, `V3V3`, `3.3V_A`, `VDD_LDO`. A negative rail carries its `-` sign, and an adjustable rail, having no fixed voltage, is named `+<name>_ADJ`.

The name is all a reader sees at a power symbol. Two 3.3 V rails named `+3V3_x` show they are different nets with the same voltage, and the suffix says which regulator to look at. A name without the voltage sends the reader to the power tree for every pin. A plain `+3V3` is fine on a board with one 3.3 V rail. The ground is one net, `GND`. A side behind an isolation barrier has its own, `GND_<group>`, and the local ground of a single regulator is `AGND`. ([GND-1](checks/gnd/gnd-1.md))

The `+` and the `V` as decimal point are also what better_erc and KiCad's simulator read as a voltage. ([NAME-13](checks/name/name-13.md), [NAME-3](checks/name/name-3.md), [NAME-11](checks/name/name-11.md))

### One power symbol per pin group

Wire the pins of one part that share a rail together with short stubs, and give them one power or ground symbol. A pin group is the pins of that rail next to each other on one side of the body. Twenty ground symbols under one IC are noise: the reader counts symbols instead of seeing that all ground pins go to ground. ([DRAW-30](checks/draw/draw-30.md))

On the left of this part, each grounded pin has its own GND symbol; on the right, the pins are wired together to one:

<div class="berc-sheet" markdown>
![A part with three GND symbols on one pin group, and two pins wired to one symbol](assets/schematics/draw-30_symbols_per_pin_group.svg#only-light){ width="538" }
![A part with three GND symbols on one pin group, and two pins wired to one symbol](assets/schematics/draw-30_symbols_per_pin_group-dark.svg#only-dark){ width="538" }
</div>

Two groups on different sides of a part may each get a symbol, when one shared symbol would need a detour that costs more than the second symbol ([routing](#routing-is-a-weighed-compromise)). Between parts, either drawing is fine: several parts may share one rail wire with one symbol, or each drop to a symbol of its own. A decoupling capacitor always keeps its own symbol.

### Reach a rail with a power symbol, not a long wire

Reach a rail through a power symbol at the part, not a wire across the sheet. A rail wired across a sheet crosses every signal.

### Ladders: one row for ground, one for supplies { #ladders-one-row-for-ground-one-for-supplies-ports-in-columns }

Within a section, put all ground symbols on one row and all supply symbols (with any `PWR_FLAG`) on another. Put input labels or ports in one column on the left and output labels or ports in one column on the right. A ground drop or a supply riser is as long as it needs to be to reach its row, and sections side by side may share the rows. The eye then reads the section as a ladder between two rails, and a symbol out of its row stands out. ([DRAW-36](checks/draw/draw-36.md))

Here the three ground symbols of one section sit at three different heights, and the input labels stand in no common column:

<div class="berc-sheet" markdown>
![A section whose ground symbols are not on one row](assets/schematics/draw-36_section_ladder.svg#only-light){ width="599" }
![A section whose ground symbols are not on one row](assets/schematics/draw-36_section_ladder-dark.svg#only-dark){ width="599" }
</div>

### Decoupling: vertical, next to its pin

Draw a capacitor between a supply and ground vertical, rail end up and ground end down. A row of them then reads at a glance as the rail's decoupling. ([DRAW-35](checks/draw/draw-35.md)) Other parts tied to a rail may lie either way: a pull-up runs from its rail to its signal, and a series ferrite sits in the power path.

Place each decoupling capacitor beside the power pin it serves, in the order of the pins. The layout is placed from the schematic, and capacitors drawn in a pile end up in a pile. ([DRAW-15](checks/draw/draw-15.md))

### Colour the rails by net class

Let the project's net classes colour the power and ground wires, rather than colouring symbols one by one. A `Power` class with the patterns `+*` and `*/+*` (a local rail is `/<sheet>/+3V3_LDO`) then colours every rail named after the rule above, and a `Ground` class colours `GND`. The colour only repeats what the `+` in the name says, so a black and white print loses nothing.

For a rail that must stay on its sheet, such as a simulation bench or a sheet that stands for a board of its own, use a KiCad 10 local power symbol. It keeps per-sheet rails apart without hierarchical labels. [Colours](#neighbours-in-different-colours) gives the colours that keep a symbol and its wire apart.

## Draw wires and junctions

### Everything that connects sits on the 1.27 mm grid

Place symbols, wires, labels and sheet pins on the 1.27 mm (50 mil) grid; use a finer grid only for text and graphics. KiCad connects only coinciding points, and an item half a step off looks connected and is not. ([DRAW-3](checks/draw/draw-3.md), [WIRE-3](checks/wire/wire-3.md))

### Wires are horizontal or vertical

Draw in 90° line mode only. Diagonal wires cross more and miss the grid at joints. ([DRAW-5](checks/draw/draw-5.md))

### No 4-way junctions

Stagger four wires into two T junctions, each with a dot, and turn on KiCad's `four_way_junction` ERC check. A 4-way joint and a crossing differ only by a dot that a print can lose. ([DRAW-4](checks/draw/draw-4.md), [WIRE-15](checks/wire/wire-15.md))

### Avoid crossings

A plain cross never connects. Avoid crossings, and on busy sheets set a hop-over size (KiCad 10, Schematic Setup > Formatting). Each crossing is a place the eye jumps to the wrong wire.

### Never through a symbol, a label or text

A wire over a body looks like a pin connection, and a wire over text makes both unreadable. This holds for a one-pin symbol's own wire too: it ends at the tip of a test point's or mounting hole's pin instead of running through the circle. ([DRAW-7](checks/draw/draw-7.md))

### Pins never join pins

Join two pins through at least 1.27 mm of wire, never pin end on pin end. A pin-on-pin joint is invisible, has nowhere to add a branch, and opens silently when one part is moved. ([DRAW-29](checks/draw/draw-29.md))

### Leave a pin straight

A wire leaves a pin along the pin's own axis for at least `drawing.pin_lead` (1.27 mm) before its first bend, and enters a pin or a power symbol the same way. The pin's direction stays readable, and a corner at a pin end is not mistaken for a junction. ([DRAW-41](checks/draw/draw-41.md))

A test point is the exception. It marks a place on the net where a probe lands, so its tip may touch a wire from any side, at the wire's end or in its middle. Other one-pin symbols, such as a mounting hole or an antenna feed, follow the rule.

### No stray wire pieces

Leave no zero-length or overlapping wires: they make junctions nobody drew. ([DRAW-6](checks/draw/draw-6.md))

### Routing is a weighed compromise

"Avoid crossings", "one symbol per part" and "short wires" pull against each other. Where a tie can be drawn more than one way, better_erc scores each drawing by a cost, and the cheaper one wins. [DRAW-40](checks/draw/draw-40.md) reports a tie when a redraw would save at least `drawing.route.min_saving` (2).

The cost adds up:

- each grid step (2.54 mm) of wire: 1;
- each bend: 2;
- each crossing with another net: 4, or 8 within one grid step of a pin end or a junction, where it reads as a connection;
- each power or ground symbol beyond the first of that rail on the part: 6;
- the detour: 4 per unit of (drawn length / shortest rectilinear length − 1).

Power and ground ties count their bends and detours twice, so a supply goes straight up from its pin and a ground straight down. The drop to a section's [power or ground row](#ladders-one-row-for-ground-one-for-supplies-ports-in-columns) is not a detour.

In this test schematic, three grounded pins on the right run all the way around the part to a ground symbol on the left. A straight drop to a symbol of their own is cheaper:

<div class="berc-sheet" markdown>
![A ground tie that runs around its part](assets/schematics/draw-40_tie_detour.svg#only-light){ width="361" }
![A ground tie that runs around its part](assets/schematics/draw-40_tie_detour-dark.svg#only-dark){ width="361" }
</div>

The weights are settings; [Settings reference](#routing-weights) lists them.

## Labels and hierarchy

### Wires within a section, labels between sections

Use wires inside a section and labels for nets that would cross the sheet. Short wires show the topology, and labels keep long nets from crossing everything.

### The narrowest scope that works

Use local labels on one sheet, hierarchical labels and sheet pins between sheets, and global labels only for nets that are truly everywhere. The scope tells the reader where to look for the other end. ([WIRE-6](checks/wire/wire-6.md), [WIRE-12](checks/wire/wire-12.md), [WIRE-4](checks/wire/wire-4.md))

### Labels lie on their wire

A label sits on a horizontal wire stub, its text lying along that stub, never past its end in the air. Text over its wire says which wire it names; text past the wire end floats next to nothing. ([DRAW-28](checks/draw/draw-28.md))

1. On the left side of a block, put the label at the left end of its stub, left-justified, so the text runs right along the wire toward the block.
2. On the right side, put it at the right end, right-justified, so the text runs left toward the block.
3. Make the stub at least as long as the text plus one grid step, so the text never reaches the pin.
4. A label wanted on a pin or on a joint gets its own stub, joined with a junction dot.

The label ends then line up with the outer edge of each block, and a column of labels reads like a pin list. In this test schematic, `GOOD` lies on its stub, `OFF` hangs off the stub's end, `ONPIN` sits on a pin with no stub of its own, and `LONGNAME` is longer than its stub:

<div class="berc-sheet" markdown>
![Labels on and off their wires](assets/schematics/draw-28_label_off_wire.svg#only-light){ width="639" }
![Labels on and off their wires](assets/schematics/draw-28_label_off_wire-dark.svg#only-dark){ width="639" }
</div>

In KiCad 10, the side a local label's text runs to comes from its justification, not its angle: a label at 0° with `justify right` runs left. Set the justification in the label properties rather than rotating the label, and check it after copying labels from an older sheet.

### Buses for groups of signals that go to many places

Draw a group of related nets that each reach three or more places as a KiCad bus. Examples are an IO expander's port, an I2C or SPI bus shared by several parts, a parallel data bus and DDR. Use a vector name (`D[0..7]`) or a group name with an alias (`{SDA SCL}`), and label every entry. ([DRAW-39](checks/draw/draw-39.md), [WIRE-16](checks/wire/wire-16.md))

One bus line says "these go together to all of these places", where a dozen scattered labels make the reader collect the group by name. Signals that do not travel together get no bus, since a bus of unrelated signals hides them.

Inside a sheet, bring the bus to the parts and wire each member from its entry to its pin. A breakout into labels in a corner, each picked up once beside a part, draws every member twice. ([DRAW-59](checks/draw/draw-59.md))

## Text

### Reference and value horizontal, next to the part

Show the reference and value on every part, horizontal, beside or above the body. After rotating a part, press `O` (Autoplace Fields). Vertical text is read with a tilted head and collides with wires first. ([DRAW-8](checks/draw/draw-8.md), [DRAW-22](checks/draw/draw-22.md)) [`berc place-fields`](place-fields.md) moves fields that overlap something.

A field's angle is relative to its symbol: horizontal text on a part rotated by 90° has a field angle of 90°.

### Text sizes

Nothing is smaller than 1.27 mm, the smallest size that survives an A3 printed on A4. ([DRAW-24](checks/draw/draw-24.md))

| Text | Size | Weight |
|---|---|---|
| fields, labels, pin names, note bodies, table cells | 1.27 mm | normal |
| note box headings | 1.27 mm | bold |
| section headings | 2.54 mm | bold |
| group headings inside a section | 1.905 mm | bold |

### Sentences start with a capital letter

Start each sentence in text boxes, notes, headings and table cells with a capital letter. A line that starts with a net or part name, a unit, a value or code (`.param`, `mA`, `i(V1290)`) stays as it is. A note then reads as a sentence, not as a fragment cut from somewhere. ([DRAW-43](checks/draw/draw-43.md))

### No text over text, a body or a wire

Overlapping text is unreadable and the most common reason a sheet looks messy. ([DRAW-9](checks/draw/draw-9.md))

### Room around everything: clearance margins

Every item keeps a clear margin that nothing else enters: symbol bodies, power and ground symbols, fields and labels. A field 0.3 mm from the next part's pin is read as belonging to it, and a sheet where every gap is the minimum reads as one block. ([DRAW-34](checks/draw/draw-34.md), [DRAW-9](checks/draw/draw-9.md))

Two items are too close when their boxes, each grown by its own margin, overlap. With the defaults, that means two parts closer than 2.54 mm, a field closer than 1.905 mm to another part, or two labels closer than 0.635 mm. A row of ground symbols at 5.08 mm pitch passes.

Some pairs are exempt: a part's own fields and pin names against its own body, a label against the wire it lies on, and a wire against the sheet box whose pin it ends on. By default, parts packed on purpose (a resistor pair at grid pitch, a column of test points) keep only a small packed margin between them; set `drawing.clearance.spacing = "sparse"` to hold them to the full margins. The margins are in the [settings reference](#clearance-margins).

### Neighbours line up exactly, or clearly not

Items near each other that can align share a column or a row exactly: label anchors, power and ground symbols, the vertical wires of ties, part edges and centre lines. "Near" means on the same side of the same part, or within `drawing.align.window` (20.32 mm). ([DRAW-36](checks/draw/draw-36.md), [DRAW-10](checks/draw/draw-10.md))

An offset above zero but under `drawing.align.snap` (5.08 mm) is a near miss and gets fixed. A larger offset reads as deliberate. A step off looks careless and hides what belongs together, while a clear offset reads as a different group. Select the items and use **Align** (KiCad 10).

## Notes

### Notes give the design intent

Write down why a part is there and how its value was found: the divider formula with its result, the filter corner, why this TVS. A value without its calculation gets "fixed" in the next revision. ([DRAW-26](checks/draw/draw-26.md))

Put the numbers of one section in its Spec note. Put reasoning that spans sections, open questions and instructions in a note box next to the section it is about, or in a column of boxes at the edge of the sheet when it concerns the whole sheet.

### Notes live in boxes by kind

Apart from section headings, no text stands loose on a sheet: every note has a kind. A note is a KiCad text box with a bold heading naming its kind and a stroke in the kind's colour. Split a long note into several boxes, one per topic. ([DRAW-32](checks/draw/draw-32.md))

| Kind | Use for | Default stroke colour |
|---|---|---|
| TODO | open work on the sheet | `rgb(0, 131, 143)` teal |
| Information | design intent, how a value was found, how the circuit works | `rgb(110, 110, 110)` grey |
| Caution | a trap for the next designer: do not change to X5R, keep this order | `rgb(167, 118, 1)` amber |
| Debug | test points, jumpers, bring-up and simulation-only setup | `rgb(232, 113, 10)` orange |
| Critical | a mistake here breaks or damages the board | `rgb(210, 40, 70)` crimson |
| Layout | placement and routing instructions for the layout | `rgb(21, 101, 192)` blue |
| Cost | the price of a part, a block or a sheet | none: a prefix or a cost line |
| Ref | a pointer to notes kept elsewhere: `See N4`, `See N12, N14` | `rgb(230, 0, 160)` magenta, dotted |
| Spec | a section's design values, one per line: output voltage, gain, trip current | `rgb(56, 142, 60)` green |

Loose text has no owner and no weight: a reviewer cannot tell a design reason from a forgotten TODO. A box by kind says at a glance what a text is and how much it matters, and the layout engineer reads the blue boxes and nothing else.

A short note can carry its kind in a prefix instead of a box colour. The first word of its text, followed by a colon, names the kind: `TODO:`, `Information:` or `Info:`, `Caution:`, `Debug:`, `Critical:`, `Layout:`, `Cost:`, `Ref:`, `Spec:`, in any case. A prefix works on free text, such as `Debug: J3 shorts the boot pin`, and on a box of any colour. Two kinds need no prefix at all: a cost line (`$0.19 @25 · $0.12 @1k`) is a Cost note, and a text that starts with `See` and note numbers (`See N4`) is a Ref note.

In this test schematic, `A loose remark` and the two text lines below it are free text, and `No kind at all` is a box of no kind's colour:

<div class="berc-sheet" markdown>
![Free text and note boxes of known and unknown kinds](assets/schematics/draw-32_free_text.svg#only-light){ width="846" }
![Free text and note boxes of known and unknown kinds](assets/schematics/draw-32_free_text-dark.svg#only-dark){ width="846" }
</div>

The table's colours are only the fallback. A project sets its own colours by drawing them: a legend sheet with one text box per kind, each box's whole text the kind's name (`Caution` or `Caution:`) and its stroke the kind's colour. better_erc reads the legend from whichever sheet holds it. The setting `drawing.note.colour.<kind>` in the project file overrides both, for a project that cannot add a legend sheet. Each run that checks notes says in its notes where the colours came from.

The box geometry is in the [settings reference](#note-box-geometry).

### Note boxes are lists and tables, not paragraphs

A note box has a short lead line, then numbered or bulleted items, one fact each. Write each item in short complete sentences of at most `drawing.note.item_words` (15) words, and put parameters and part lists in a table. Split chains of colons, semicolons and brackets into items. A stream of clauses is hard to read and harder to check; a list shows each fact and each gap. ([DRAW-47](checks/draw/draw-47.md), [DRAW-33](checks/draw/draw-33.md))

| Bad | Good |
|---|---|
| SLESD8D15C at the connector, R1213 680 R anti-surge, BAT54S: upper diode to a clamp bus held at ~3.15 V by an ATL431 (self-powered by the fault, not tied to +3V3); R1215 100 R ... | A 12 V fault on the line is clamped. 1. The fault itself powers the clamp bus. 2. The clamp bus is not tied to +3V3. |

### A note about a part points at it

A note box about a particular part or block draws a leader to it, so the reader sees which part it means without matching references by eye. ([DRAW-37](checks/draw/draw-37.md), [DRAW-38](checks/draw/draw-38.md), [DRAW-46](checks/draw/draw-46.md))

- The leader is a dotted line in leader purple `rgb(142, 92, 205)`, 0.1524 mm wide, with an arrowhead at the target.
- It bends in orthogonal or 45° segments around wires, parts, labels and text, never through them.
- Into a small part (R, C, diode, TVS, 2 to 4 pins), the last segment is a 45° diagonal aimed at the centre of the body. Its tip stops `drawing.leader.clear` (0.635 mm) before the outline, so the part never clips the head.
- A block pointed at gets its own dotted rectangle in the same purple around it.

KiCad 10 has no arrowheads on lines. Draw the head as a small filled triangle (a closed polyline 1.27 mm long and 0.9 mm wide, filled with the stroke colour) and group it with the line and the box.

### Tables, not lumps of text

Values that line up in rows and columns, such as pin options, a parameter sweep or a configuration matrix, go in a KiCad table (Place > Table, KiCad 8 and later). A text block padded with spaces does not stay aligned in every font and every PDF. ([DRAW-33](checks/draw/draw-33.md))

## Parts

### Unused pins get a no-connect flag

Flag an unused pin with a no-connect, but only after the datasheet allows it. The flag records that the pin is open on purpose. ([WIRE-8](checks/wire/wire-8.md))

### DNP is an attribute

Set the DNP attribute and keep the real value. A part whose value reads "DNP" is still bought and placed. ([DRAW-23](checks/draw/draw-23.md), [BOM-13](checks/bom/bom-13.md))

### Multi-unit parts: units near their circuit, power unit placed

Place each unit near its circuit and always place the power unit. An unplaced unit leaves inputs floating and hides the rail. ([LIB-14](checks/lib/lib-14.md), [LIB-13](checks/lib/lib-13.md))

### Simulation-only parts are drawn apart

Ammeters (0 V sources), fault sources, switches and behavioural models that exist only for the simulator get their own symbols. They sit together at the edge of their section or in a Debug box's area, so a reader sees at a glance which parts are the circuit and which the test bench. An ammeter is drawn as a circle with an arrow from `+` to `-`, the direction of positive current, not as a battery.

Exclude them from the BOM (`in_bom no`) but keep them on the board (`on_board yes`). KiCad's XML netlist drops off-board parts, and a simulation driver that maps references through it then loses them.

### Simulation cases and directives

A project simulated case by case lists every case on its first sheet in one KiCad table. Each row is one case, named exactly as in the simulation files and output, with the outside state (fault voltage, source, plug-in time), the inside state (powered or not, pins driving or high-impedance), what the case tests and which sheets run it. Generate the table rather than typing it, so sheets and simulation output map one to one.

SPICE directives (`.param`, `.tran`, `.options`) go in text boxes with *exclude from simulation* off, one box per group of meaning (fault source, target, rails, controls, timing) under a group heading. A second box, flush to its right, explains each line on the same line. KiCad reads directives from text and text boxes, not from table cells, which is why the explanation is a box beside it rather than a table column.

## Colour and print

### Colour adds, never carries meaning alone

Keep the theme's colours for wires, labels and text. Set a colour by hand only where a name or a heading already says the same, as the note box kinds do. Black and white prints, other themes and colour-blind readers lose colour. ([DRAW-27](checks/draw/draw-27.md))

### Neighbours in different colours

Every pair of items that touch must be told apart at a glance: a wire and the pin it ends on, a wire and its power or ground symbol, a wire and its label. Where a pin and its wire are the same grey, the reader cannot see where the part ends. ([DRAW-42](checks/draw/draw-42.md))

The two colours of a touching pair differ by at least `drawing.colour.pair_min` (CIEDE2000, 20) on both the light and the dark theme. A colour that is the same in both themes, as net class and library colours are, keeps a contrast of 3:1 on each background. The [colour reference](#a-colour-set-that-passes) gives a set that passes.

### Check the PDF before a review

Plot to PDF with the drawing sheet, and read it at 100 % and printed in black and white. The PDF is what reviewers and assemblers see.

## Settings reference

### Clearance margins

| Setting | Default | Margin around |
|---|---|---|
| `drawing.clearance.part` | 1.27 mm | a symbol's body and its pins |
| `drawing.clearance.power` | 1.27 mm | a power or ground symbol and its name |
| `drawing.clearance.text` | 0.635 mm | a field, a label, a pin name or number, a note box |
| `drawing.clearance.packed` | 0.127 mm | a part's body, pins and fields against another part's, in tight spacing |

Two texts share one margin, the larger of theirs, and a power symbol counts as text, since its box is mostly its name. `drawing.clearance.spacing` is `tight` (default) or `sparse`.

### Routing weights

| Term | Setting | Default | Counts |
|---|---|---|---|
| length | `drawing.route.w_len` | 1 | per grid step (2.54 mm) of wire |
| bend | `drawing.route.w_bend` | 2 | per bend |
| crossing | `drawing.route.w_cross` | 4 | per crossing with another net |
| crossing near a pin or junction | `drawing.route.w_cross_near` | 8 | instead of `w_cross`, within one grid step of a pin end or a junction |
| extra symbol | `drawing.route.w_symbol` | 6 | per power or ground symbol beyond the first of that rail on the part |
| detour | `drawing.route.w_detour` | 4 | per unit of (drawn length / Manhattan length − 1) |

`drawing.route.k_power` and `drawing.route.k_ground` (2 each) multiply the bends and detours of power and ground ties, `drawing.route.k_signal` (1) those of signals. The Manhattan length of a tie is the half-perimeter of the box around its pins and symbol.

### Note box geometry

Each note box is a group of two items:

- **Heading**: free text, the kind's name (`Caution`, optionally `Caution: back-feed`), default font, 1.27 mm, bold, in the kind's colour, justified left top, inset 0.95 mm from the box's top-left corner.
- **Body**: a text box, default font, 1.27 mm, normal, theme text colour, justified left top, no fill, the kind's stroke (0.1524 mm dashed; 0.254 mm for Critical and Layout; dotted for Ref), margins 0.95 mm with 3.2 mm at the top to leave room for the heading. Width and height are on the 1.27 mm grid.

No item names a font face: everything uses the default font, so one setting changes the whole sheet. In KiCad 10 that setting is `appearance.default_font` in the user's `eeschema.json` (Preferences > Schematic Editor > Display Options > Default font), and `kicad-cli` reads it too. A computer without it plots the stroke font, so size the boxes for the wider stroke font. better_erc measures text in the same default font, or in `drawing.font` when the project sets it.

Every default note colour keeps at least 3:1 contrast on white (the PDF) and on a near-black dark theme background, `rgb(15, 15, 16)`.

### A colour set that passes

| Item | Where it is set | Light theme | Dark theme |
|---|---|---|---|
| wire | theme `wire` | `rgb(90, 90, 90)` | `rgb(154, 154, 154)` |
| pin | theme `pin` | `rgb(150, 108, 0)` gold | `rgb(232, 196, 82)` gold |
| ground wire | net class Ground | `rgb(0, 115, 30)` | same |
| ground symbol | the ground symbol's library colour | `rgb(60, 170, 24)` | same |
| power wire | net class Power | `rgb(175, 50, 10)` | same |
| power symbol | the supply symbols' library colour, `PWR_FLAG` | `rgb(232, 113, 10)` | same |

The pin is gold, clear of the wire, the symbol outline and the Critical box red. A rail's symbol is the lighter member of its colour family and its wires the darker one, so the long runs stay calm and the symbols stand out.

## Sources

The rules above follow these published conventions where one exists.

- **KiCad** · *Schematic Editor* manual, 10.0: grid, aligning, formatting, hop-overs, text variables, plotting. [docs.kicad.org/10.0/en/eeschema/eeschema.html](https://docs.kicad.org/10.0/en/eeschema/eeschema.html)
- **KiCad source** · KiCad 10.0 source, `eeschema/tools/sch_actions.cpp` (command names and default hotkeys), `eeschema/tools/sch_align_tool.cpp`, `common/settings/app_settings.cpp` (grids), `eeschema/default_values.h` (formatting defaults), `eeschema/erc/erc_settings.cpp` (ERC defaults). [gitlab.com/kicad/code/kicad](https://gitlab.com/kicad/code/kicad/-/tree/10.0/eeschema)
- **KiCad 10 release** · *KiCad 10.0.0 Released* (hop-overs, variants, local power symbols, groups). [kicad.org/blog/2026/03/Version-10.0.0-Released](https://www.kicad.org/blog/2026/03/Version-10.0.0-Released/)
- **KLC** · KiCad Library Conventions, symbol rules S3 (general), S4 (pins), S6 (fields), S7 (power symbols). [klc.kicad.org](https://klc.kicad.org/), source [gitlab.com/kicad/libraries/klc](https://gitlab.com/kicad/libraries/klc)
- **IEC 61082-1** · *Preparation of documents used in electrotechnology, Part 1: Rules*, ed. 3 (2014): flow of energy and signal (7.1.1), connecting lines, joining and crossing (7.1.3), spacing of lines, reference designations at the symbol (7.1.6), title block (annex B). Paywalled; the section list is from the publisher's preview. [webstore.iec.ch/publication/10551](https://webstore.iec.ch/publication/10551)
- **IEEE 315** · IEEE 315-1975 / ANSI Y32.2-1975, *Graphic Symbols for Electrical and Electronics Diagrams*; IEC 60617 is the international symbol set. [standards.ieee.org/ieee/315/6396](https://standards.ieee.org/ieee/315/6396/)
- **Wikipedia** · *Circuit diagram*: left to right and top to bottom, positive supplies at the top, grounds and negative supplies at the bottom, 4-way connections staggered into two T junctions. [en.wikipedia.org/wiki/Circuit_diagram](https://en.wikipedia.org/wiki/Circuit_diagram)
- **AoE** · Horowitz and Hill, *The Art of Electronics*, rules for good schematics (as kept by the xcircuit project). [xcircuit.sourceforge.net/goodschem/goodschem.html](https://xcircuit.sourceforge.net/goodschem/goodschem.html)
- **EMA** · EMA Design Automation, *Schematic Guidelines Checklist* (2021). [ema-eda.com (PDF)](https://ema-eda.com/wp-content/uploads/2025/04/2021SchematicGuidelines_Checklist.pdf)
- **Altium** · Altium, *Easy Schematics Creation for Elegance and Readability*. [resources.altium.com](https://resources.altium.com/p/creating-elegant-and-readable-schematics)
- **Hack Club** · Hack Club Hardware Codex, *Schematic practices*. [hwdocs.hackclub.dev](https://hwdocs.hackclub.dev/user-contrib-guides/schematic-practices/)
- **KiCad forum** · *Best practices: pin-on-pin connection, junction dots*. [forum.kicad.info/t/13882](https://forum.kicad.info/t/best-practices-pin-on-pin-connection-junctions-dots/13882)

The house conventions in this guide (sections, note kinds, label justification, clearance margins) were checked against a private set of 157 production sheets, where most of the simple rules, such as ground down, supplies up and the 1.27 mm grid, already held on nearly every sheet.

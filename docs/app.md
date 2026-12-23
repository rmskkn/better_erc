# The better_erc app

`better_erc` is the desktop app. It shows what a design is made of and what the checks say about it: the parts, the nets, the rails, the buses, and the findings. It reads the same files as `berc`, and it reads them again when you save them in KiCad.

## Open a design

Start the app with a design, such as `better_erc board.kicad_pro`, or choose *File → Open*. A `berc.toml` opens the design that it belongs to. The app also reads netlists of Altium and OrCAD.

Each open design is a **project** with a tab at the top of the window. A click on a tab brings its project to the front. The app opens the same projects again at the next start.

## Pages and their panels

A **page** shows one side of the design. The icons at the left edge of the window choose the page. Many pages have a **panel** beside the icons. It lists the groups of the page with their counts, such as the findings of each check. A click on a group filters the page, and a second click shows everything again.

A dash in place of a count means that the count is not known. The hover text gives the reason. The app never shows an unknown value as zero.

A part or net that you select on one page is selected on all of them. The inspector at the right shows its details and where each value comes from.

| Page | What it shows | Groups in its panel |
|---|---|---|
| Findings | what the checks report | severity, check, and sheet |
| Parts | every part with its value and order code | kinds of parts, and the parts that are not fitted |
| Nets | every net with its pins and its class | rails and grounds, nets with one pin, unnamed nets, and net classes |
| Power | sources, converters, rails, and loads as a diagram | the rails with their voltage and state |
| Boards | the boards and how their connectors join | the boards with the number of their links |
| Buses | I2C buses and other interfaces | the I2C buses by name, the other interfaces by kind |
| MCU pins | each pin of a controller with its function and its conflicts | the controllers with the number of their conflicts |
| Calculations | the figures of circuits, as [Calculations](calculations.md) describes them | none |
| Compare | what changed since an older revision | nets, parts, and BOM lines |
| Review | the nets and parts that a person has approved or rejected | the verdicts |

A finding about several sheets counts on each of them. The panel does not count waived findings, but a line under the groups says how many there are.

### Findings that belong together

One mistake often causes several findings. The Findings page shows such a consequence under its cause, on a line that starts with "leads to". The cause takes the highest severity among them, and the open finding states its own severity as well. A consequence is not counted a second time. [When one mistake causes several findings](start.md#when-one-mistake-causes-several-findings) explains the rule.

Similar findings are one entry that names every part and net concerned. A click on one of them selects that finding.

### Groups of nets and controllers

The group of nets with one pin counts pins over all linked boards. It has the pins that are left open and the nets that go nowhere. The unnamed nets are those that no label and no power symbol names.

In the panel of the MCU pins page, a conflict is a finding about the boot pins or about the function of a pin. A click on a controller shows its pins, also when it has no conflicts. When a reload takes that controller away, the page says so, and "Clear the filter" shows the first controller again.

## Choose a power state

A **power state** says which rails are on. "Everything on" is one state, and "the battery is unplugged" can be another. The list at the right of the top bar chooses the state of each project, and all pages follow it.

The app finds some states in the schematic, such as a switch that is off. To name one of your own, choose "New state…". Tick the rails that are off, and type the voltage of those that differ. The app writes the state to the [project file](project-file.md), where you can also edit it. The "Edit" button beside such a state changes or removes it.

## Change the project file from the app

The app never changes the schematic. Some of its controls write to the project file, and they keep the comments and the order of that file:

- The inspector sets the voltage of a net.
- The Findings page [waives a finding](waivers.md#waive-a-finding-in-the-app).
- The top bar names a power state.
- The panel of the Boards page links a connector to one of another open project.

When the project file changed on the disk in the meantime, the app writes nothing and says so. It then reads the file again.

### Link two open projects

A carrier board and the module that plugs into it are often two KiCad projects. Link them to follow a net from one board to the other:

1. Open both projects, and bring the host board to the front. The link goes into its project file.
2. Go to the Boards page. In its panel, choose the other project and one connector of each board.
3. Choose "Link boards". The hover text of the button shows what it writes.

A connector that already has a link is off, and its hover text says why.

## Interfaces on the Buses page

The I2C buses have a view with their addresses, pull-ups, and devices. The other view lists the interfaces of 16 more kinds, among them SPI, UART, CAN, USB, and the debug port.

better_erc recognises an interface by the names of nets and pins, by the kind of its parts, and by what the ports of a controller are after a reset. Each line says which of them it was. A line continues through series resistors, ferrite beads, chokes, fuses, and closed jumpers. It stops at level translators, isolators, buffers, and analog switches.

Signals are named from the side of the controller, so the `TXD` pin of a GPS module is on the line `RX`. The page states the termination of CAN and RS-485 buses. A termination behind a switch, an open jumper, a transistor, or a relay is unknown, and the reason names the parts.

A group of nets with too few lines for an interface, such as a lone reference clock, becomes a note instead.

## Follow a signal

The Signal trace page shows the way of a signal from a net or a pin through resistors, switches, level translators, and connectors to the pins at its ends, also on linked boards.

The field "Find a net or a pin" starts a trace. It searches every open design as you type:

- A net by its name, such as `scl`
- A part, such as `U3`, for all its pins
- A pin by its number or its name, such as `U3.14` or `sda`; several words narrow the list, as in `u3 sda`

Signals come first. Supplies and unconnected pins are at the end and cannot be chosen, and their hover text says why. A net or pin that you select on another page starts a trace too.

In the diagram, a click selects a net or a pin, and a double click starts the trace there. "Back" returns to the trace before.

## Compare with an older revision

The Compare page shows what changed in the design since another revision: the nets, the parts, and the lines of the bill of materials (BOM). Use it before you order boards again, to see that only the intended changes are in.

Type a commit, a branch, or a tag of the design's git repository, and press Enter. The "Last commit" button compares your files with the last commit. "File…" and "Folder…" compare with another design. The app reads a git revision from the repository and does not touch your files.

| Change | What it means |
|---|---|
| Added, removed | Only one of the revisions has it. |
| Renamed | The net has the same pins under another name. |
| Changed | The name is the same, but the pins or fields differ. |

A BOM line shows only when the number of its parts changed. A part whose designator changed shows as one part removed and one added. "Read again" reads both revisions again, for example after a branch has moved.

The page compares the project's own board, not the boards linked to it.

## Review a design

The Review page takes you through a design net by net or part by part. Open an item to see its interfaces, its findings, and its pins. Then approve it, reject it, or leave a comment for a colleague. The page then opens the next item.

A verdict holds only for what you looked at. When the pins of a net change, the net loses its verdict and moves to the group "Changed since". The same happens to a part when its value or the net of one of its pins changes. The page still shows the old verdict with its day.

The verdicts are in the file `NAME.review.toml` beside the project file. Commit it with the design, so that everyone sees the state of the review.

# Reviewing footprints in berc-footprints

`berc-footprints` is the desktop app where a footprint is compared with its datasheet. It draws the footprint over the datasheet's land pattern at the drawing's scale, so a pad that is too small, too far out or missing shows at a glance. When the footprint matches, Accept records the review in the part source, as [`berc fp accept`](footprint-review.md#recording-a-review) does.

Use it for the review step of [Footprint review](footprint-review.md): `berc fp todo` says what to review, `berc-footprints` does the review, and `berc fp check` confirms the board.

## Before you start

Accept needs a part source: a file in the parts snapshot's shape where reviews are recorded. Set it under Settings, Review record: part source. Without it the app still draws and measures, but Accept is off and says so.

Start it with `berc-footprints`, with what to review as its argument: `berc-footprints board.kicad_pro`. *File → Open* takes the same files. Without an argument it goes on with the last review. The review is nine steps; the keys named below are the defaults, collected in [Keys](#keys) at the end.

## 1. Pick what to review

Open one of two kinds of list:

- **A board or project** (`.kicad_pcb`, `.kicad_pro`, `.kicad_sch`): one row per footprint hash and family or MPN, as `berc fp todo` lists them, the ones to review first.
- **A symbol library** (a `.kicad_sym`, a `.kicad_symdir` folder, or a nickname from the `sym-lib-table`): one row per symbol, judged as `berc fp check --lib` judges them against the part source.

Each row shows its status: changed, uncovered, partial, ok, unknown MPN, no MPN, missing or no footprint. A row also lists the part source's reviews that name it (what each was made against, its MPNs, current or of an earlier hash) and the MPNs no review covers yet. Next to review (N) steps to the next row that needs one.

### What a board row opens

A board row opens the library footprint its review is of, drawn with the library's own margins, because that is what the review covers. A footprint whose library file is not found opens as its first reference places it, marked as reviewed as placed.

A note above the canvas says which footprint is shown. It also names what is not part of the review: the board setup's mask and paste margins, a board that places a different footprint than the symbol's `Footprint` field names, and each board copy that differs from its library footprint.

### What a library row opens

A library row opens the library footprint its `Footprint` field names, found through the project's or the global `fp-lib-table`. A symbol that sets no footprint, or whose symbol or footprint is not found, is refused with the reason.

## 2. Open the datasheet

The app finds the datasheet in this order:

1. The symbol's `Datasheet` field, when it names a local file.
2. A search of the local document library: a command (a setting) is run with the datasheet's file name, a part name from its web address, the `Mpn` fields or the value, until one finds something. The command prints a JSON list of `{"path": ..., "page": ...}`.
3. Open PDF, to pick a file by hand.

The search results are listed in a panel of their own. For a symbol just picked, the first one opens by itself; picking another symbol opens its datasheet, or closes the last one when it has none.

### A row that was reviewed before

A row whose review recorded its datasheet opens that PDF first, with the view the review was made in: the page, the scale and the footprint's placement. The PDF is found in the document library by its content hash, else by its document number. A review of an earlier hash of the footprint is marked as such, and so is a recorded PDF the library does not have.

The document library's catalogue comes from mx3's document library (`/lib/docs`). Each file is known by its hash and document number, and found on disk through this computer's library folders (`MX3_LIB_ROOTS`).

### Datasheets by MPN

A symbol with `Mpn` fields gets a table, Datasheets by MPN, at the top of the Datasheet section. It shows each MPN, the library document that covers it, how that was found, and its review state: reviewed, reviewed elsewhere (on another document), stale (only a review of an earlier hash covers it), or not yet.

Which document covers an MPN is the document library's answer (mx3's `/lib/by_mpn`), not better_erc's. One series or catalogue file may cover several MPNs, so the symbol needs no extra `Datasheet2` fields. Each MPN is asked once per session.

Clicking a document opens it with the view of its review, else the page search runs. An MPN without a document says why, and its Fetch button runs a command (setting `library_fetch`, `mx3 lib fetch --mpn` by default) with the MPN, then asks again.

### Finding the page

The page search goes to the page with the land pattern, found by words such as "recommended land pattern" (setting `page_search_words`). The pages it found are listed to pick from. F shows the page at the view's full width.

## 3. Set the scale

The footprint can only be laid over the drawing once the app knows the drawing's scale. Measure one dimension of the drawing with the ruler:

1. Press R with the pointer at one end of a dimension, and R again at the other end. You can also pick Scale on the mode bar and drag along the dimension.
2. Press Z to zoom in on the first end and place it exactly with a click or a drag; Z again does the same for the other end.
3. Press D to take the number the drawing prints between the ruler's ends, or press S, type the length in millimetres and press Enter.

With the snapping and the printed number, the whole step is often F, R, R, D. A page that states its own scale (`SCALE: 20X`) offers it as a button; check it with the ruler. Once the scale is set, the mode goes back to Move.

### How the ruler snaps

The ruler snaps level: horizontal or vertical, whichever of dx and dy is larger. Hold Shift, or turn the setting `ruler_snap` off, for any angle.

The ends snap to the drawing's own lines, read from the PDF's vector paths: within 10 screen pixels (setting `line_snap_px`, 0 for never) to a line's end or two lines crossing, else onto the nearest line. On a level ruler each coordinate snaps on its own, so on a horizontal ruler an end takes the x of the extension line beside it. Thin filled rectangles and the edges of filled shapes count as lines.

Where an end would snap shows at the pointer before it is placed: the lines in orange, a square on an end, a cross on a crossing, a ring on a line. Hold Alt to place an end exactly where the pointer is.

The number the dimension prints between the ruler's ends is read from the page's text, outlined, and offered as a chip beside the ruler's length (`2.00 mm · D`). S opens a box in the middle of the canvas for the length; Esc leaves it without setting a scale. The side panel's field and Set scale button do the same by mouse.

## 4. Lay the footprint on the drawing

In the Move mode (M), drag the footprint over the drawing's pads:

- the arrow keys nudge it, ten times as far with Shift;
- T or the ⟲ 90° button turns it, or turn it by an angle;
- X mirrors it, for a drawing seen from below;
- a double click puts the footprint's origin under the pointer, a double right click the 3D model's origin.

While the footprint moves, its centre snaps to the drawing's lines as the ruler's ends do (`.` switches this, Alt held frees it).

### Seeing both the footprint and the drawing

Opacity, Blink (B) and Invert page (I, white-ish on black) help to see both layers. The blend mode decides how the footprint mixes with the page:

| Blend mode | What it shows |
|---|---|
| Normal | the footprint over the page by its opacity |
| Multiply | the drawing's lines stay dark through the footprint |
| Screen | light shapes on a dark page stay light |
| Difference | with white copper, white paper under a pad goes black: a footprint that covers the drawing's pads exactly leaves no light edge, and a pad that misses shows light |

Inverting the page keeps these meanings.

### Copper, mask and paste views

Three views show what the board makes on one layer, one at a time; C cycles through them. Each view is filled in its own colour:

- **Copper**: the pads' copper, the copper graphics and the package's vias, in red.
- **Mask**: the mask openings only, each pad's by its margin, and the mask graphics, in pink.
- **Paste**: the paste apertures only, such as the windows of a split exposed pad, in grey.

Holes and pad numbers are drawn over every view. The margins are the pad's own, else the footprint's, else the open board's design settings (`pad_to_mask_clearance`, `pad_to_paste_clearance` and its ratio).

A package's vias are round plated pads without a number of their own, such as thermal vias in an exposed pad. They are part of the review hash, as the pads they are.

Checkboxes show or hide Back pads, Courtyard, Fab, Silk and Board edge. The colours are settings only, with no picker in the window.

### Moving around the page

Scroll zooms at the pointer, the right or middle button pans, and Page Up and Page Down turn pages. A help line under the canvas names the keys of the current mode.

## 5. Measure and write notes

A bar above the canvas shows the modes, each with its key; the active one is highlighted and named first in the help line. Esc, M or a mode's own key again go back to Move.

| Mode | Key | The ruler snaps to |
|---|---|---|
| Move | M | (no ruler: the drag moves the footprint) |
| Scale | R | the drawing's lines; sets the scale |
| Measure PDF | E | the drawing's lines |
| Measure footprint | G | the pads' centres and, on rectangular pads, the middle of each side |
| Measure across | Y | the footprint or the drawing, whichever is nearer; Ctrl takes the other |

A measuring ruler shows its length with dx and dy. When you let it go, its length goes into the review note as `M1 = 1.234 mm`; moving an end changes that value, and a new ruler is `M2`. The next note counts from M1 again.

### Writing the note

The note field sits above the canvas. Enter over the canvas gives it the keyboard, and Enter in it (or Add) appends the note to the notes file.

The notes file is Markdown, one section per note with the symbol, the footprint, the datasheet and its page, the time (UTC) and the text. It is `footprint-review-notes.md` beside the project or library under review by default (setting `notes_file`; an absolute path puts it anywhere).

The note names the datasheet as the document library names it, through a command (setting `library_name`, `tpm lib open --json` by default) that prints a JSON list of `{"path", "value", "doc_no", "doc_rev"}`. Where the document number and revision are known, the note uses them, so the reference still finds the file after a rename or a move.

## 6. Save pieces of the drawing as DXF

The Select mode (V) picks pieces of the datasheet's drawing as the PDF draws them: a line, a polyline, an arc or curve, a closed shape.

- A click picks the piece under the pointer (inside a filled shape counts); a second click drops it; a click on nothing drops them all.
- A drag selects what lies wholly inside its box; Shift adds to the selection.
- The selected pieces are drawn in cyan; the one a click would pick is a lighter cyan.

Save DXF (W) writes them as `<symbol>-p<page>-<n>.dxf` beside the notes file and adds a line to the note that names it. The DXF is in the footprint's millimetres, so KiCad's footprint editor, File → Import → Graphics at 0, 0, drops the drawing in place over the pads.

The file is R12 ASCII (LINE, ARC, CIRCLE, POLYLINE) with comment lines naming the symbol, the footprint and the page. Curves become arcs and circles where they follow a circle within the DXF curve tolerance (setting `dxf_tolerance_mm`, 0.005 mm), else straight pieces within it. Save stays disabled, and says why, until something is selected, the scale is set on the page shown and a footprint is shown.

## 7. Look at the 3D model

The 3D key (3) swaps the canvas between the page and the footprint's 3D model. The STEP files of its `(model ...)` entries are found, read and placed as [`berc fp model`](footprint-review.md#checking-3d-models-against-the-footprint) does: on a 1.6 mm board whose top is z 0, with the front pads' copper on it.

Drag turns the model, the right or middle button pans and the wheel zooms at the pointer. A double click turns about the point under it, and a right click gives the preset views. X-ray (U) makes the model see-through with its hidden edges drawn.

### Measuring the model

Measure model (O) measures on the faces and edges as the STEP file writes them, not on triangles. Click a face or an edge, then another:

- two parallel planes give their distance, two planes at an angle the angle;
- two cylinders, holes or circles give the distance of their axes (a pin pitch);
- a plane and an axis parallel to it give the axis' height, a plane and anything else the point's height over it;
- the same cylinder or circle twice gives its diameter, the same edge twice its length;
- anything else gives the straight distance.

The result goes into the review note as `M3 = 1.270 mm (pitch, axis to axis)`, numbered with the rulers' measurements. What is under the pointer shows at the top of the view (`pad 2: plane facing +Z at z 0.035 mm`). The side panel's 3D model section names each file with its parts, faces, size, height and what could not be read.

## 8. Hold the model's views against the drawing

The model's six views (top, bottom, front, back, left and right) can be drawn over the datasheet at the page's scale, to compare with the package drawing. Each is the model's silhouette filled in its colour, with the edges seen from that side. The top view lies as the footprint does, the side views stand on the board's line through the origin, and the bottom view is mirrored as a package drawing's is.

K shows the next view: the top view first, on the footprint, the others in the middle of the canvas. L switches the model over the page between these flat views and the shaded 3D model.

### Moving a view

There is nothing to pick first. The arrow keys, T, X, B, the SpaceMouse and the Placement section act on what the pointer is over (the footprint, a view, the 3D model), else on what it was last over, which the canvas marks with a dashed outline. Where two overlap, the one the pointer came from wins; H hides the footprint and J the model, and holding Space shows the page alone.

A right click on the model opens Add projection, which adds the side picked under the pointer; one side may be shown more than once. On a view the same menu also removes it. Each view keeps its own place, and the projections are saved with the row's view.

The side panel's Model views section adds or removes each side and sets the views' blend mode, opacity and blink. Measure footprint (G) snaps to the views' outline corners and edge ends too, so a model dimension can be measured on the page.

## 9. Accept the review

When the footprint matches the drawing, Accept (A) records a review of its hash in the part source. For a board row it also refreshes the project's parts snapshot. The list is read again and the row shows as reviewed.

Accept first asks which MPNs this datasheet covers, and for each whether alone or its whole family. A board row's MPNs share one cover, all ticked. A library row ticks the MPNs found in the PDF's text and those a review on this datasheet covers. The question shows what would be recorded: the part source, what the review covers, the references and the MPNs left out.

Enter (or Record) records; Esc (or Cancel) records nothing. The app then names the review and the snapshot refreshed, copies the hash to the clipboard and keeps the review in its list.

The review records where it was made: the datasheet by content hash, document number and revision, the page, the scale, the footprint's placement, the review note, the reviewer (setting `reviewer`, else the login name) and the day.

### Setting the symbol's Footprint field

When the board places a different footprint than the symbol's `Footprint` field for every reference, a checkbox offers to set the field to the placed one, showing both. Checked, it writes what `berc fp accept --footprint` writes and lists the files.

It warns, per file, when KiCad may overwrite that write on its next save: a file with a held KiCad lock file beside it (`~name.kicad_sch.lck`). A lock from this computer is held while a KiCad runs here; one from another computer always counts; an empty one is stale.

### When Accept is disabled

Accept stays disabled, and says why, until a row with MPNs and a footprint is picked, a part source is set, a datasheet is open and the scale is set on the page shown.

Each datasheet keeps its own view of the row (page, zoom, scale, placements, ruler, note), saved with the review. Opening another datasheet and coming back finds the first as it was left.

## Previewing a footprint alone

Open a footprint alone (a `.kicad_mod`), or pick one from a board's footprint list, to preview it. It is drawn over the datasheet the same way, but there is no symbol to record the review for, so Accept is disabled and says so. A board footprint shows its library file, and the tab says whether the board copy is the same or what it differs in.

## When files change on disk

The app shows the files as they are on disk. It watches every file it read: the board and its schematics, the library tables, the symbol libraries, the footprint files, the 3D models and the datasheet.

A file saved in KiCad or another editor is read again once it stays quiet for a moment. Reload (F5, or the button under the Open buttons) reads everything again, and a line beside it says what was read and when.

A reload keeps the view: the page, the scale, the footprint's placement, the 3D camera and the list's filter. The review status follows the files, so a footprint changed since its review shows as changed. A file counts as changed only when its content changed, so what Accept writes reloads nothing.

## With a SpaceMouse

A 3Dconnexion SpaceMouse drives the review through [spacenavd](https://spacenav.sourceforge.net/), the free driver; install your distribution's spacenavd package and enable its service. The app reads spacenavd's socket itself ([ve_spacemouse](https://github.com/vhrdtech/vhrd_egui), pure Rust), so the device is not needed to build or run the app.

- **The puck moves the page.** Slide it and the page follows the hand; lift it and the page moves up; push it away to zoom out about the pointer, pull it towards you to zoom in. P switches the puck to move what the pointer is over instead; zoom stays with the view.
- **A tap on a button**: the left one lays the ruler (as R at the pointer), the right one switches what the puck moves (as P).
- **A held button** opens a pie menu at the pointer. Move out across its outer circle, or click, to do the action under the pointer. The left ring has the page and ruler actions, the right ring the footprint's, and both buttons together give Accept, Next to review, Write a note and Save DXF. Each slot names its action and key, and a slot that cannot be used now is muted and says why.
- **While Accept's question is open**, the left tap records and the right one cancels.

Calibrate (SpaceMouse, in the side panel) finds which way the puck reads and which button is which. It asks for one motion at a time, works out the mapping and shows a table to confirm. The side panel also says whether spacenavd is running.

The mapping (axes, signs, dead zone, speeds, buttons) is shared by every app built on ve_spacemouse, in `spacemouse.toml`. It is read from `.config/spacemouse.toml` in the folder the app started in and each parent, then from `~/.config/spacemouse.toml`, merged key by key with the nearest file winning. The panel shows which file each value comes from, and Save writes to the file you choose.

## Keys

The keys act while the pointer is over the canvas. Each can be changed by name in `[footprint_review.keys]` of the settings file.

| Key | Action |
|---|---|
| F | the page at the view's full width |
| M | Move mode (Esc too) |
| R | the ruler: one end, then the other; from Move it starts Scale mode |
| E | Measure PDF mode |
| G | Measure footprint mode |
| Y | Measure across mode |
| Z | zoom in on one ruler end, then the other, then back |
| S | type the ruler's length; Enter sets the scale |
| D | take the number the dimension prints as the ruler's length |
| T | turn by 90° |
| X | mirror: bottom view |
| B | blink |
| C | next of copper, mask and paste |
| I | invert the page |
| P | what the SpaceMouse's puck moves |
| A | Accept |
| N | next row to review |
| Enter | the note field takes the keyboard; Enter there adds the note |
| V | Select mode |
| W | save the selection as DXF |
| 3 | the page or the 3D model |
| O | Measure model mode |
| K | the next of the model's views |
| L | the model over the page as flat views or as the shaded model |
| H | hide or show the footprint |
| J | hide or show the model |
| Space (held) | the page alone |
| U | X-ray |
| F5 | reload everything from disk |
| Home | the model onto the footprint as KiCad places it |
| . | the footprint's centre snapping on or off |
| arrows | nudge (Shift: ten times as far) |
| Page Up, Page Down | turn pages |

## Settings

The settings are in `~/.config/better_erc/config.toml` (or under `$XDG_CONFIG_HOME`, or the file `$BERC_CONFIG` names), section `[footprint_review]`. Its Settings shows and saves them.

| Setting | Default | What it sets |
|---|---|---|
| `parts_source` | none | the part source Accept records in; none turns Accept off |
| `reviewer` | the login name | who is recorded as the reviewer |
| `notes_file` | `footprint-review-notes.md` | the notes file, beside the project or library, or an absolute path |
| `blink_hz` | 2 | blinks per second |
| `opacity` | 0.55 | the footprint's opacity at first |
| `model_opacity` | 0.7 | the model's opacity over the page at first |
| `blend` | `normal` | the blend mode at first |
| `invert` | false | whether the page starts inverted |
| `colors` | | the colour per layer group and of the model's views, `#rrggbb` |
| `page_search_words` | `recommended land pattern`, ... | words that find the land pattern page, best first |
| `max_render_scale` | 8 | the finest a page is drawn, in pixels per PDF point |
| `font_dirs` | the usual Liberation font folders | where the Liberation fonts are, which stand in for unembedded PDF standard fonts |
| `library_search` | `tpm lib search --json -n 10` | the command that searches the document library |
| `library_name` | `tpm lib open --json -n 10` | the command that names a document for the notes |
| `library_fetch` | `mx3 lib fetch --mpn` | the command behind an MPN's Fetch button |
| `ruler_zoom` | 8 | how much closer Z zooms in on a ruler end |
| `ruler_snap` | true | whether the ruler snaps level |
| `line_snap_px` | 10 | how near, in screen pixels, a ruler end snaps to a line; 0 never |
| `centre_snap` | true | whether the footprint's centre snaps to lines while it moves |
| `centre_cross_px` | 40 | the arm length of the footprint's centre cross, in screen points |
| `view_3d_projection` | `Perspective` | the 3D view's camera, `Orthographic` or `Perspective` |
| `fov_deg` | 35 | the perspective's vertical field of view, degrees |
| `dxf_tolerance_mm` | 0.005 | how closely the DXF follows curves |
| `allowed_libraries` | none | the library nicknames allowed, as `berc fp todo --allow` |
| `keys` | the table above | the canvas keys, by name |

PDFs are read and drawn by [hayro](https://github.com/LaurenzV/hayro), in pure Rust, on a thread of its own. Each step of a review is counted in berc's usage record (`app fp-review accept`, `app fp-review write` and so on), which `berc usage` shows in its `app` column.

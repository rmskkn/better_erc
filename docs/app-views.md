# Adding a view to the app

The desktop app (`better_erc_app`) shows designs in views: tiles that a person opens from the menus, as often as they like, and arranges. This page is for contributors who add one. The Nets view in `better_erc_app/src/views/nets/` is the pattern to copy.

## What a view is made of

| File | What it holds |
|---|---|
| `views/NAME/mod.rs` | the widget: what it saves with the layout, its registration, and the few lines of `ui` that join the rest |
| `views/NAME/query.rs` | what it asks the boards, and which rows of the answer it shows |
| `views/NAME/panel.rs` | the panel of its page: the filter type, the groups with their counts, and their drawing |
| `views/NAME/table.rs` | the drawing: it reads the answer and the focus, and adds what the person asked for to a list of requests |
| `tests/it/NAME.rs` | its tests on a test schematic, with a picture |

Add the module and the widget type to `views/mod.rs`.

## Steps

1. **Register the widget.** `#[typetag::serde(name = "nets")]` on the `Widget` implementation names it in saved layouts, so the name stays for good. `inventory::submit!(WidgetInfo { … })` puts it into the menus. Fill in `about` of the `FrameSpec`: one sentence on what the view shows.
2. **Keep the scope.** A `ViewScope` field lets each copy of the view follow the workspace panel or show boards of its own. `draw::scope_picker` changes it.
3. **Ask with a `Query`.** `run` gets the selected boards and returns plain data. It runs on a worker thread, so it may take its time. The value of the query says everything the answer depends on beside the boards, such as an item. A filter that only hides rows is no part of it.
4. **Call `Session::ask` in every frame.** A kept answer comes back at once, until the boards or the power state change. The old answer stays while the new one is worked out. When the query's own value changes, `Reply::or_last` keeps the last answer on screen.
5. **Draw inside `draw::content`.** It shows what stands in for the rows when no project is open, a load runs or a load failed. The view draws only the rows, and says so when there are none.
6. **Return requests.** The drawing changes nothing shared: it adds `Request`s, and the widget hands them to `Session::apply`.

## Around the views

`better_erc_app/src/panels/` holds the inspector on the right, and the project tabs and the power state picker in the top bar. They are built like views: a query, a drawing, requests. The tabs and the picker set what `Session::ask` answers for, so a view does nothing for them. The inspector shows the selection of any view: the details of one item, or a list to pick from when there are several.

`better_erc_app/src/pages.rs` lists the pages of the left panel, one per view. A new view gets a page there: its key, name, icon, what it answers and its menu action.

## The panel of a page

The left panel shows the groups of the page in front, such as the types of the parts. A click on a group filters every view of that page, and a second click shows everything again. The Parts page in `better_erc_app/src/views/parts/panel.rs` is the pattern to copy.

1. **Name the groups.** An enum such as `PartsFilter` has one variant for each kind of group and implements `GroupFilter`, whose `label` is the text of the row. The filter is saved with the project's tab, so it holds names and never an index.
2. **Register the filter.** Add one line to `page_filters!` in `session/page_filters.rs`, export the type from `views/mod.rs`, and return the page's `panel` function from `Page::panel` in `pages.rs`.
3. **Count the groups.** A query of the panel's own counts the rows of each group. A count that cannot be known is `GroupCount::Unknown` with the reason, never 0.
4. **Draw the rows.** `Filtered` holds the scope and the current filter. `Filtered::row` draws one `Group` and requests the filter when it is clicked.
5. **Follow the filter in the view.** `session.filters(&scope)` gives the filter of each page. The view hides the rows it leaves out, and `Filtered::chip` in the toolbar shows the filter and clears it.

## Changing a file of the project

A view never writes a file. It returns a request, and the session writes on a thread and then reads the project again. The value on screen changes when the new file has been read. If the change is refused, a message says why.

| To change | Request | What does it |
|---|---|---|
| the project file (`berc.toml`) | `Request::Edit` with an `Edit` | `erc_checks::project_file::edit`, which keeps comments, order, and formatting |
| the verdicts of the review | `Request::Review` with `ReviewEdit`s | `better_erc::review`, which writes the whole `<name>.review.toml` |

The voltage of a net in the inspector is the pattern to copy. `in_file` in `panels/inspector/query.rs` finds what the project file says now, or why it cannot be changed. The function of the same name in `panels/inspector/net.rs` draws the field and returns the request. Text that is not a voltage stays in the field, and `Request::Refuse` tells the reason.

An `Edit` is refused when the project file is not the one the person saw. The project is then read again, so that the next attempt starts from the current file. For a new kind of edit, add a variant to `Edit` and its function to `Editor`, with a test in `erc_checks/tests/project_file_edit.rs`.

## The parts to draw with

`better_erc_app/src/draw/` has the parts that look and work the same in every view:

| Need | Part |
|---|---|
| a part, pin, net or board | `name`, `net_name`: a click selects it, and the pointer on it lights it in every view |
| several of them over as many lines as they take | `names` |
| where a value comes from, in words | `source` |
| whether a net has its supply | `supply` |
| a voltage | `volts`, `net_volts` |
| the groups of a page's panel, and its filter in a toolbar | `Filtered`, `Group` |
| a text that may be missing | `text_or_dash` |
| a filter that does not run in every frame | `Shown` |
| to scroll to what another view selected | `Follow` |

Everything else comes from `ve_theme` and `ve_device`. Colours come from `ui.tokens().colors` only. Something the tool cannot tell is a dash with the reason on hover, never `off` and never 0 V.

## Rules for the drawing

- The UI thread never reads a file, runs a check or waits for a lock that a long job holds. That work goes into a query.
- A thread owns nothing of the window: no `egui::Context`, `Session`, `Repainter`, `Jobs` or `Messages`. The last owner frees the window's textures, and a thread that does so while the process exits crashes. A query needs none of them. A thread that has something to say takes `Session::speaker`.
- Only the rows on screen are drawn: use `TableBuilder` with `body.rows`, or `ScrollArea::show_rows`.
- Every control and every column header says on hover what it does or means. A control that is off says why.
- Nothing jumps: columns have fixed or dragged widths, and values keep the room of their widest text.

## Tests

`tests/it/support.rs` starts the app without a window on a test schematic and waits for the loads and the answers. A view has one test with a picture (`h.snapshot("nets")`) and tests for what a click does and for the state without a project. `fixed_shell` leaves the side panels out, so a view's picture does not change with them; `tests/it/panels.rs` puts them back. `UPDATE_SNAPSHOTS=1 cargo nextest run -p better_erc_app` writes the pictures again; look at each one before it is committed.

A test that changes files works on a copy: `copy` in `support.rs` puts a test schematic into a directory of its own, with the project file you give it. `settle` waits for loads and answers, but not for the thread that writes. Use `settle_until` with a condition that holds once the change has arrived. The tests in `tests/it/inspector.rs` do this for the voltage of a net. `tests/it/page_filters.rs` has one test for each page whose view follows its panel's filter.

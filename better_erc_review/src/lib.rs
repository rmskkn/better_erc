//! Footprint review (VIEW-19): a footprint drawn over its datasheet drawing. The drawing's scale is set with a
//! ruler along one of its dimensions; the footprint is moved, turned and mirrored onto the drawing, shown half
//! see-through or blinking; when it matches, Accept records a review of its review hash (`fp1:`,
//! [`better_erc::fp`]) for the MPNs it fits in the part source, as `berc fp accept` does, and refreshes the
//! board's parts snapshot. Nothing is written into the schematic or the libraries, except a symbol's `Footprint`
//! when asked.
//!
//! The list to step through comes from a board, one row per board footprint hash and what one review of it
//! covers (a family, else one MPN), as `berc fp todo` lists them; or from a symbol library (a `.kicad_sym`, a
//! `.kicad_symdir`, a nickname in the `sym-lib-table`s), one row per symbol, as `berc fp check --lib` judges it.
//! A board row shows the board's copy of the footprint, which is what is reviewed; a library row the library
//! footprint its `Footprint` field names. The datasheet is the file its `Datasheet` field names, else a local
//! library search (a setting), else a file picker; the page search finds the land pattern page by words that are
//! a setting too. A footprint opened alone (a `.kicad_mod`, a board's copy) is a preview: there are no MPNs to
//! review it for, so Accept is off and says so.
//!
//! The canvas has a key for each step (settings, `[footprint_review.keys]`; a help line under the canvas names
//! them): the page at full width; the ruler placed coarsely at the pointer, then each end zoomed in on to place it
//! exactly, and back; once the scale is set, the footprint is the one to move again.

use crate::settings::{BlendMode, FootprintReviewSettings, Keys, LayerColors, Rgb, Settings};
use better_erc::fp::{
    AcceptRun, AcceptWhat, FootprintSource, LibCheckOptions, LibrarySearch, Sourced, SymbolEntry,
    SymbolLibraries, SymbolStatus, TodoEntry, TodoStatus, Written,
};
use better_erc::kicad::libtable::FootprintLibraries;
use better_erc::kicad::lock;
use better_erc::model::layout::{FootprintId, Layout};
use better_erc::parts::lock::LockedReview;
use better_erc::parts::{FileSource, Source};
use egui::{Align2, FontId, Pos2, Rect, Shape, Stroke, pos2, vec2};
use egui::{
    Button, Color32, Grid, Id, Label, RichText, ScrollArea, Sense, TextEdit, Ui, WidgetText,
};
use geometry::{DimNumber, Snap, SnapKind};
use outline::{Item, Kind};
use pdf::{PageHit, PdfDoc};
pub use puck::PuckMoves;
use puck::{Action, Puck};
use recorded::{Indexer, Locator, MpnChoice};
use rows::Row;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
pub use wake::{Wake, Waker};

mod blend;
mod centre;
mod docindex;
mod docview;
mod dxf;
mod geometry;
mod grab;
#[cfg(test)]
mod mode_tests;
mod model3d;
mod modelviews;
mod mpndocs;
mod mx3lib;
mod notes;
mod panel;
mod solid;
use better_erc::fp::outline;
#[cfg(test)]
mod panel_tests;
mod pdf;
#[cfg(test)]
mod perdoc_tests;
mod prims;
mod projmenu;
mod puck;
mod recorded;
#[cfg(test)]
mod reload_tests;
mod rows;
pub mod settings;
#[cfg(test)]
mod testpdf;
#[cfg(test)]
mod tests;
mod wake;
mod watch;

/// Sets up the review's GPU passes for the window's renderer (no multisampling, no depth buffer); call once
pub fn register_gpu(ctx: &egui::Context, render_state: &eframe::egui_wgpu::RenderState) {
    blend::register(ctx, render_state, 1, None);
    model3d::register(ctx, render_state);
}

/// Adds the phosphor icon fonts the review draws with; the app's style goes on top of them
pub fn add_icon_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Fill);
    ctx.set_fonts(fonts);
}

/// Around the page
const CANVAS_BACKGROUND: Color32 = Color32::from_gray(60);

/// The drawing's pieces selected, and the box that selects them
const SELECT_COLOUR: Color32 = Color32::from_rgb(0, 200, 255);

/// What the ruler snaps to, and the dimension's number found for it
const SNAP_COLOUR: Color32 = Color32::from_rgb(255, 160, 0);

/// The views: what the board makes on copper, mask or paste, one shown at a time (a radio choice, not toggles that
/// stack), each filled in its own colour (a setting, no picker in the tab: the colour says what is shown)
const VIEWS: [Kind; 3] = [Kind::Copper, Kind::Mask, Kind::Paste];

/// The back side's checkbox: the pads' copper, mask openings and paste apertures on the back, in the view picked
const BACK: &str = "Back pads";

/// Millimetres per PDF point at the PDF's own scale (1:1)
const MM_PER_POINT: f64 = 25.4 / 72.0;

/// Records one usage signal (`app fp-review accept`)
pub type Usage = Arc<dyn Fn(&str) + Send + Sync>;

fn record_usage() -> Usage {
    Arc::new(|signal: &str| better_erc::usage::record(&[signal.to_string()], "app"))
}

/// How the footprint sits on the page
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Placement {
    /// Where the footprint's origin is, in page points
    pub origin: [f32; 2],
    /// Degrees, counter-clockwise on screen
    pub rotation: f32,
    /// Seen from below: x mirrored before turning
    pub mirror: bool,
}

impl Default for Placement {
    fn default() -> Self {
        Placement {
            origin: [100.0, 100.0],
            rotation: 0.0,
            mirror: false,
        }
    }
}

/// The drawing's scale, set with the ruler along a dimension
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scale {
    pub mm_per_point: f64,
    /// The page it was set on
    pub page: usize,
    /// The ruler's length it was set from, mm; 0 when it came from the page's own scale note
    pub mm: f64,
    /// The page's scale note it came from (`SCALE: 20X`), when it did
    #[serde(default)]
    pub note: Option<String>,
}

/// A footprint accepted as matching its datasheet
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Review {
    pub lib_id: String,
    pub hash: String,
    pub source: String,
    pub datasheet: Option<PathBuf>,
    /// 1-based, as a viewer shows it
    pub page: usize,
    pub mm_per_point: f64,
    /// Unix seconds
    pub when: u64,
}

/// What the primary drag does on the canvas: the mode, always shown (the switcher in the controls, the chip on the
/// canvas) and always left the same ways (Esc, the Move key, a mode's own key again)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Tool {
    /// Primary drag moves the footprint
    #[default]
    Move,
    /// The ruler on the drawing's lines, to set the scale from a dimension (S types its length, D takes the
    /// printed number); setting it goes back to Move
    #[serde(alias = "Ruler")]
    Scale,
    /// The ruler on the drawing's lines, measuring: its length goes into the review note
    MeasurePdf,
    /// The ruler on the footprint's pads (centres, and the middles of a rectangular pad's sides), measuring: its
    /// length goes into the review note
    MeasureFootprint,
    /// Picks the drawing's lines, arcs, curves and shapes, to save them as a DXF in the footprint's mm (VIEW-22)
    Select,
    /// The footprint's 3D model in place of the page: a click picks a face or an edge, a second click another, and
    /// what lies between them (plane to plane, pitch, diameter, angle) goes into the review note (VIEW-23)
    MeasureModel,
    /// The ruler from the footprint to the drawing: each end snaps to the footprint's features (pad centres and side
    /// middles, the model's corners) or to the drawing's lines, whichever is nearer; Ctrl takes the other (VIEW-29)
    MeasureAcross,
}

impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Tool::Move => "Move",
            Tool::Scale => "Scale",
            Tool::MeasurePdf => "Measure PDF",
            Tool::MeasureFootprint => "Measure footprint",
            Tool::Select => "Select",
            Tool::MeasureModel => "Measure model",
            Tool::MeasureAcross => "Measure across",
        }
    }

    /// A ruler mode: the primary drag lays the ruler
    pub fn ruler(self) -> bool {
        !matches!(self, Tool::Move | Tool::Select | Tool::MeasureModel)
    }

    /// A measuring mode: the ruler's length goes into the review note
    pub fn measures(self) -> bool {
        matches!(
            self,
            Tool::MeasurePdf | Tool::MeasureFootprint | Tool::MeasureAcross
        )
    }

    /// What the primary drag does, for the switcher's tooltip and the canvas' chip
    fn what(self) -> &'static str {
        match self {
            Tool::Move => {
                "a press drags what is under it, the footprint or the model, the empty page pans; arrow keys nudge (Shift: more)"
            }
            Tool::Scale => {
                "the ruler on the drawing's lines sets the scale from a dimension: type its length, or take the \
                 number the drawing prints"
            }
            Tool::MeasurePdf => {
                "the ruler on the drawing's lines measures; its length goes into the review note"
            }
            Tool::MeasureFootprint => {
                "the ruler on the pads' centres and side middles measures the footprint; its length goes into the \
                 review note"
            }
            Tool::Select => {
                "a click picks a line, arc or shape of the drawing (again: drops it), a drag the ones inside its box \
                 (Shift adds); Save writes them as a DXF in the footprint's mm and names it in the note"
            }
            Tool::MeasureModel => {
                "the 3D model: a click picks a face or an edge, a second click another; the distance, pitch, \
                 diameter or angle between them goes into the review note"
            }
            Tool::MeasureAcross => {
                "the ruler from the footprint to the drawing: each end snaps to a pad's centre or side middle, a \
                 model corner or the drawing's lines, whichever is nearer; Ctrl takes the other; each end says what \
                 it snapped to"
            }
        }
    }
}

/// Where the list of symbols to review comes from
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SymbolsFrom {
    /// The library symbols a KiCad project's board uses (its directory, `.kicad_pro`, `.kicad_sch` or
    /// `.kicad_pcb`), as `berc fp todo` lists them
    Project(PathBuf),
    /// A symbol library: a `.kicad_sym`, a `.kicad_symdir`, or a nickname in the `sym-lib-table`s of `project`
    /// and the global one; footprints found through `project`'s and the global `fp-lib-table`
    Library { library: String, project: PathBuf },
}

impl SymbolsFrom {
    /// The directory whose library tables are read
    fn dir(&self) -> PathBuf {
        match self {
            SymbolsFrom::Project(p) if p.is_dir() => p.clone(),
            SymbolsFrom::Project(p) => p.parent().unwrap_or(Path::new(".")).to_path_buf(),
            SymbolsFrom::Library { project, .. } => project.clone(),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct FootprintReview {
    /// The symbol list open
    symbols_from: Option<SymbolsFrom>,
    /// The library symbol under review (`Lib:Name`)
    symbol: Option<String>,
    /// A footprint opened alone, a preview (no symbol under review)
    source: Option<FootprintSource>,
    /// A board opened to preview its footprints from
    board: Option<PathBuf>,
    datasheet: Option<PathBuf>,
    /// 0-based
    page: usize,
    /// Screen points per page point
    zoom: f32,
    /// Where the page's top left corner is, from the canvas' top left, screen points
    pan: [f32; 2],
    place: Placement,
    /// The ruler's two ends, page points
    ruler: Option<[[f32; 2]; 2]>,
    scale: Option<Scale>,
    opacity: Option<f32>,
    /// The blend mode chosen here; none: the settings' default
    blend: Option<BlendMode>,
    blink: bool,
    /// The page inverted (white-ish on black); none: the settings' default
    invert: Option<bool>,
    /// The footprint's centre snaps to the drawing's lines while it moves; none: the settings' default (VIEW-35)
    centre_snap: Option<bool>,
    hidden: Vec<String>,
    /// Which of copper, mask or paste is shown (the three views shown one at a time, see [`VIEWS`])
    cu_shown: Kind,
    tool: Tool,
    /// What the SpaceMouse's puck moves
    puck: PuckMoves,
    /// The canvas shows the footprint's 3D model in place of the page (VIEW-23)
    view_3d: bool,
    /// The 3D model's views over the page (VIEW-24)
    model_views: modelviews::ModelViews,
    /// The 3D model see-through, its hidden edges drawn, in the 3D view and over the page (VIEW-30)
    xray: bool,
    reviews: Vec<Review>,
    /// Each datasheet's view of each symbol, as it was left ([`docview`])
    views: Vec<docview::DocView>,
    #[serde(skip)]
    rt: Runtime,
}

impl Default for FootprintReview {
    fn default() -> Self {
        FootprintReview {
            symbols_from: None,
            symbol: None,
            source: None,
            board: None,
            datasheet: None,
            page: 0,
            zoom: 1.0,
            pan: [0.0, 0.0],
            place: Placement::default(),
            ruler: None,
            scale: None,
            opacity: None,
            blend: None,
            blink: false,
            invert: None,
            centre_snap: None,
            hidden: Kind::OWN
                .iter()
                .filter(|k| !k.shown_at_first())
                .map(|k| k.name().to_string())
                .collect(),
            cu_shown: Kind::Copper,
            tool: Tool::Move,
            puck: PuckMoves::Page,
            view_3d: false,
            model_views: modelviews::ModelViews::default(),
            xray: false,
            reviews: Vec::new(),
            views: Vec::new(),
            rt: Runtime::default(),
        }
    }
}

/// What to review, one row each: a board's footprint hashes and their covers, or a library's symbols
struct SymbolList {
    from: SymbolsFrom,
    /// A line on where they come from
    title: String,
    rows: Vec<Row>,
    /// The reviews the rows name, from the parts snapshot or the part source
    reviews: Vec<LockedReview>,
    filter: String,
    /// The files the list was made from ([`better_erc::fp::FpTodo::files`]), watched
    files: Vec<PathBuf>,
}

/// A measurement put into the review note by its button: `M{n} = {mm} mm`, from the ruler with these ends
#[derive(Clone, Debug, PartialEq)]
struct Measured {
    n: usize,
    ends: [[f32; 2]; 2],
    /// As written into the note
    text: String,
}

/// Accept's question before it records: what its dry run would record in the part source, and which MPNs it covers
struct Confirm {
    review: Review,
    target: Target,
    /// The review recorded: where it was made, who made it
    new: better_erc::parts::NewReview,
    /// The dry run: what the review covers, the MPNs left out; or why it would record nothing
    run: Result<AcceptRun, String>,
    /// The board places this footprint instead of what the symbol's own `Footprint` names, the same for every
    /// reference: offered as a write into the library symbol and the schematic's copies
    footprint: Option<String>,
    /// The symbol's own `Footprint` now, shown next to `footprint`
    footprint_now: Option<String>,
    /// The checkbox's state: whether to write `footprint` too
    write_footprint: bool,
    /// The files the symbol's `Footprint` would be written into, from a dry run
    footprint_files: Vec<Written>,
    /// Why KiCad may overwrite the `Footprint` write on its next save, one line each
    warnings: Vec<String>,
    /// The row's MPNs: which the datasheet covers, alone or by family
    mpns: Vec<MpnChoice>,
}

/// What Accept recorded, and the symbol's `Footprint` written when asked
#[derive(Clone, Debug)]
struct Accepted {
    run: AcceptRun,
    footprint: Vec<Written>,
}

/// Why KiCad may overwrite what is `written`: a file it would change is open in KiCad, by its lock file (see
/// [`lock::held`]), one line each naming the lock file. A KiCad running without a lock beside the file is no warning.
fn kicad_warnings(written: &[Written], running: bool) -> Vec<String> {
    let host = lock::this_host();
    written
        .iter()
        .filter(|w| w.changed)
        .filter_map(|w| {
            let lock = lock::held(&w.file, host.as_deref(), running)?;
            Some(format!(
                "{} is open in KiCad (its lock file {}{}): KiCad's next save of it overwrites the change; close it \
                 there first",
                file_name(&w.file),
                file_name(&lock.path),
                lock.owner.map(|o| format!(", {o}")).unwrap_or_default(),
            ))
        })
        .collect()
}

/// The row under review: Accept records a review of its footprint for its MPNs
#[derive(Clone, Debug)]
struct Target {
    /// The row's key ([`Row::key`])
    key: String,
    /// What it is for the person and in file names: the symbol, else the row's title
    name: String,
    from: SymbolsFrom,
}

/// A board's footprints, one row per library footprint
struct BoardList {
    path: PathBuf,
    layout: Layout,
    /// Library id, the references using it (natural order), the first one's index
    groups: Vec<(String, Vec<String>, usize)>,
    filter: String,
}

/// Names a document of the library for the review notes ([`notes::run_library_name`]); tests give their own
type Namer = Arc<dyn Fn(&Path) -> Result<Option<String>, String> + Send + Sync>;

/// A library search: the datasheets it finds for the search words
type Searcher = Arc<dyn Fn(&[String]) -> Result<Vec<LibraryHit>, String> + Send + Sync>;

/// The library search's hits and the query that found them, or why it failed
type SearchReply = Result<(Vec<LibraryHit>, String), String>;

/// A datasheet the library search found
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct LibraryHit {
    pub path: PathBuf,
    #[serde(default)]
    pub page: Option<usize>,
}

struct Runtime {
    started: bool,
    /// Has the context for the worker threads
    waker: Waker,
    settings: FootprintReviewSettings,
    settings_note: Option<String>,
    usage: Usage,
    sourced: Option<Sourced>,
    items: Vec<Item>,
    /// For a footprint picked from a board: how its board copy compares with what is reviewed
    board_note: Option<String>,
    error: Option<String>,
    board: Option<BoardList>,
    pdf: Option<PdfDoc>,
    page_hits: Option<Vec<PageHit>>,
    /// The page search may still pick the page (a datasheet just opened)
    auto_page: bool,
    /// The footprint goes to the middle of the view on the next frame
    center_footprint: bool,
    /// This projection's middle goes to this page point once the model is read (VIEW-24)
    center_model_view: Option<(usize, [f32; 2])>,
    /// The shaded model over the page (VIEW-27)
    solid: solid::SolidRt,
    /// The page is fitted into the view on the next frame
    fit_page: bool,
    query: String,
    /// What the library search tries for a footprint just opened, best first
    queries: Vec<String>,
    /// The library search running: its hits and the query that found them
    searching: Option<Receiver<SearchReply>>,
    search_result: Option<Result<Vec<LibraryHit>, String>>,
    ruler_mm: String,
    /// Which end of the ruler a drag moves
    ruler_end: Option<usize>,
    /// While a new ruler is laid (the ruler key, a drag from nothing): its first end, which picks the snapped axis
    /// with the end that moves
    ruler_anchor: Option<[f32; 2]>,
    /// The ruler key placed the first end: the other follows the pointer until the key again or a click
    ruler_placing: bool,
    /// The ruler end zoomed in on: a click or a drag places it at the pointer
    ruler_focus: Option<usize>,
    /// Where a ruler end snaps to the drawing's lines this frame, shown at the pointer before it is let go
    snap: Option<Snap>,
    /// The view (zoom, pan) from before zooming in on a ruler end
    overview: Option<(f32, [f32; 2])>,
    /// The ruler's length asked in a box in the middle of the canvas (the scale key), the number typed shown large
    length_box: bool,
    /// The length field has the keyboard
    typing_mm: bool,
    /// The page is fitted to the view's width on the next frame
    fit_width: bool,
    /// The other ruler: the scale's while measuring, the measuring one while in Move or Scale
    parked_ruler: Option<[[f32; 2]; 2]>,
    /// Where the measuring ruler snaps on the footprint: its pads' centres and side middles, footprint mm
    fp_snaps: Vec<outline::SnapPoint>,
    /// The measuring ruler's number and length as its button put it into the note; it is the ruler shown while its
    /// ends are where they were
    measured: Option<Measured>,
    /// How many measurements were added to the note: the next is M(n+1)
    measure_count: usize,
    /// The drawing's pieces selected (indices into the page's [`geometry::PageGeometry::prims`], sorted), on
    /// [`Runtime::selected_page`] of the datasheet open
    selected: Vec<usize>,
    selected_page: usize,
    /// The piece a click would pick, under the pointer in the Select mode
    select_hover: Option<usize>,
    /// Where the Select mode's box drag started, page points, and where the pointer is
    select_box: Option<[f32; 2]>,
    select_box_end: Option<[f32; 2]>,
    /// Where the last DXF went, or why it did not
    dxf_written: Option<Result<PathBuf, String>>,
    /// The review note being written
    note: String,
    /// The note field takes the keyboard on the next frame (the note key)
    focus_note: bool,
    /// Where the last note went, or why it did not
    note_written: Option<Result<PathBuf, String>>,
    /// How the library names the datasheet open: its file, and the name (none: the library has no such file, or
    /// no name command; the note gives the file), or why the name command failed
    doc_name: Option<(PathBuf, Result<Option<String>, String>)>,
    /// The library's name command in place of the settings' one (tests)
    namer: Option<Namer>,
    accepted: Option<String>,
    /// Accept waits for its confirmation
    confirm: Option<Confirm>,
    /// Whether KiCad runs (a fake in tests)
    kicad_running: fn() -> bool,
    /// The symbol list open
    symbols: Option<SymbolList>,
    /// The symbol under review, whose footprint is shown; none: a footprint opened alone, a preview
    target: Option<Target>,
    /// Why the symbol under review has no footprint to show (it sets none, or it was not found)
    symbol_note: Option<String>,
    /// KiCad's configuration directory, for the global library tables ([`better_erc::fp::kicad_config_dir`])
    config: Option<PathBuf>,
    /// The symbol libraries the tables name: the directory they were read for, and the nicknames
    tables: Option<(PathBuf, Vec<String>)>,
    tables_filter: String,
    /// What Accept recorded, or why it could not
    written: Option<Result<Accepted, String>>,
    /// The part source in place of the settings' file (tests)
    parts: Option<Arc<dyn Source + Send + Sync>>,
    /// The settings as text being edited: page search words and font folders one per line, the search command
    words_text: String,
    fonts_text: String,
    search_text: String,
    name_text: String,
    /// Where the canvas was drawn last
    canvas: Rect,
    /// The footprint, the model over the page hidden for a moment, their places kept (VIEW-28)
    fp_hidden: bool,
    model_hidden: bool,
    /// What the press in Move drags, from its press to its let go (VIEW-32)
    grab: Option<grab::Grab>,
    /// While the footprint moves: where it would be unsnapped, and the origin it was given then (VIEW-35)
    centre_free: Option<([f32; 2], [f32; 2])>,
    /// What the footprint's centre snapped to as it moved, and when
    centre_snapped: Option<(Snap, f64)>,
    /// What a press in Move would drag, under the pointer
    hover_grab: Option<grab::Grab>,
    /// What the pointer was last over on the canvas (never the page): what T, mirror, the arrows, blink, the puck
    /// and the placement controls act on ([`grab::Grab`], [`FootprintReview::aimed`])
    aim: grab::Grab,
    /// The model's right-click menu (VIEW-38)
    model_menu: projmenu::MenuRt,
    /// The pointer is over the canvas this frame
    pointer_on_canvas: bool,
    /// Where the pointer was over the canvas last frame: the aim follows it only when it moves
    aim_from: Option<Pos2>,
    /// The peek key is held: the page alone
    peek: bool,
    /// Ctrl is held: a Measure across end snaps to the source that is not the nearer (VIEW-29)
    other_source: bool,
    /// What each ruler end snapped to when it was placed, shown at it in Measure across
    end_snaps: [Option<SnapKind>; 2],
    /// A footprint was just opened: find its datasheet (the Datasheet field's file, else the library search)
    want_search: bool,
    /// The library search running was started for a part just picked: its first hit opens by itself
    auto_open: bool,
    /// The library search in place of the settings' command (tests)
    searcher: Option<Searcher>,
    /// The document library's index, read once ([`recorded`])
    doc_index: Option<Result<Vec<docindex::IndexedDoc>, String>>,
    /// The index in place of the settings' docs command (tests)
    indexer: Option<Indexer>,
    /// Finds a library file in place of the settings' open command (tests)
    locator: Option<Locator>,
    /// What the review recorded in the symbol says about the view: restored from it, stale, its PDF not found
    record_note: Option<String>,
    /// Whose view the canvas shows (the symbol or footprint, and the datasheet): kept under it when another
    /// datasheet or symbol is opened ([`docview`])
    view_key: Option<(String, PathBuf)>,
    /// The library fetch command as text being edited (Settings)
    fetch_text: String,
    /// The symbol's datasheets by MPN: what the library said of each, the lookup and fetch running (VIEW-26)
    mpn_docs: mpndocs::MpnDocs,
    /// The SpaceMouse: its client, mapping, pie menu and calibrate step
    puck: Puck,
    /// The footprint's 3D model: read on a worker thread, its view, the picks of Measure model
    model: model3d::Model3d,
    /// The settings file the Save buttons write; none in tests
    settings_file: Option<PathBuf>,
    /// The files shown, watched on disk (VIEW-31)
    watch: watch::Watch,
    /// Whether the file watcher runs; off in tests unless one asks (each watcher is an inotify instance of the host)
    watch_files: bool,
    /// What was read again from disk last, and when
    reloaded: Option<String>,
    /// The datasheet is read again on the next frame
    reload_pdf: bool,
    /// The worker threads' replies are taken in at one point each, waited for there, so what a frame shows and how
    /// many frames a step takes never hang on a thread's timing (tests): the PDF reader's at the end of the frame
    /// only, the MPN lookup's in the frame that asks, the MPN fetch's and the 3D model's at the start of the next.
    /// The library search's alone are taken in when they are there: a test with a searcher waits for them itself.
    /// The threads wake no frame, the UI asks for the next one when it takes a reply in
    #[cfg(test)]
    sync_pdf: bool,
}

impl Default for Runtime {
    fn default() -> Self {
        Runtime {
            started: false,
            waker: Waker::default(),
            settings: FootprintReviewSettings::default(),
            settings_note: None,
            usage: record_usage(),
            sourced: None,
            items: Vec::new(),
            board_note: None,
            error: None,
            board: None,
            pdf: None,
            page_hits: None,
            auto_page: false,
            center_footprint: false,
            center_model_view: None,
            solid: solid::SolidRt::default(),
            fit_page: false,
            query: String::new(),
            queries: Vec::new(),
            searching: None,
            search_result: None,
            ruler_mm: String::new(),
            ruler_end: None,
            ruler_placing: false,
            ruler_anchor: None,
            ruler_focus: None,
            snap: None,
            overview: None,
            length_box: false,
            typing_mm: false,
            fit_width: false,
            parked_ruler: None,
            fp_snaps: Vec::new(),
            measured: None,
            measure_count: 0,
            selected: Vec::new(),
            selected_page: 0,
            select_hover: None,
            select_box: None,
            select_box_end: None,
            dxf_written: None,
            note: String::new(),
            focus_note: false,
            note_written: None,
            doc_name: None,
            namer: None,
            accepted: None,
            confirm: None,
            kicad_running: lock::kicad_running,
            symbols: None,
            target: None,
            symbol_note: None,
            config: better_erc::fp::kicad_config_dir(),
            tables: None,
            tables_filter: String::new(),
            written: None,
            parts: None,
            words_text: String::new(),
            fonts_text: String::new(),
            search_text: String::new(),
            name_text: String::new(),
            canvas: Rect::NOTHING,
            fp_hidden: false,
            model_hidden: false,
            grab: None,
            centre_free: None,
            centre_snapped: None,
            hover_grab: None,
            aim: grab::Grab::Footprint,
            model_menu: projmenu::MenuRt::default(),
            pointer_on_canvas: false,
            aim_from: None,
            peek: false,
            other_source: false,
            end_snaps: [None; 2],
            want_search: false,
            auto_open: false,
            searcher: None,
            doc_index: None,
            indexer: None,
            locator: None,
            record_note: None,
            view_key: None,
            fetch_text: String::new(),
            mpn_docs: mpndocs::MpnDocs::default(),
            puck: Puck::default(),
            model: model3d::Model3d::default(),
            settings_file: Settings::file(),
            watch: watch::Watch::default(),
            watch_files: true,
            reloaded: None,
            reload_pdf: false,
            #[cfg(test)]
            sync_pdf: false,
        }
    }
}

impl FootprintReview {
    /// Reads the settings and the SpaceMouse's mapping, once; call before the first [`FootprintReview::ui`]
    pub fn init(&mut self) {
        if self.rt.started {
            return;
        }
        let (settings, note) = Settings::load();
        self.set_settings(settings.footprint_review);
        let mut spacemouse = ve_spacemouse::Config::load();
        let moved = self
            .rt
            .settings_file
            .as_deref()
            .and_then(|f| crate::settings::move_spacemouse(f, &mut spacemouse));
        self.rt.puck.settings =
            ve_spacemouse::SettingsPanel::new(spacemouse, ve_spacemouse::CalibrateSteps::Full);
        self.rt.settings_note = match (note, moved) {
            (Some(a), Some(b)) => Some(format!("{a}; {b}")),
            (a, b) => a.or(b),
        };
    }

    /// Draws the review into `ui`, its widgets' ids under `id`
    pub fn ui(&mut self, ui: &mut Ui, id: Id) {
        self.start(ui.ctx());
        self.poll(ui.ctx());
        let events = self.puck_poll(ui.ctx());
        egui::Panel::left(id.with("controls"))
            .resizable(true)
            .default_size(340.0)
            .max_size(520.0)
            .show(ui, |ui| self.controls(ui));
        if self.view_3d {
            self.canvas_3d(ui);
        } else {
            self.canvas(ui);
        }
        self.confirm_ui(ui.ctx(), id);
        self.calibration_window(ui.ctx());
        self.puck_pie(ui.ctx(), &events);
        #[cfg(test)]
        if self.rt.sync_pdf
            && let Some(pdf) = &mut self.rt.pdf
        {
            pdf.wait_idle(ui.ctx());
        }
    }
}

/// A worker thread's reply when it is there, or (`wait`) once it is
fn reply_of<T>(replies: &Receiver<T>, wait: bool) -> Option<T> {
    if wait {
        replies.recv().ok()
    } else {
        replies.try_recv().ok()
    }
}

impl FootprintReview {
    /// Accept's confirmation, when it waits for one: the part source, the footprint's hash, what the review
    /// covers (each MPN ticked, by its family or alone), the MPNs left out; Enter records, Esc or Cancel records
    /// nothing
    fn confirm_ui(&mut self, ctx: &egui::Context, id: Id) {
        let Some(c) = self.rt.confirm.as_mut() else {
            return;
        };
        let mut answer = None;
        let mut changed = false;
        let modal = egui::Modal::new(id.with("confirm accept")).show(ctx, |ui| {
            ui.set_max_width(640.0);
            ui.heading("Record the review?");
            ui.label(format!(
                "{} ({}) fits the datasheet for these MPNs:",
                c.review.lib_id, c.review.hash
            ));
            for m in c.mpns.iter_mut() {
                ui.horizontal_wrapped(|ui| {
                    let label = if m.in_pdf {
                        format!("{} (in the PDF)", m.mpn)
                    } else {
                        m.mpn.clone()
                    };
                    changed |= ui.checkbox(&mut m.ticked, label).changed();
                    if let Some(f) = &m.family
                        && m.ticked
                    {
                        changed |= ui
                            .checkbox(&mut m.by_family, format!("every part of its family ({f})"))
                            .changed();
                    }
                });
            }
            match &c.run {
                Ok(run) => {
                    let covers: Vec<String> = run.covers.iter().map(|c| c.describe()).collect();
                    ui.label(format!(
                        "Records in {} a review covering {}",
                        run.source,
                        covers.join("; ")
                    ));
                    if !run.references.is_empty() {
                        ui.label(format!("for {}", run.references.join(" ")));
                    }
                    if !run.skipped.is_empty() {
                        ui.colored_label(
                            Color32::from_rgb(230, 140, 0),
                            format!(
                                "Left out, the part source has no part of them and they decode into no family: {}",
                                run.skipped.join(", ")
                            ),
                        );
                    }
                }
                Err(e) => {
                    ui.colored_label(Color32::from_rgb(220, 50, 50), e);
                }
            }
            if let Some(fp) = &c.footprint {
                changed |= ui
                    .checkbox(
                        &mut c.write_footprint,
                        format!(
                            "Also set the symbol's Footprint to {fp} (now {}): the board places it, not the \
                             symbol's own",
                            c.footprint_now.as_deref().unwrap_or("none")
                        ),
                    )
                    .changed();
                if c.write_footprint {
                    for w in &c.footprint_files {
                        let kind = if w.library { "library" } else { "schematic copy" };
                        ui.label(format!("{} ({kind})", file_name(&w.file)))
                            .on_hover_text(w.file.display().to_string());
                    }
                }
            }
            for w in &c.warnings {
                ui.colored_label(Color32::from_rgb(230, 140, 0), format!("⚠ {w}"));
            }
            ui.horizontal(|ui| {
                let ok = c.run.is_ok();
                if ui.add_enabled(ok, Button::new("Record (Enter)")).clicked() {
                    answer = Some(true);
                }
                if ui.button("Cancel (Esc)").clicked() {
                    answer = Some(false);
                }
            });
            if c.run.is_ok() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                answer = Some(true);
            }
        });
        if modal.should_close() {
            answer.get_or_insert(false);
        }
        if changed && answer.is_none() {
            self.confirm_changed();
        }
        if let Some(write) = answer {
            self.confirmed(ctx, write);
        }
    }

    /// A choice in Accept's question changed: the dry run, the files and the warnings follow
    fn confirm_changed(&mut self) {
        let Some(mut c) = self.rt.confirm.take() else {
            return;
        };
        let covers = recorded::covers_of(&c.mpns);
        c.run = self.record(&c.target, &c.new, &covers, true);
        c.footprint_files = match (&c.footprint, c.write_footprint) {
            (Some(fp), true) => self
                .write_footprint(&c.target, fp, true)
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        c.warnings = kicad_warnings(&c.footprint_files, (self.rt.kicad_running)());
        self.rt.confirm = Some(c);
    }

    /// A review tab with these settings, recording usage through `usage` (tests)
    #[cfg(any(test, feature = "test-support"))]
    pub fn with(settings: FootprintReviewSettings, usage: Usage) -> FootprintReview {
        let mut r = FootprintReview::default();
        r.set_settings(settings);
        r.rt.usage = usage;
        // No global library tables: the test's own only
        r.rt.config = None;
        // Not this computer's KiCad
        r.rt.kicad_running = || false;
        // Not this computer's document library: an empty one, unless the test gives its own
        r.rt.indexer = Some(Arc::new(|| Ok(Vec::new())));
        r.rt.locator = Some(Arc::new(|_: &Path| Ok(None)));
        r.rt.mpn_docs.lookup = Some(Arc::new(|_: &[String]| Ok(Vec::new())));
        r.rt.mpn_docs.fetch = Some(Arc::new(|_: &str| Err("no library in tests".into())));
        // Not this computer's SpaceMouse or settings file
        r.rt.puck.socket = None;
        r.rt.settings_file = None;
        r.rt.watch_files = false;
        #[cfg(test)]
        {
            r.rt.sync_pdf = true;
        }
        r
    }

    fn set_settings(&mut self, s: FootprintReviewSettings) {
        self.rt.words_text = s.page_search_words.join("\n");
        self.rt.fonts_text = s
            .font_dirs
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join("\n");
        self.rt.search_text = s.library_search.join(" ");
        self.rt.name_text = s.library_name.join(" ");
        self.rt.fetch_text = s.library_fetch.join(" ");
        self.rt.settings = s;
    }

    /// Whether the worker threads (the PDF reader, the library search) wake the UI with their replies; not in the
    /// tests ([`Runtime::sync_pdf`])
    fn threads_wake(&self) -> bool {
        #[cfg(test)]
        return !self.rt.sync_pdf;
        #[cfg(not(test))]
        true
    }

    /// What a worker thread wakes the window with; `None` when the UI takes the replies in by itself
    fn wake(&self, ctx: &egui::Context) -> Option<Wake> {
        self.threads_wake().then(|| self.rt.waker.wake(ctx))
    }

    fn usage(&self, signal: &str) {
        (self.rt.usage)(&format!("app fp-review {signal}"));
    }

    /// The first frame: open again what was open
    fn start(&mut self, ctx: &egui::Context) {
        if self.rt.started {
            return;
        }
        self.rt.started = true;
        if self.rt.watch_files {
            self.rt.watch.start(self.wake(ctx));
        }
        if let Some(b) = self.board.clone()
            && b.is_file()
        {
            self.open_board(&b);
        }
        if let Some(from) = self.symbols_from.clone() {
            self.open_symbols(from);
        }
        if let Some(sym) = self.symbol.clone() {
            if let Some(i) = self.symbol_row(&sym) {
                self.select_symbol(i, false);
            }
        } else if let Some(s) = self.source.clone() {
            self.load(s, false);
        }
        if let Some(d) = self.datasheet.clone()
            && d.is_file()
        {
            let (page, place) = (self.page, self.place.clone());
            // The view saved with the tab is this datasheet's: kept, and restored by the open
            self.rt.view_key = self.view_key();
            self.open_datasheet(ctx, &d);
            self.page = page;
            self.place = place;
            self.rt.auto_page = false;
            self.rt.fit_page = false;
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let (changed, wait) = self.rt.watch.poll(std::time::Instant::now());
        self.reload(&changed, false);
        if let Some(wait) = wait {
            ctx.request_repaint_after(wait);
        }
        if std::mem::take(&mut self.rt.reload_pdf) {
            self.reopen_datasheet(ctx);
        }
        if std::mem::take(&mut self.rt.want_search) {
            // A search still running for the last part has nothing for this one
            self.rt.searching = None;
            match self.datasheet_file() {
                // The datasheet its review was made on, where the review recorded one the library has
                _ if self.open_recorded(ctx) => {}
                Some(f) if self.datasheet.as_ref() != Some(&f) => self.open_datasheet(ctx, &f),
                // The same datasheet stays open: this symbol's view of it
                Some(_) => self.enter_view(false),
                None => {
                    // Not the last part's datasheet: the library search may find this one's
                    self.close_datasheet();
                    self.library_search(ctx, true);
                }
            }
        }
        let wakes = self.threads_wake();
        if let Some(pdf) = &mut self.rt.pdf {
            if wakes {
                pdf.poll(ctx);
            }
            if self.rt.page_hits.is_none() && pdf.texts_done() {
                let hits = pdf.find_pages(&self.rt.settings.page_search_words);
                if self.rt.auto_page
                    && let Some(h) = hits.first()
                {
                    self.page = h.page;
                    self.rt.fit_page = true;
                }
                self.rt.auto_page = false;
                self.rt.page_hits = Some(hits);
            }
        }
        self.poll_mpn_docs(ctx);
        if let Some(rx) = &self.rt.searching
            && let Ok(r) = rx.try_recv()
        {
            if !self.threads_wake() {
                ctx.request_repaint();
            }
            self.rt.search_result = Some(r.map(|(hits, query)| {
                if !query.is_empty() {
                    self.rt.query = query;
                }
                hits
            }));
            self.rt.searching = None;
            // The search for a part just picked: its first hit opens by itself
            if std::mem::take(&mut self.rt.auto_open)
                && self.rt.pdf.is_none()
                && let Some(Ok(hits)) = &self.rt.search_result
                && let Some(first) = hits.first().cloned()
            {
                self.open_hit(ctx, &first);
            }
        }
    }

    /// Opens what `path` is: a KiCad project (its directory, `.kicad_pro`, `.kicad_sch`, `.kicad_pcb`) for the
    /// library symbols its board uses, a symbol library (`.kicad_sym`, `.kicad_symdir`) for its symbols, or a
    /// footprint file alone, as a preview
    pub fn open_path(&mut self, ctx: &egui::Context, path: &Path) {
        let _ = ctx;
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        match ext {
            "kicad_sym" | "kicad_symdir" => {
                self.open_symbols(SymbolsFrom::Library {
                    library: path.display().to_string(),
                    project: path.parent().unwrap_or(Path::new(".")).to_path_buf(),
                });
                self.usage("library");
            }
            "kicad_mod" => {
                self.load(FootprintSource::File(path.to_path_buf()), true);
                self.usage("footprint");
                self.rt.want_search = true;
            }
            _ => {
                self.open_symbols(SymbolsFrom::Project(path.to_path_buf()));
                self.usage("project");
            }
        }
    }

    /// The search for libraries: the project's tables and, outside tests, the global ones; a library opened by
    /// path is searched first
    fn library_search_for(&self, from: &SymbolsFrom) -> LibrarySearch {
        let mut s = LibrarySearch {
            config: self.rt.config.clone(),
            allowed: self.rt.settings.allowed_libraries.clone(),
            ..LibrarySearch::default()
        };
        if let SymbolsFrom::Library { library, .. } = from
            && Path::new(library).exists()
        {
            s.symbols.push(PathBuf::from(library));
        }
        s
    }

    /// Opens the list to review, and for a project the board's footprints to preview
    fn open_symbols(&mut self, from: SymbolsFrom) {
        let search = self.library_search_for(&from);
        let list = match &from {
            SymbolsFrom::Project(p) => better_erc::fp::todo(p, &search)
                .map(|t| {
                    let groups = t.by_footprint();
                    let title = format!(
                        "{} of {} footprints to review on {}",
                        groups.iter().filter(|g| g.needs_review()).count(),
                        groups.len(),
                        file_name(&t.board)
                    );
                    let rows = t
                        .by_footprint()
                        .into_iter()
                        .map(|g| Row::Board(Box::new(g)))
                        .collect();
                    (title, rows, t.reviews, Some(t.board), t.files)
                })
                .map_err(|e| e.to_string()),
            SymbolsFrom::Library { library, project } => {
                let source = self.part_source().ok();
                better_erc::fp::check_libraries(
                    &LibCheckOptions {
                        libraries: vec![library.clone()],
                        project: project.clone(),
                        search,
                    },
                    source.as_deref().map(|s| s as &dyn Source),
                )
                .map(|c| {
                    let rows: Vec<Row> = c
                        .symbols
                        .into_iter()
                        .map(|e| Row::Library(Box::new(e)))
                        .collect();
                    let names: Vec<String> =
                        c.libraries.iter().map(|l| l.nickname.clone()).collect();
                    let judged = match &c.source {
                        Some(s) => format!("against {s}"),
                        None => "no part source to judge against (Settings)".to_owned(),
                    };
                    let title = format!(
                        "{} symbols in {}, {} to review, {judged}",
                        rows.len(),
                        names.join(", "),
                        rows.iter().filter(|r| r.needs_review()).count()
                    );
                    (title, rows, c.reviews, None, c.files)
                })
                .map_err(|e| e.to_string())
            }
        };
        match list {
            Ok((title, rows, reviews, board, files)) => {
                self.symbols_from = Some(from.clone());
                self.rt.symbols = Some(SymbolList {
                    from,
                    title,
                    rows,
                    reviews,
                    filter: String::new(),
                    files,
                });
                self.rt.error = None;
                if let Some(b) = board {
                    self.open_board(&b);
                }
                self.watch_list();
            }
            Err(e) => self.rt.error = Some(e),
        }
    }

    /// The part source Accept records in and a library is judged against: the test's, else the settings' file
    fn part_source(&self) -> Result<Arc<dyn Source + Send + Sync>, String> {
        if let Some(s) = &self.rt.parts {
            return Ok(s.clone());
        }
        let Some(path) = &self.rt.settings.parts_source else {
            return Err(
                "no part source is set to record reviews in (Settings, Review record: part source)"
                    .into(),
            );
        };
        FileSource::open(path)
            .map(|s| Arc::new(s) as Arc<dyn Source + Send + Sync>)
            .map_err(|e| e.to_string())
    }

    /// The row with key `key` ([`Row::key`])
    fn symbol_row(&self, key: &str) -> Option<usize> {
        self.rt
            .symbols
            .as_ref()?
            .rows
            .iter()
            .position(|r| r.key() == key)
    }

    /// The row after the current one that needs a review, from the top again at the end
    fn next_to_review(&self) -> Option<usize> {
        let rows = &self.rt.symbols.as_ref()?.rows;
        let at = self
            .rt
            .target
            .as_ref()
            .and_then(|t| self.symbol_row(&t.key));
        let start = at.map_or(0, |i| i + 1);
        (0..rows.len())
            .map(|k| (start + k) % rows.len())
            .find(|i| Some(*i) != at && rows[*i].needs_review())
    }

    /// Puts row `i` of the symbol list under review (a click, Next, the puck): the files are looked at first, and
    /// what changed on disk is read again before, so the symbol and its footprint are as they are on disk now
    /// (VIEW-31)
    fn select_symbol(&mut self, i: usize, fresh: bool) {
        let Some(symbol) = self
            .rt
            .symbols
            .as_ref()
            .and_then(|l| l.rows.get(i))
            .map(Row::key)
        else {
            return;
        };
        let changed = self.rt.watch.changed();
        let mut i = i;
        if !changed.is_empty() {
            self.reload(&changed, false);
            match self.symbol_row(&symbol) {
                Some(j) => i = j,
                None => return,
            }
        }
        self.show_symbol(i, fresh);
    }

    /// Puts row `i` of the list under review: a board row's library footprint (the board copy as placed when no
    /// library file is found), a library row's from its `Footprint` field; its datasheet from its `Datasheet` field (`fresh`: looked for again), or the
    /// reason it has no footprint to review
    fn show_symbol(&mut self, i: usize, fresh: bool) {
        let Some(list) = &self.rt.symbols else { return };
        let row = list.rows[i].clone();
        let from = list.from.clone();
        self.keep_view();
        let key = row.key();
        self.symbol = Some(key.clone());
        self.source = None;
        self.rt.target = Some(Target {
            key,
            name: row.symbol().map_or_else(|| row.title(), String::from),
            from: from.clone(),
        });
        self.rt.symbol_note = None;
        self.rt.record_note = None;
        self.rt.accepted = None;
        self.rt.written = None;
        let no_footprint = |why: String| (None, Some(why));
        let mut board_note = row.note();
        let (sourced, note) = match &row {
            // What is reviewed is the library footprint the board names: its hash is what the pairs are of. A board
            // copy that differs is reported in the note, never drawn as the reviewed footprint
            Row::Board(g) => match (row.library_file(), &self.board, g.references().first()) {
                (Some(file), _, _) => match FootprintSource::File(file.to_path_buf()).read() {
                    Ok(s) => {
                        let shown = format!(
                            "library footprint {} shown, the one reviewed",
                            file_name(file)
                        );
                        let margins = self.board_setup_note();
                        board_note = Some(
                            [Some(shown), margins, board_note, self.override_note(&row)]
                                .into_iter()
                                .flatten()
                                .collect::<Vec<_>>()
                                .join("; "),
                        );
                        (Some(s), None)
                    }
                    Err(e) => no_footprint(e.to_string()),
                },
                (None, Some(board), Some(reference)) => match (FootprintSource::Board {
                    board: board.clone(),
                    reference: reference.clone(),
                })
                .read()
                {
                    Ok(s) => {
                        board_note = Some(
                            [board_note, self.override_note(&row)]
                                .into_iter()
                                .flatten()
                                .collect::<Vec<_>>()
                                .join("; "),
                        );
                        (Some(s), None)
                    }
                    Err(e) => no_footprint(e.to_string()),
                },
                _ => no_footprint("no board open to take the footprint from".into()),
            },
            Row::Library(e) => match (&e.footprint, &e.footprint_file) {
                (None, _) if e.status == SymbolStatus::Missing => no_footprint(format!(
                    "the library symbol was not found: {}",
                    e.note.as_deref().unwrap_or("")
                )),
                (None, _) => no_footprint(format!(
                    "{} sets no footprint (its Footprint field is empty): nothing to review",
                    e.symbol
                )),
                (Some(fp), None) => no_footprint(format!(
                    "its footprint {fp} was not found: {}",
                    e.note.as_deref().unwrap_or("no such library footprint")
                )),
                (Some(_), Some(file)) => match FootprintSource::File(file.clone()).read() {
                    Ok(s) => (Some(s), None),
                    Err(e) => no_footprint(e.to_string()),
                },
            },
        };
        self.rt.board_note = board_note;
        match sourced {
            Some(mut s) => {
                // The symbol's fields first (Datasheet, part numbers), then the footprint's
                let search = self.library_search_for(&from);
                let mut fields = row
                    .symbol()
                    .and_then(|sym| {
                        let (mut syms, _) = search.open(&from.dir()).ok()?;
                        syms.fields(sym).ok()
                    })
                    .unwrap_or_else(|| {
                        row.datasheet()
                            .iter()
                            .map(|d| ("Datasheet".to_string(), (*d).to_owned()))
                            .collect()
                    });
                fields.retain(|(k, v)| {
                    !v.trim().is_empty() && !(k == "Datasheet" && v.trim() == "~")
                });
                for (k, v) in std::mem::take(&mut s.fields) {
                    if !fields.iter().any(|f| f.0 == k) {
                        fields.push((k, v));
                    }
                }
                s.fields = fields;
                self.set_sourced(s, fresh);
                if fresh {
                    self.rt.want_search = true;
                }
            }
            None => {
                self.rt.symbol_note = note;
                self.rt.sourced = None;
                self.rt.items.clear();
            }
        }
        // Picked afresh, the symbol's own datasheet opens next; read again, the one open stays its view
        self.rt.view_key = if fresh { None } else { self.view_key() };
        if fresh {
            self.usage("symbol");
        }
    }

    /// The board setup's mask and paste margins of the open board, which the library footprint is not drawn
    /// with: one board-wide setting, not a difference of the footprint
    fn board_setup_note(&self) -> Option<String> {
        let b = self.rt.board.as_ref()?;
        let m = better_erc::fp::reviewed::board_margins_note(&outline::Margins::of_setup(
            &b.layout.setup,
        ))?;
        Some(format!(
            "drawn with the library's own margins; the board setup applies {m} to pads that set none, on every \
             footprint alike"
        ))
    }

    /// The row's references placed with another footprint than their symbol's own `Footprint`
    fn override_note(&self, row: &Row) -> Option<String> {
        let (own, placed) = (row.symbol_footprint()?, row.overridden_footprint()?);
        Some(format!(
            "placed as {placed}, not the symbol's own Footprint ({own}): the board's footprint is reviewed"
        ))
    }

    fn open_board(&mut self, path: &Path) {
        match better_erc::fp::read_board(path) {
            Ok(layout) => {
                let mut groups: Vec<(String, Vec<String>, usize)> = Vec::new();
                for (i, f) in layout.footprints.iter().enumerate() {
                    match groups.iter_mut().find(|g| g.0 == f.lib_id) {
                        Some(g) => g.1.push(f.reference.clone()),
                        None => groups.push((f.lib_id.clone(), vec![f.reference.clone()], i)),
                    }
                }
                for g in &mut groups {
                    g.1.sort_by(|a, b| better_erc::model::natural_cmp(a, b));
                }
                groups.sort_by(|a, b| a.0.cmp(&b.0));
                self.board = Some(path.to_path_buf());
                self.rt.board = Some(BoardList {
                    path: path.to_path_buf(),
                    layout,
                    groups,
                    filter: String::new(),
                });
                self.rt.error = None;
                self.watch_list();
            }
            Err(e) => self.rt.error = Some(e.to_string()),
        }
    }

    /// Picks footprint `i` of the open board to preview, what changed on disk read again first (VIEW-31)
    fn pick(&mut self, i: usize) {
        let Some(reference) = self
            .rt
            .board
            .as_ref()
            .and_then(|b| b.layout.footprints.get(i))
            .map(|f| f.reference.clone())
        else {
            return;
        };
        let changed = self.rt.watch.changed();
        let mut i = i;
        if !changed.is_empty() {
            self.reload(&changed, false);
            match self.rt.board.as_ref().and_then(|b| {
                b.layout
                    .footprints
                    .iter()
                    .position(|f| f.reference == reference)
            }) {
                Some(j) => i = j,
                None => return,
            }
        }
        self.show_pick(i);
    }

    /// Footprint `i` of the open board shown as a preview: its library file when the project's tables give it, else
    /// the board copy
    fn show_pick(&mut self, i: usize) {
        let Some(b) = &self.rt.board else { return };
        let copy = Sourced::from_board(&b.path, &b.layout, FootprintId::from_index(i));
        let project = b.path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let library = FootprintSource::Library {
            lib_id: copy.lib_id().to_string(),
            project,
            config: self.rt.config.clone(),
        };
        let (reviewed, note) = match library.read() {
            Ok(lib) => {
                let note = if lib.hash == copy.hash {
                    format!(
                        "the board copy {} is the same",
                        copy.footprint.footprint.reference
                    )
                } else {
                    let d = better_erc::model::fphash::differences(&lib.footprint, &copy.footprint);
                    format!(
                        "the board copy {} ({}) differs from the library, not part of the review: {}",
                        reference(&copy),
                        copy.hash,
                        d.describe("library", "board").join("; ")
                    )
                };
                let note = match self.board_setup_note() {
                    Some(m) => format!("library footprint shown; {note}; {m}"),
                    None => format!("library footprint shown; {note}"),
                };
                (lib, note)
            }
            Err(e) => (
                copy,
                format!(
                    "the board copy shown as placed, its own edits included: the library footprint was not found ({e})"
                ),
            ),
        };
        // The board copy's fields (Datasheet, Footprint_Review from its symbol) where the library file has none
        let mut reviewed = reviewed;
        let copy_fields =
            Sourced::from_board(&b.path, &b.layout, FootprintId::from_index(i)).fields;
        for (k, v) in copy_fields {
            if reviewed.field(&k).is_none() {
                reviewed.fields.push((k, v));
            }
        }
        self.source = Some(reviewed.source.clone());
        self.symbol = None;
        self.rt.target = None;
        self.rt.symbol_note = None;
        self.set_sourced(reviewed, true);
        self.rt.board_note = Some(note);
        self.usage("pick");
        self.rt.want_search = true;
    }

    fn load(&mut self, source: FootprintSource, fresh: bool) {
        self.keep_view();
        match source.read() {
            Ok(s) => {
                self.source = Some(source);
                self.symbol = None;
                self.rt.target = None;
                self.rt.symbol_note = None;
                self.set_sourced(s, fresh);
                self.rt.board_note = None;
                self.rt.view_key = self.view_key();
            }
            Err(e) => {
                self.rt.error = Some(e.to_string());
                self.rt.sourced = None;
                self.rt.items.clear();
            }
        }
    }

    /// The open board's mask and paste margins, for a board copy of that board
    fn board_margins(&self, s: &Sourced) -> outline::Margins {
        let Some(b) = &self.rt.board else {
            return outline::Margins::default();
        };
        // A library footprint is drawn with its own margins: the board setup's are a board-wide setting, said in
        // the note, not part of the footprint
        let of_board = match &s.source {
            FootprintSource::Board { board, .. } => *board == b.path,
            FootprintSource::Library { .. } | FootprintSource::File(_) => false,
        };
        if of_board {
            outline::Margins::of_setup(&b.layout.setup)
        } else {
            outline::Margins::default()
        }
    }

    fn set_sourced(&mut self, s: Sourced, fresh: bool) {
        self.rt.items = outline::items(&s.footprint, self.board_margins(&s));
        self.rt.fp_snaps = outline::snap_points(&s.footprint);
        self.rt.error = None;
        self.rt.accepted = None;
        self.rt.written = None;
        if fresh {
            self.rt.center_footprint = true;
            self.rt.model.keep_view = false;
            self.place.rotation = 0.0;
            self.place.mirror = false;
            self.rt.queries = search_queries(&s);
            self.rt.query = self.rt.queries.first().cloned().unwrap_or_default();
            self.rt.search_result = None;
        }
        self.rt.sourced = Some(s);
        self.watch_list();
    }

    /// The files the symbol list, the board and the footprint shown were read from, watched (VIEW-31)
    fn watch_list(&mut self) {
        let mut files: Vec<PathBuf> = self
            .rt
            .symbols
            .as_ref()
            .map(|l| l.files.clone())
            .unwrap_or_default();
        files.extend(self.rt.board.as_ref().map(|b| b.path.clone()));
        match self.rt.sourced.as_ref().map(|s| &s.source) {
            Some(FootprintSource::File(p)) => files.push(p.clone()),
            Some(FootprintSource::Board { board, .. }) => files.push(board.clone()),
            Some(FootprintSource::Library {
                lib_id,
                project,
                config,
            }) => {
                let libs = FootprintLibraries::new(project, config.as_deref());
                files.extend(libs.tables().files().iter().cloned());
                files.extend(libs.path(lib_id).ok());
            }
            None => {}
        }
        self.rt.watch.set(watch::Group::List, files);
    }

    /// Reads `groups` again from disk, the view kept: the symbol list, the board and the footprint shown (its review
    /// state as the files say now), the 3D model, the datasheet (on the next frame). `by_hand`: the Reload button
    /// or key, else a change on disk (VIEW-31)
    fn reload(&mut self, groups: &[watch::Group], by_hand: bool) {
        use watch::Group;
        if groups.is_empty() {
            return;
        }
        if groups.contains(&Group::List) {
            self.reload_list();
        }
        // The model read again, the 3D view's camera kept; also when the list brought another footprint hash
        self.rt.model.keep_view = true;
        if groups.contains(&Group::Model) {
            self.rt.model.key = None;
        }
        if groups.contains(&Group::Pdf) && self.datasheet.is_some() {
            self.rt.reload_pdf = true;
        }
        let at = jiff::Zoned::now().strftime("%H:%M:%S").to_string();
        self.rt.reloaded = Some(if by_hand {
            format!("Reloaded everything at {at}")
        } else {
            let what: Vec<&str> = groups.iter().map(|g| g.name()).collect();
            format!("{} changed on disk: reloaded at {at}", and_list(&what))
        });
        self.usage(if by_hand { "reload" } else { "reload changed" });
    }

    /// The Reload button and key: everything shown read again from disk (VIEW-31)
    fn reload_all(&mut self) {
        use watch::Group;
        self.reload(&[Group::List, Group::Model, Group::Pdf], true);
        self.rt.watch.restamp_all();
    }

    /// The symbol list and the board read again, their filters kept, and the symbol or footprint shown with them,
    /// its place on the page kept
    fn reload_list(&mut self) {
        let filter = self.rt.symbols.as_ref().map(|l| l.filter.clone());
        let board_filter = self.rt.board.as_ref().map(|b| b.filter.clone());
        self.rt.tables = None;
        if let Some(from) = self.symbols_from.clone() {
            self.open_symbols(from);
        }
        if let Some(b) = self.board.clone()
            && !matches!(self.symbols_from, Some(SymbolsFrom::Project(_)))
        {
            self.open_board(&b);
        }
        if let (Some(l), Some(f)) = (&mut self.rt.symbols, filter) {
            l.filter = f;
        }
        if let (Some(b), Some(f)) = (&mut self.rt.board, board_filter) {
            b.filter = f;
        }
        if let Some(symbol) = self.symbol.clone() {
            match self.symbol_row(&symbol) {
                Some(i) => self.show_symbol(i, false),
                None => {
                    self.rt.symbol_note = Some(format!("{symbol} is no longer in the list"));
                    self.rt.sourced = None;
                    self.rt.items.clear();
                }
            }
        } else if let Some(s) = self.source.clone() {
            let note = self.rt.board_note.take();
            self.load(s, false);
            if self.rt.sourced.is_some() {
                self.rt.board_note = note;
            }
        }
    }

    /// The datasheet open read again from disk: its page, the view, the ruler and the scale kept
    fn reopen_datasheet(&mut self, ctx: &egui::Context) {
        let Some(d) = self.datasheet.clone().filter(|d| d.is_file()) else {
            return;
        };
        let fonts = &self.rt.settings.font_dirs;
        self.rt.pdf = Some(PdfDoc::open(ctx, &d, fonts, self.threads_wake()));
        self.rt.page_hits = None;
        self.rt.auto_page = false;
        self.rt.fit_page = false;
        self.clear_selection();
    }

    /// The footprint's `Datasheet` field as a local file, when it is one
    fn datasheet_file(&self) -> Option<PathBuf> {
        let ds = self.rt.sourced.as_ref()?.field("Datasheet")?;
        let p = PathBuf::from(ds.strip_prefix("file://").unwrap_or(ds));
        p.is_file().then_some(p)
    }

    /// Opens a datasheet the library search found; the page search picks the page (the hit's own page is where the
    /// part number matched, rarely the land pattern)
    fn open_hit(&mut self, ctx: &egui::Context, hit: &LibraryHit) {
        self.open_datasheet(ctx, &hit.path);
    }

    /// No datasheet open: the page, the ruler and the scale go with it
    fn close_datasheet(&mut self) {
        self.keep_view();
        self.rt.watch.set(watch::Group::Pdf, []);
        self.rt.pdf = None;
        self.datasheet = None;
        self.page = 0;
        self.rt.page_hits = None;
        self.rt.auto_page = false;
        self.ruler = None;
        self.scale = None;
        self.rt.accepted = None;
        self.clear_selection();
    }

    pub fn open_datasheet(&mut self, ctx: &egui::Context, path: &Path) {
        // A datasheet opened by hand is the one to show: no search for another
        self.rt.want_search = false;
        self.rt.auto_open = false;
        self.keep_view();
        let fonts = &self.rt.settings.font_dirs;
        self.rt.pdf = Some(PdfDoc::open(ctx, path, fonts, self.threads_wake()));
        self.rt.watch.set(watch::Group::Pdf, [path.to_path_buf()]);
        self.datasheet = Some(path.to_path_buf());
        self.page = 0;
        self.rt.page_hits = None;
        self.rt.auto_page = true;
        self.rt.fit_page = true;
        self.rt.accepted = None;
        self.ruler = None;
        self.scale = None;
        self.clear_selection();
        self.enter_view(true);
        self.usage("datasheet");
    }

    /// Searches the library for the query typed, or (`auto`) for each query the footprint suggests until one finds
    /// something
    fn library_search(&mut self, ctx: &egui::Context, auto: bool) {
        let cmd = self.rt.settings.library_search.clone();
        let queries = if auto {
            self.rt.queries.clone()
        } else {
            vec![self.rt.query.clone()]
        };
        let queries: Vec<Vec<String>> = queries
            .iter()
            .map(|q| q.split_whitespace().map(String::from).collect::<Vec<_>>())
            .filter(|w| !w.is_empty())
            .collect();
        let search: Searcher = match &self.rt.searcher {
            Some(f) => f.clone(),
            None if cmd.is_empty() || find_program(&cmd[0]).is_none() => return,
            None => Arc::new(move |words: &[String]| run_library_search(&cmd, words)),
        };
        if queries.is_empty() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = self.wake(ctx);
        std::thread::spawn(move || {
            let mut r = Ok((Vec::new(), String::new()));
            for words in &queries {
                r = search(words).map(|hits| (hits, words.join(" ")));
                if r.as_ref().is_ok_and(|(hits, _)| !hits.is_empty()) {
                    break;
                }
            }
            let _ = tx.send(r);
            if let Some(wake) = wake {
                wake.wake();
            }
        });
        self.rt.searching = Some(rx);
        self.rt.search_result = None;
        self.rt.auto_open = auto;
        self.usage(if auto {
            "library-search auto"
        } else {
            "library-search"
        });
    }

    fn blend_mode(&self) -> BlendMode {
        self.blend.unwrap_or(self.rt.settings.blend)
    }

    fn layer_colors(&self) -> &LayerColors {
        &self.rt.settings.colors
    }

    /// Whether the page is shown inverted (white-ish on black)
    fn page_inverted(&self) -> bool {
        self.invert.unwrap_or(self.rt.settings.invert)
    }

    /// Cycles which of copper, mask or paste is shown, in that order
    fn cycle_cu_layer(&mut self) {
        let i = VIEWS.iter().position(|k| *k == self.cu_shown).unwrap_or(0);
        self.cu_shown = VIEWS[(i + 1) % VIEWS.len()];
        self.usage("layer");
    }

    /// The current page's picture for the blend pass, inverted when asked (the picture's colours, not the
    /// footprint's); none while a different page's picture is still loading
    fn page_image(&mut self, ctx: &egui::Context, invert: bool) -> Option<blend::PageImage> {
        let page = self.page;
        let pdf = self.rt.pdf.as_mut()?;
        if pdf.picture.as_ref()?.page != page {
            return None;
        }
        if invert {
            let (image, _, generation) = pdf.inverted(ctx)?;
            Some(blend::PageImage {
                generation,
                image: image.clone(),
            })
        } else {
            let pic = pdf.picture.as_ref()?;
            Some(blend::PageImage {
                generation: pic.generation,
                image: pic.image.clone(),
            })
        }
    }

    /// Millimetres per page point: the scale set with the ruler, else the PDF's own
    fn mm_per_point(&self) -> f64 {
        self.scale.as_ref().map_or(MM_PER_POINT, |s| s.mm_per_point)
    }

    /// Why Accept can't be used now, when it can't
    fn accept_blocker(&self) -> Option<String> {
        if self.rt.sourced.is_none() {
            return Some(match (&self.rt.target, &self.rt.symbol_note) {
                (Some(_), Some(n)) => n.clone(),
                _ => "pick a symbol first: its footprint and datasheet follow".into(),
            });
        }
        if self.rt.target.is_none() {
            return Some(
                "a footprint opened alone is a preview: there are no MPNs to review it for; pick it from a board's \
                 list or a symbol library"
                    .into(),
            );
        }
        if let Some(row) = self.target_row() {
            if row.mpns().is_empty() {
                return Some(
                    "no MPN to review the footprint for: give the symbol its Mpn1 field first"
                        .into(),
                );
            }
            let now = self.rt.sourced.as_ref().map(|s| s.hash.as_str());
            if row.hash() != now {
                return Some(
                    "the footprint shown is not the one listed (it changed on disk): read the list again".into(),
                );
            }
        }
        if let Err(e) = self.part_source() {
            return Some(e);
        }
        if self.rt.pdf.as_ref().is_none_or(|p| p.page_count() == 0) {
            return Some("open the datasheet first".into());
        }
        match &self.scale {
            None => Some("set the drawing's scale with the ruler first".into()),
            Some(s) if s.page != self.page => Some(format!(
                "the scale was set on page {}: set it again on this page",
                s.page + 1
            )),
            Some(_) => None,
        }
    }

    /// Accept: first the question what to record (the dry run's covers), then the review recorded in the part
    /// source and its hash copied; a preview's hash is only copied and kept
    fn accept(&mut self, ctx: &egui::Context) {
        let Some(review) = self.review() else { return };
        let Some(target) = self.rt.target.clone() else {
            self.finish_accept(ctx, review, None);
            return;
        };
        let row = self.target_row().cloned();
        let footprint = row
            .as_ref()
            .and_then(Row::overridden_footprint)
            .map(String::from);
        let footprint_now = footprint
            .as_ref()
            .and_then(|_| row.as_ref()?.symbol_footprint().map(String::from));
        let mpns = self.mpn_choices();
        let new = self.new_review();
        let run = self.record(&target, &new, &recorded::covers_of(&mpns), true);
        self.rt.confirm = Some(Confirm {
            review,
            target,
            new,
            run,
            footprint,
            footprint_now,
            write_footprint: false,
            footprint_files: Vec::new(),
            warnings: Vec::new(),
            mpns,
        });
        self.usage("confirm");
    }

    /// The confirmation's answer: record (Enter), or nothing at all (Esc)
    fn confirmed(&mut self, ctx: &egui::Context, write: bool) {
        let Some(c) = self.rt.confirm.take() else {
            return;
        };
        if !write {
            self.usage("cancel");
            return;
        }
        let covers = recorded::covers_of(&c.mpns);
        let written = self
            .record(&c.target, &c.new, &covers, false)
            .and_then(|run| {
                let footprint = match (&c.footprint, c.write_footprint) {
                    (Some(fp), true) => {
                        self.write_footprint(&c.target, fp, false).map_err(|e| {
                            format!(
                                "review #{} recorded, the symbol's Footprint not written: {e}",
                                review_id(&run)
                            )
                        })?
                    }
                    _ => Vec::new(),
                };
                Ok(Accepted { run, footprint })
            });
        self.finish_accept(ctx, c.review, Some(written));
    }

    /// The review of what is shown now
    fn review(&self) -> Option<Review> {
        let s = self.rt.sourced.as_ref()?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let review = Review {
            lib_id: s.lib_id().to_string(),
            hash: s.hash.clone(),
            source: s.source.describe(),
            datasheet: self.datasheet.clone(),
            page: self.page + 1,
            mm_per_point: self.mm_per_point(),
            when: now,
        };
        Some(review)
    }

    /// The review accepted: its hash copied and kept, with what was recorded; the list read again, as the parts
    /// snapshot now has the review
    fn finish_accept(
        &mut self,
        ctx: &egui::Context,
        review: Review,
        written: Option<Result<Accepted, String>>,
    ) {
        ctx.copy_text(review.hash.clone());
        let recorded = matches!(&written, Some(Ok(_)));
        if let Some(Ok(a)) = &written {
            // The files written are as the tab knows them: their change on disk is no reason to reload
            let mut files: Vec<PathBuf> = a
                .footprint
                .iter()
                .filter(|w| w.changed)
                .map(|w| w.file.clone())
                .collect();
            files.extend(
                a.run
                    .lock
                    .iter()
                    .filter(|l| l.written)
                    .map(|l| l.path.clone()),
            );
            self.usage("write");
            self.reload_list();
            self.rt.watch.restamp(files.iter().map(PathBuf::as_path));
        }
        self.rt.accepted = Some(review.hash.clone());
        self.rt.written = written;
        self.reviews.push(review);
        self.usage("accept");
        if recorded {
            self.rt.record_note = None;
        }
    }

    /// Records the review `new` of the row under review in the part source, covering `covers` (none: every MPN,
    /// each by its family where it decodes); for a board the parts snapshot is refreshed after it. `dry_run`
    /// says what it would record.
    fn record(
        &self,
        t: &Target,
        new: &better_erc::parts::NewReview,
        covers: &better_erc::fp::Covers,
        dry_run: bool,
    ) -> Result<AcceptRun, String> {
        let source = self.part_source()?;
        let row = self
            .symbol_row(&t.key)
            .and_then(|i| self.rt.symbols.as_ref()?.rows.get(i).cloned())
            .ok_or_else(|| format!("{} is no longer in the list", t.name))?;
        let (project, what) = match (&t.from, &row) {
            (SymbolsFrom::Project(p), Row::Board(g)) => {
                (Some(p.as_path()), AcceptWhat::References(g.references()))
            }
            (_, r) => (
                None,
                AcceptWhat::Hash {
                    hash: r
                        .hash()
                        .ok_or("the symbol's footprint has no hash")?
                        .to_owned(),
                    footprint: r.footprint().unwrap_or_default().to_owned(),
                },
            ),
        };
        let search = self.library_search_for(&t.from);
        better_erc::fp::accept(project, &search, &what, &*source, new, covers, dry_run)
            .map_err(|e| e.to_string())
    }

    /// Sets the `Footprint` of the symbol of the row under review to `footprint`, in its library and the
    /// schematic's copies; `dry_run` says where it would
    fn write_footprint(
        &self,
        t: &Target,
        footprint: &str,
        dry_run: bool,
    ) -> Result<Vec<Written>, String> {
        let SymbolsFrom::Project(p) = &t.from else {
            return Err("only a board places a footprint other than its symbol's".into());
        };
        let refs: Vec<String> = self
            .target_row()
            .map(|r| r.references().to_vec())
            .unwrap_or_default();
        let (sheets, symbols) =
            better_erc::fp::sheets_and_symbols(p, &refs).map_err(|e| e.to_string())?;
        let search = self.library_search_for(&t.from);
        let (mut syms, _) = search.open(&t.from.dir()).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for sym in symbols {
            out.extend(
                better_erc::fp::set_symbol_footprint(&mut syms, &sheets, &sym, footprint, dry_run)
                    .map_err(|e| e.to_string())?,
            );
        }
        Ok(out)
    }

    fn set_scale_from_ruler(&mut self) {
        if self.tool.measures() {
            return;
        }
        let Some([a, b]) = self.ruler else { return };
        let Ok(mm) = self.rt.ruler_mm.trim().replace(',', ".").parse::<f64>() else {
            return;
        };
        let pts = ((b[0] - a[0]) as f64).hypot((b[1] - a[1]) as f64);
        if mm <= 0.0 || pts <= 0.0 {
            return;
        }
        self.scale = Some(Scale {
            mm_per_point: mm / pts,
            page: self.page,
            mm,
            note: None,
        });
        self.scale_set();
        self.usage("scale");
    }

    /// The scale is set: the ruler step is over, and the footprint is the one to move
    fn scale_set(&mut self) {
        self.rt.accepted = None;
        self.set_tool(Tool::Move);
    }

    /// Into mode `t`, out of any ruler step; the ruler shown is that mode's: the scale's in Move and Scale, the
    /// measuring one in the measuring modes
    fn set_tool(&mut self, t: Tool) {
        self.ruler_done();
        self.rt.length_box = false;
        if t.measures() != self.tool.measures() {
            std::mem::swap(&mut self.ruler, &mut self.rt.parked_ruler);
        }
        // The view follows the mode: Measure model on the 3D model, the rulers and Select on the page
        match t {
            Tool::MeasureModel => self.view_3d = true,
            Tool::Move => {}
            _ => self.view_3d = false,
        }
        if t != Tool::MeasureModel {
            self.rt.model.first = None;
        }
        if t != self.tool {
            self.tool = t;
            self.usage(&format!("mode {}", t.name().to_lowercase()));
        }
    }

    /// A mode's key or button: into that mode, or back to Move when already in it
    fn tool_key(&mut self, t: Tool) {
        self.set_tool(if self.tool == t { Tool::Move } else { t });
    }

    /// Out of the ruler's steps: no end follows the pointer, and a view zoomed in on an end goes back
    fn ruler_done(&mut self) {
        self.rt.ruler_placing = false;
        self.rt.ruler_anchor = None;
        self.rt.ruler_focus = None;
        if let Some((zoom, pan)) = self.rt.overview.take() {
            self.zoom = zoom;
            self.pan = pan;
        }
    }

    /// The ruler key: the first end at the pointer (`at`, page points; snapped to the drawing's lines unless
    /// `lines` is false), the other following it; pressed again, the other end stays where the pointer is
    fn ruler_key(&mut self, at: [f32; 2], free: bool, lines: bool) {
        if self.rt.ruler_placing && self.ruler.is_some() {
            self.move_ruler_end(1, at, free, lines);
            self.rt.ruler_placing = false;
            self.rt.ruler_anchor = None;
            return;
        }
        self.ruler_done();
        if !self.tool.ruler() {
            self.set_tool(Tool::Scale);
        }
        let at = self.start_point(at, lines);
        self.ruler = Some([at, at]);
        self.rt.end_snaps = [self.rt.snap.as_ref().map(|s| s.kind); 2];
        self.rt.measured = None;
        self.rt.ruler_anchor = Some(at);
        self.rt.ruler_placing = true;
        self.usage("ruler key");
    }

    /// Ruler end `i` to `p` (page points). Snapped (the setting, unless `free`: Shift held), the ruler stays level:
    /// the other end follows on its axis, taking `p`'s Y on a horizontal ruler and its X on a vertical one. The axis
    /// is the ruler's own, or while a new ruler is laid, the larger of dx and dy from its first end. With `lines`
    /// (Alt not held), `p` first snaps to the drawing's lines ([`Self::line_snap`]), each coordinate on its own on
    /// a level ruler.
    fn move_ruler_end(&mut self, i: usize, p: [f32; 2], free: bool, lines: bool) {
        // Level would pull the other end off the feature it snapped to
        let snap = self.rt.settings.ruler_snap
            && !free
            && !matches!(self.tool, Tool::MeasureFootprint | Tool::MeasureAcross);
        self.rt.snap = if lines { self.end_snap(p, snap) } else { None };
        self.rt.end_snaps[i] = self.rt.snap.as_ref().map(|s| s.kind);
        let p = self.rt.snap.as_ref().map_or(p, |s| s.at);
        let anchor = self.rt.ruler_anchor;
        let Some(r) = &mut self.ruler else { return };
        let o = 1 - i;
        let (from, to) = match anchor {
            Some(a) => (a, p),
            None => (r[o], r[i]),
        };
        r[i] = p;
        if snap {
            let a = anchor.unwrap_or(r[o]);
            r[o] = if (to[0] - from[0]).abs() >= (to[1] - from[1]).abs() {
                [a[0], p[1]]
            } else {
                [p[0], a[1]]
            };
        } else if let Some(a) = anchor {
            r[o] = a;
        }
    }

    /// Where a ruler end at `p` (page points) snaps to the current page's lines, within the setting's pixels at
    /// the view's zoom; `level`: each coordinate on its own ([`geometry::PageGeometry::snap`])
    fn line_snap(&self, p: [f32; 2], level: bool) -> Option<Snap> {
        let g = self.rt.pdf.as_ref()?.geometry(self.page)?;
        g.snap(p, self.rt.settings.line_snap_px / self.zoom, level)
    }

    /// Where a ruler end at `p` snaps in the current mode: to the footprint's pads when measuring the footprint, to
    /// either when measuring across ([`Self::across_snap`]), else to the drawing's lines
    fn end_snap(&self, p: [f32; 2], level: bool) -> Option<Snap> {
        match self.tool {
            Tool::MeasureFootprint => self.pad_snap(p),
            Tool::MeasureAcross => self.across_snap(p),
            _ => self.line_snap(p, level),
        }
    }

    /// Measure across: the footprint's feature or the drawing's line nearest `p`, each within its own reach; when
    /// both are in reach the nearer wins, and with Ctrl held the other (VIEW-29)
    fn across_snap(&self, p: [f32; 2]) -> Option<Snap> {
        let d = |s: &Snap| (s.at[0] - p[0]).hypot(s.at[1] - p[1]);
        match (self.pad_snap(p), self.line_snap(p, false)) {
            (Some(f), Some(l)) => {
                let fp_nearer = d(&f) <= d(&l);
                Some(if fp_nearer != self.rt.other_source {
                    f
                } else {
                    l
                })
            }
            (f, l) => f.or(l),
        }
    }

    /// The footprint's pad centre or pad side middle, or a model view's corner, nearest `p` (page points), within twice the line snap's
    /// pixels (at least 20) at the view's zoom
    fn pad_snap(&self, p: [f32; 2]) -> Option<Snap> {
        let reach = self.rt.settings.line_snap_px.max(10.0) * 2.0 / self.zoom;
        let fp = if self.footprint_shown() {
            &self.rt.fp_snaps[..]
        } else {
            &[]
        };
        let model = self.model_shown();
        let pads = fp.iter().map(|s| {
            let kind = if s.centre {
                SnapKind::PadCentre
            } else {
                SnapKind::PadSide
            };
            (self.fp_to_page(s.at), kind)
        });
        pads.chain(self.model_view_snaps().filter(|_| model))
            .map(|(at, kind)| (at, kind, (at[0] - p[0]).hypot(at[1] - p[1])))
            .filter(|(_, _, d)| *d <= reach)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(at, kind, _)| Snap {
                at,
                kind,
                segs: Vec::new(),
            })
    }

    /// A new ruler's first end at `p`: snapped (to the drawing's lines or the pads, by the mode) with `lines`,
    /// shown so
    fn start_point(&mut self, p: [f32; 2], lines: bool) -> [f32; 2] {
        self.rt.snap = if lines { self.end_snap(p, false) } else { None };
        self.rt.end_snaps = [self.rt.snap.as_ref().map(|s| s.kind); 2];
        self.rt.snap.as_ref().map_or(p, |s| s.at)
    }

    /// The number the dimension prints between the ruler's ends, on the current page
    fn dimension_number(&self) -> Option<DimNumber> {
        let [a, b] = self.ruler?;
        self.rt
            .pdf
            .as_ref()?
            .geometry(self.page)?
            .dimension_number(a, b)
    }

    /// The dimension's number sets the scale from the ruler: the dimension key or a click on its chip
    fn use_dimension_number(&mut self) {
        if self.tool.measures() {
            return;
        }
        let Some(n) = self.dimension_number() else {
            return;
        };
        self.rt.ruler_mm = n.text.replace(',', ".");
        self.rt.length_box = false;
        self.set_scale_from_ruler();
        self.usage("dimension number");
    }

    /// The ruler zoom key: in on the first end, then on the other, then back to the view before, the length field
    /// taking the keyboard
    fn ruler_zoom_key(&mut self, canvas: Rect) {
        let Some(r) = self.ruler else { return };
        self.rt.ruler_placing = false;
        let next = match self.rt.ruler_focus {
            None => Some(0),
            Some(0) => Some(1),
            Some(_) => None,
        };
        match next {
            Some(i) => {
                let (zoom, _) = *self.rt.overview.get_or_insert((self.zoom, self.pan));
                self.zoom = (zoom * self.rt.settings.ruler_zoom.max(1.0)).clamp(0.05, 400.0);
                let p = r[i];
                self.pan = [
                    canvas.width() / 2.0 - p[0] * self.zoom,
                    canvas.height() / 2.0 - p[1] * self.zoom,
                ];
                if !self.tool.ruler() {
                    self.set_tool(Tool::Scale);
                }
                self.rt.ruler_focus = Some(i);
                self.usage("ruler zoom");
            }
            None if self.tool.measures() => self.ruler_done(),
            None => self.scale_key(),
        }
    }

    /// The scale key: out of the ruler step, back to the view before any zoom on an end, the ruler's length asked
    /// in a box in the middle of the canvas, empty; Enter there sets the scale and makes the footprint the one to
    /// move, Esc leaves it
    fn scale_key(&mut self) {
        if self.ruler.is_none() || self.tool.measures() {
            return;
        }
        self.ruler_done();
        self.rt.ruler_mm.clear();
        self.rt.length_box = true;
        self.usage("scale key");
    }

    /// The box asking the ruler's length, in the middle of `canvas`: the number typed large, in mm; Enter sets the
    /// scale, Esc leaves the box without one
    fn length_box(&mut self, ctx: &egui::Context, canvas: Rect, id: Id) {
        let (mut set, mut cancel) = (false, false);
        egui::Area::new(id.with("ruler length box"))
            .order(egui::Order::Foreground)
            .fixed_pos(canvas.center())
            .pivot(Align2::CENTER_CENTER)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .inner_margin(16.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new("The ruler's length").size(16.0));
                        ui.horizontal(|ui| {
                            let r = ui.add(
                                TextEdit::singleline(&mut self.rt.ruler_mm)
                                    .font(FontId::monospace(40.0))
                                    .desired_width(200.0)
                                    .horizontal_align(egui::Align::RIGHT)
                                    .id(id.with("ruler length")),
                            );
                            ui.label(RichText::new("mm").size(40.0));
                            let (enter, esc) = ui.input(|i| {
                                (
                                    i.key_pressed(egui::Key::Enter),
                                    i.key_pressed(egui::Key::Escape),
                                )
                            });
                            set = enter;
                            cancel = esc;
                            // Only when it lacks the keyboard: each request interrupts the input method, which on
                            // Wayland loses what was typed and wakes the next frame
                            if !set && !cancel && !r.has_focus() {
                                r.request_focus();
                            }
                        });
                        ui.label(RichText::new("Enter sets the scale · Esc leaves it").weak());
                    });
            });
        self.rt.typing_mm = self.rt.length_box;
        if set {
            self.rt.length_box = false;
            self.set_scale_from_ruler();
        } else if cancel {
            self.rt.length_box = false;
        }
    }

    /// The keys as the settings name them; a name that is no key leaves its step without one
    fn keys(&self) -> KeyMap {
        KeyMap::from(&self.rt.settings.keys)
    }

    /// One line on the canvas' keys and mouse
    fn help_line(&self) -> String {
        let k = self.keys();
        let n = key_name;
        format!(
            "Mode {}: {} move · {} ruler, setting the scale · {} measure the PDF · {} measure the footprint · \
             {} measure across, footprint to drawing (Ctrl: the other source) · {} select the drawing, {} saves it as DXF · a mode's key again, {} or Esc: back to Move\n\
             {} full width · {} ruler: one end, {} the other · {} zoom on a ruler end, again the other, again back · \
             {} type the ruler's length, Enter sets the scale · {} the dimension's number sets it · \
             {} · {}\n{} turn 90° · {} bottom view · {} blink · {} copper/mask/paste · {} invert the page · \
             arrows nudge (Shift: 10×) · {} the footprint's centre {} · PgUp/PgDn page · wheel zoom · a drag on the empty page, right or middle drag pans · double click: the footprint's origin to the pointer, double \
             right click: the model's · right click on the model: add a projection, or take the one clicked off · \
             {} the model as silhouettes or 3D ({}) · {}, {}, the arrows, blink and the puck act on what is under the pointer, else \
             what it was last over, marked ({}) · {} {} · \
             3D: SpaceMouse tilt, roll and twist or Ctrl+drag turn it, letting go lands on a side (Alt: free) · \
             {} the model onto the footprint · {} hides or shows the footprint, {} the model · hold {}: the page alone · {} X-ray · {} reload from disk\n\
             {} accept · {} next to review · {} write a review note · SpaceMouse: the puck {} ({} switches), push away zooms out, while a drag holds something it carries it · \
             tap the left button for the ruler, the right one to switch · hold one for its ring, both for Accept",
            self.tool.name(),
            n(k.move_tool),
            n(k.ruler),
            n(k.measure_pdf),
            n(k.measure_footprint),
            n(k.measure_across),
            n(k.select),
            n(k.save_dxf),
            n(k.move_tool),
            n(k.full_width),
            n(k.ruler),
            n(k.ruler),
            n(k.ruler_zoom),
            n(k.scale),
            n(k.dimension),
            if self.rt.settings.ruler_snap {
                "the ruler snaps level, Shift: any angle"
            } else {
                "the ruler at any angle (Settings: snap)"
            },
            if self.rt.settings.line_snap_px > 0.0 {
                "its ends snap to the drawing's lines, Alt: free"
            } else {
                "its ends free of the drawing's lines (Settings: snap)"
            },
            n(k.rotate),
            n(k.mirror),
            n(k.blink),
            n(k.cu_layer),
            n(k.invert),
            n(k.centre_snap),
            if self.centre_snap_on() {
                "snaps to the drawing's lines as it moves, Alt: free"
            } else {
                "free of the drawing's lines (snap off)"
            },
            n(k.model_look),
            self.model_views.look.name(),
            n(k.rotate),
            n(k.mirror),
            self.moving_name(),
            n(k.model_view),
            match self.model_views.look {
                modelviews::ModelLook::Silhouettes => "the next model view",
                modelviews::ModelLook::Solid => "the 3D model to the next side",
            },
            n(k.model_on_footprint),
            n(k.hide_footprint),
            n(k.hide_model),
            n(k.peek),
            n(k.xray),
            n(k.reload),
            n(k.accept),
            n(k.next),
            n(k.note),
            self.puck_moves_line(),
            n(k.puck),
        )
    }

    /// What the ruler step waits for, when it is on
    fn ruler_hint(&self) -> Option<String> {
        let k = self.keys();
        let what = match self.tool {
            Tool::MeasurePdf => "Measuring the PDF",
            Tool::MeasureFootprint => "Measuring the footprint",
            Tool::MeasureAcross => "Measuring across",
            Tool::Select => return Some(self.select_hint()),
            Tool::MeasureModel => return None,
            Tool::Move | Tool::Scale => "Ruler",
        };
        if self.rt.ruler_placing {
            return Some(format!(
                "{what}: point at the other end and press {} or click",
                key_name(k.ruler)
            ));
        }
        match self.rt.ruler_focus {
            Some(0) => Some(format!(
                "{what}, first end: click or drag where it belongs exactly; {} for the other end",
                key_name(k.ruler_zoom)
            )),
            Some(_) if self.tool.measures() => Some(format!(
                "{what}, other end: click or drag where it belongs exactly; {} back",
                key_name(k.ruler_zoom)
            )),
            Some(_) => Some(format!(
                "Ruler, other end: click or drag where it belongs exactly; {} to type its length",
                key_name(k.scale)
            )),
            None if self.rt.typing_mm => {
                Some("Ruler: type its length in mm, Enter sets the scale, Esc leaves it".into())
            }
            None => None,
        }
    }

    /// Page points to screen
    fn to_screen(&self, canvas: Rect, p: [f32; 2]) -> Pos2 {
        canvas.min + vec2(self.pan[0], self.pan[1]) + vec2(p[0], p[1]) * self.zoom
    }

    fn to_page(&self, canvas: Rect, s: Pos2) -> [f32; 2] {
        let v = (s - canvas.min - vec2(self.pan[0], self.pan[1])) / self.zoom;
        [v.x, v.y]
    }

    /// Footprint millimetres to page points
    fn fp_to_page(&self, p: outline::P) -> [f32; 2] {
        self.placed(&self.place, p)
    }

    /// Millimetres placed on the page by `place` (the footprint's, or a model view's) to page points
    fn placed(&self, place: &Placement, p: outline::P) -> [f32; 2] {
        let p = if place.mirror { [-p[0], p[1]] } else { p };
        let r = outline::rotate(p, place.rotation as f64);
        let k = 1.0 / self.mm_per_point();
        [
            place.origin[0] + (r[0] * k) as f32,
            place.origin[1] + (r[1] * k) as f32,
        ]
    }

    /// The modes above the canvas, the one on highlighted, each with its key: what the mouse does is never a hidden
    /// state. A mode's button or key again goes back to Move, as do the Move key and Esc.
    fn mode_bar(&mut self, ui: &mut Ui) {
        let k = self.keys();
        let pdf = self.rt.pdf.as_ref().is_some_and(|p| p.page_count() > 0);
        let fp = !self.rt.items.is_empty();
        let mut pick = None;
        let mut toggle_3d = false;
        let mut cycle_view = false;
        let mut on_footprint = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Mode");
            for (t, key, why) in [
                (Tool::Move, k.move_tool, None),
                (
                    Tool::Scale,
                    k.ruler,
                    (!pdf).then_some("open the datasheet first: the ruler lies on its drawing"),
                ),
                (
                    Tool::MeasurePdf,
                    k.measure_pdf,
                    (!pdf).then_some("open the datasheet first: the ruler lies on its drawing"),
                ),
                (
                    Tool::MeasureFootprint,
                    k.measure_footprint,
                    (!fp).then_some("no footprint shown: pick a symbol"),
                ),
                (
                    Tool::Select,
                    k.select,
                    (!pdf).then_some("open the datasheet first: the pieces are its drawing's"),
                ),
                (Tool::MeasureModel, k.measure_model, self.model_blocker()),
                (Tool::MeasureAcross, k.measure_across, self.across_blocker()),
            ] {
                let text = format!("{} · {}", t.name(), key_name(key));
                let r = ui.add_enabled(
                    why.is_none() || self.tool == t,
                    Button::selectable(self.tool == t, text),
                );
                let r = match why {
                    Some(why) => r.on_disabled_hover_text(why),
                    None => r.on_hover_text(t.what()),
                };
                if r.clicked() {
                    pick = Some(t);
                }
            }
            ui.separator();
            let why = self.model_blocker();
            let r = ui.add_enabled(
                why.is_none() || self.view_3d,
                Button::selectable(self.view_3d, format!("3D · {}", key_name(k.view_3d))),
            );
            let r = match why {
                Some(why) => r.on_disabled_hover_text(why),
                None => r.on_hover_text(
                    "the canvas shows the footprint's 3D model in place of the page",
                ),
            };
            if r.clicked() {
                toggle_3d = true;
            }
            let r = ui.add_enabled(
                why.is_none() || self.xray,
                Button::selectable(self.xray, format!("X-ray · {}", key_name(k.xray))),
            );
            let r = match why {
                Some(why) => r.on_disabled_hover_text(why),
                None => r.on_hover_text(
                    "the 3D model see-through, in the 3D view and over the page: the faces faded, the edges behind \
                     them drawn too (thin or dashed: Settings)",
                ),
            };
            if r.clicked() {
                self.toggle_xray();
            }
            // How the model is shown over the page and what Move moves (VIEW-24, VIEW-27), always in sight
            ui.separator();
            self.model_switches(ui, false);
            let next = match self.model_views.look {
                modelviews::ModelLook::Silhouettes => "Next view",
                modelviews::ModelLook::Solid => "Next side",
            };
            let r = ui.add_enabled(
                why.is_none(),
                Button::new(format!("{next} · {}", key_name(k.model_view))),
            );
            let r = match why {
                Some(why) => r.on_disabled_hover_text(format!("no model views: {why}")),
                None => r.on_hover_text(match self.model_views.look {
                    modelviews::ModelLook::Silhouettes => {
                        "the next of the model's views picked, moving, shown"
                    }
                    modelviews::ModelLook::Solid => "the 3D model turned to the next side",
                }),
            };
            if r.clicked() {
                cycle_view = true;
            }
            let r = ui.add_enabled(
                why.is_none(),
                Button::new(format!("On footprint · {}", key_name(k.model_on_footprint))),
            );
            let r = match why {
                Some(why) => r.on_disabled_hover_text(format!("no model: {why}")),
                None => r.on_hover_text(modelviews::ON_FOOTPRINT_HINT),
            };
            if r.clicked() {
                on_footprint = true;
            }
            // Perspective over the page, for the 3D model (VIEW-32); always there, so the bar never wraps anew
            let solid = self.model_views.look == modelviews::ModelLook::Solid;
            let on = self.model_views.solid.perspective;
            let r = ui.add_enabled(
                why.is_none() && solid,
                Button::selectable(on && solid, "Perspective"),
            );
            let r = match why {
                Some(why) => r.on_disabled_hover_text(format!("no model: {why}")),
                None if !solid => r.on_disabled_hover_text(format!(
                    "the silhouettes are flat views: perspective is for the 3D model ({} switches to it)",
                    key_name(k.model_look)
                )),
                None => r.on_hover_text(solid::PERSPECTIVE_HINT),
            };
            if r.clicked() {
                self.set_perspective(!on);
            }
            ui.separator();
            self.shown_switches(ui);
            // The footprint's centre snapping to the drawing's lines as it moves (VIEW-35)
            let on = self.centre_snap_on();
            let r = ui
                .add(Button::selectable(
                    on,
                    format!("Centre snap · {}", key_name(k.centre_snap)),
                ))
                .on_hover_text(format!(
                    "while the footprint moves (a drag, the arrows, the SpaceMouse) its centre {} the drawing's lines: \
                     a line's end, two lines crossing, else onto a line; Alt held frees a move",
                    if on { "snaps to" } else { "is free of" }
                ));
            if r.clicked() {
                self.toggle_centre_snap();
            }
            // What a press drags, in Move; its room kept in the other modes
            let grab = self.grab_name(self.rt.hover_grab.unwrap_or(grab::Grab::Page));
            ui.add_visible(
                self.tool == Tool::Move,
                egui::Label::new(RichText::new(format!("drag: {grab}")).color(SNAP_COLOUR)),
            )
            .on_hover_text(
                "In Move a press drags what is under it, the one the pointer was last over first where two overlap; \
                 the empty page pans. The keys, turn, mirror and the SpaceMouse move what the switch picks",
            );
            // Its room kept in Move too, so the bar never wraps differently and the canvas never jumps
            ui.add_visible(
                self.tool != Tool::Move,
                egui::Label::new(
                    RichText::new(format!("{} or Esc: back to Move", key_name(k.move_tool))).weak(),
                ),
            );
        });
        if let Some(t) = pick {
            self.tool_key(t);
        }
        if toggle_3d {
            self.toggle_3d();
        }
        if cycle_view {
            self.cycle_model_view(ui.input(|i| i.time));
        }
        if on_footprint {
            self.model_on_footprint(ui.input(|i| i.time));
        }
        if self.tool == Tool::Select || !self.selection().is_empty() {
            self.dxf_bar(ui);
        }
    }

    /// The review note above the canvas: the text, measurements put in by the measuring rulers; Enter or Add
    /// appends it to the notes file, named beside it, with where the last one went
    fn note_bar(&mut self, ui: &mut Ui) {
        let k = self.keys();
        let file = self.notes_file();
        let mut add = false;
        ui.horizontal(|ui| {
            ui.label("Note");
            let r = ui.add(
                TextEdit::singleline(&mut self.rt.note)
                    .id_salt("review note")
                    .desired_width((ui.available_width() - 320.0).max(160.0))
                    .hint_text(format!(
                        "{} here; a measurement's + note button adds M1, M2, …; Enter adds it to the notes file",
                        key_name(k.note)
                    )),
            );
            if std::mem::take(&mut self.rt.focus_note) && !r.has_focus() {
                r.request_focus();
            }
            add = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let why = self.note_blocker();
            let b = ui.add_enabled(why.is_none(), Button::new("Add (Enter)"));
            let b = match &why {
                Some(w) => b.on_disabled_hover_text(w),
                None => b.on_hover_text(format!(
                    "appends the note with the symbol, the footprint, the datasheet and its page to {}",
                    file.as_ref().map_or(String::new(), |f| f.display().to_string())
                )),
            };
            add |= b.clicked();
            match (&self.rt.note_written, &file) {
                (Some(Err(e)), _) => {
                    ui.colored_label(Color32::RED, e);
                }
                (Some(Ok(f)), _) => {
                    ui.label(format!("added to {}", file_name(f)))
                        .on_hover_text(f.display().to_string());
                }
                (None, Some(f)) => {
                    ui.label(RichText::new(format!("→ {}", file_name(f))).weak())
                        .on_hover_text(f.display().to_string());
                }
                (None, None) => {}
            }
        });
        if add {
            self.add_note();
        }
    }

    /// Why a note can't be added now, when it can't
    fn note_blocker(&self) -> Option<String> {
        if self.rt.note.trim().is_empty() {
            return Some("write the note first".into());
        }
        if self.rt.sourced.is_none() {
            return Some("no footprint shown: pick a symbol first".into());
        }
        if self.notes_file().is_none() {
            return Some(format!(
                "no project or library to put \"{}\" beside: give the notes file a path of its own in Settings",
                self.rt.settings.notes_file
            ));
        }
        None
    }

    /// The folder of the project or library under review, where the notes file goes by default
    fn notes_dir(&self) -> Option<PathBuf> {
        let parent = |p: &Path| p.parent().map(Path::to_path_buf);
        if let Some(t) = &self.rt.target {
            return match &t.from {
                SymbolsFrom::Library { library, project } => {
                    let l = Path::new(library);
                    if l.exists() {
                        parent(l)
                    } else {
                        Some(project.clone())
                    }
                }
                from @ SymbolsFrom::Project(_) => Some(from.dir()),
            };
        }
        match &self.rt.sourced.as_ref()?.source {
            FootprintSource::File(p) => parent(p),
            FootprintSource::Board { board, .. } => parent(board),
            FootprintSource::Library { project, .. } => Some(project.clone()),
        }
    }

    /// The review notes file ([`notes::file`])
    fn notes_file(&self) -> Option<PathBuf> {
        notes::file(&self.rt.settings.notes_file, self.notes_dir().as_deref())
    }

    /// How the library names the datasheet open, asked once per file: as a command that opens it, else the file
    fn datasheet_name(&mut self) -> Option<String> {
        let path = self.datasheet.clone()?;
        if self.rt.doc_name.as_ref().is_none_or(|(p, _)| *p != path) {
            let cmd = self.rt.settings.library_name.clone();
            let name = match &self.rt.namer {
                Some(n) => n(&path),
                None if cmd.is_empty() => Ok(None),
                None => notes::run_library_name(&cmd, &path),
            };
            self.rt.doc_name = Some((path.clone(), name));
        }
        Some(match &self.rt.doc_name {
            Some((_, Ok(Some(n)))) => n.clone(),
            _ => format!("`{}`", path.display()),
        })
    }

    /// The footprint shown as the symbol's Footprint field names it; a footprint alone by its own name
    fn footprint_name(&self) -> Option<String> {
        let s = self.rt.sourced.as_ref()?;
        let field = self
            .target_row()
            .and_then(|r| r.footprint().map(String::from));
        Some(field.unwrap_or_else(|| match &s.source {
            FootprintSource::Library { lib_id, .. } => lib_id.clone(),
            _ => s.lib_id().to_string(),
        }))
    }

    /// The note into the notes file with what it is about; the field emptied for the next, whose measurements
    /// count from M1 again
    fn add_note(&mut self) {
        if self.note_blocker().is_some() {
            return;
        }
        let (Some(file), Some(footprint)) = (self.notes_file(), self.footprint_name()) else {
            return;
        };
        let datasheet = self.datasheet_name();
        let when = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        let note = notes::Note {
            symbol: self.rt.target.as_ref().map(|t| t.name.clone()),
            footprint,
            page: datasheet.as_ref().map(|_| self.page + 1),
            datasheet,
            when,
            text: self.rt.note.clone(),
        };
        let written = notes::append(&file, &note).map(|()| file);
        if written.is_ok() {
            self.rt.note.clear();
            self.rt.measure_count = 0;
            // The ruler shown is in no note now: moved, it is a new measurement
            if let Some(m) = &mut self.rt.measured {
                m.text.clear();
            }
            self.usage("note");
        }
        self.rt.note_written = Some(written);
    }

    /// The drawing's pieces on the page shown
    fn page_prims(&self) -> &[prims::Prim] {
        self.rt
            .pdf
            .as_ref()
            .and_then(|p| p.geometry(self.page))
            .map_or(&[], |g| g.prims.as_slice())
    }

    /// The pieces selected on the page shown
    fn selection(&self) -> &[usize] {
        if self.rt.selected_page == self.page {
            &self.rt.selected
        } else {
            &[]
        }
    }

    /// Nothing selected, as on a datasheet just opened
    fn clear_selection(&mut self) {
        self.rt.selected.clear();
        self.rt.select_hover = None;
        self.rt.select_box = None;
        self.rt.select_box_end = None;
    }

    /// How near (page points) a click picks a piece: the line snap's pixels, at least 6, at the view's zoom
    fn select_reach(&self) -> f32 {
        self.rt.settings.line_snap_px.max(6.0) / self.zoom
    }

    /// A click in the Select mode at `p` (page points): the piece there in or out of the selection; on nothing,
    /// the selection dropped unless `add` (Shift held)
    fn select_click(&mut self, p: [f32; 2], add: bool) {
        if self.rt.selected_page != self.page {
            self.clear_selection();
            self.rt.selected_page = self.page;
        }
        match prims::pick(self.page_prims(), p, self.select_reach()) {
            Some(i) => match self.rt.selected.binary_search(&i) {
                Ok(at) => {
                    self.rt.selected.remove(at);
                }
                Err(at) => self.rt.selected.insert(at, i),
            },
            None if !add => self.rt.selected.clear(),
            None => {}
        }
        self.usage("select click");
    }

    /// A box from `a` to `b` (page points) let go: the pieces wholly inside it are the selection, or are added to
    /// it with `add` (Shift held)
    fn select_in_box(&mut self, a: [f32; 2], b: [f32; 2], add: bool) {
        if self.rt.selected_page != self.page || !add {
            self.rt.selected.clear();
            self.rt.selected_page = self.page;
        }
        let mut inside = prims::in_box(self.page_prims(), a, b);
        inside.extend_from_slice(&self.rt.selected);
        inside.sort_unstable();
        inside.dedup();
        self.rt.selected = inside;
        self.usage("select box");
    }

    /// What the Select mode waits for
    fn select_hint(&self) -> String {
        let k = self.keys();
        let n = self.selection().len();
        if self.rt.select_box.is_some() {
            return "Select: let go to pick what is wholly inside the box (Shift: added to the selection)".into();
        }
        let save = match self.dxf_blocker() {
            None => format!("{} saves the {n} as DXF", key_name(k.save_dxf)),
            Some(why) => format!("Save: {why}"),
        };
        format!(
            "Select: click a line, arc or shape (again: drops it) · drag a box around some · Shift adds · {n} \
             selected · {save}"
        )
    }

    /// Why the selection can't be saved as DXF now, when it can't
    fn dxf_blocker(&self) -> Option<String> {
        let k = self.keys();
        if self.selection().is_empty() {
            return Some(format!(
                "select pieces of the drawing first (Select, {})",
                key_name(k.select)
            ));
        }
        if self.rt.sourced.is_none() {
            return Some("no footprint shown: pick a symbol first, the DXF is in its frame".into());
        }
        match &self.scale {
            None => {
                return Some(format!(
                    "set the drawing's scale first (Scale, {}): the DXF is in mm",
                    key_name(k.ruler)
                ));
            }
            Some(s) if s.page != self.page => {
                return Some(format!(
                    "the scale was set on page {}: set it again on this page, the DXF is in mm",
                    s.page + 1
                ));
            }
            Some(_) => {}
        }
        if self.notes_file().is_none() {
            return Some(format!(
                "no project or library to put the DXF beside: give the notes file \"{}\" a path of its own in \
                 Settings",
                self.rt.settings.notes_file
            ));
        }
        None
    }

    /// The next DXF's file: beside the notes file, `<symbol>-p<page>-<n>.dxf`, the first n not taken
    fn dxf_file(&self) -> Option<PathBuf> {
        let dir = self.notes_file()?.parent()?.to_path_buf();
        let name = match (&self.rt.target, &self.rt.sourced) {
            (Some(t), _) => t.name.clone(),
            (None, Some(s)) => s.lib_id().to_string(),
            (None, None) => return None,
        };
        let stem: String = name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '+') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        (1..)
            .map(|n| dir.join(format!("{stem}-p{}-{n}.dxf", self.page + 1)))
            .find(|f| !f.exists())
    }

    /// The selection as a DXF in the footprint's mm (through the scale and the footprint's placement) beside the
    /// notes file; its name goes into the note
    fn save_dxf(&mut self) {
        if self.dxf_blocker().is_some() {
            return;
        }
        let Some(file) = self.dxf_file() else { return };
        let to = dxf::ToFootprint {
            origin: [self.place.origin[0] as f64, self.place.origin[1] as f64],
            rotation: self.place.rotation as f64,
            mirror: self.place.mirror,
            mm_per_point: self.mm_per_point(),
        };
        let all = self.page_prims();
        let picked: Vec<&prims::Prim> = self
            .selection()
            .iter()
            .filter_map(|&i| all.get(i))
            .collect();
        let entities = dxf::entities(&picked, &to, self.rt.settings.dxf_tolerance_mm);
        let footprint = self.footprint_name().unwrap_or_default();
        let mut comments = vec![format!(
            "better_erc footprint review: {} pieces of the datasheet drawing",
            picked.len()
        )];
        if let Some(t) = &self.rt.target {
            comments.push(format!("symbol {}", t.name));
        }
        comments.push(format!("footprint {footprint}"));
        if let Some(d) = &self.datasheet {
            comments.push(format!(
                "datasheet {}, page {}",
                file_name(d),
                self.page + 1
            ));
        }
        comments.push(format!(
            "mm in the footprint's frame, its origin at 0,0, Y up (KiCad: Import Graphics at 0,0); {:.6} mm per PDF \
             point",
            to.mm_per_point
        ));
        let text = dxf::write(&entities, &comments);
        let written = std::fs::write(&file, text)
            .map(|()| file.clone())
            .map_err(|e| format!("can't write {}: {e}", file.display()));
        if written.is_ok() {
            let name = file_name(&file);
            self.append_to_note(&format!("DXF `{name}`"));
            self.usage("dxf");
        }
        self.rt.dxf_written = Some(written);
    }

    /// Under the mode bar while selecting or with a selection: how many, Save and Clear, and where the last DXF
    /// went
    fn dxf_bar(&mut self, ui: &mut Ui) {
        let k = self.keys();
        let n = self.selection().len();
        let (mut save, mut clear) = (false, false);
        ui.horizontal(|ui| {
            ui.label(format!("{n} selected"));
            let why = self.dxf_blocker();
            let b = ui.add_enabled(
                why.is_none(),
                Button::new(format!("Save DXF · {}", key_name(k.save_dxf))),
            );
            let b = match &why {
                Some(w) => b.on_disabled_hover_text(w),
                None => b.on_hover_text(format!(
                    "the selection in the footprint's mm, its origin at 0,0, as {}; its name goes into the note",
                    self.dxf_file()
                        .map_or(String::new(), |f| f.display().to_string())
                )),
            };
            save = b.clicked();
            clear = ui
                .add_enabled(n > 0, Button::new("Clear"))
                .on_disabled_hover_text("nothing selected")
                .clicked();
            match &self.rt.dxf_written {
                Some(Ok(f)) => {
                    ui.label(format!("saved {}", file_name(f)))
                        .on_hover_text(f.display().to_string());
                }
                Some(Err(e)) => {
                    ui.colored_label(Color32::RED, e);
                }
                None => {}
            }
        });
        if save {
            self.save_dxf();
        }
        if clear {
            self.clear_selection();
        }
    }

    /// The selection over the page, and the piece a click would pick
    fn draw_selection(&self, painter: &egui::Painter, canvas: Rect) {
        let all = self.page_prims();
        let tol = prims::screen_tolerance(self.zoom);
        let draw = |i: usize, stroke: Stroke| {
            if let Some(p) = all.get(i) {
                let pts: Vec<Pos2> = p
                    .polyline(tol)
                    .into_iter()
                    .map(|q| self.to_screen(canvas, q))
                    .collect();
                painter.add(Shape::line(pts, stroke));
            }
        };
        for &i in self.selection() {
            draw(i, Stroke::new(2.5, SELECT_COLOUR));
        }
        if self.tool == Tool::Select
            && let Some(i) = self.rt.select_hover
        {
            draw(i, Stroke::new(2.0, SELECT_COLOUR.gamma_multiply(0.5)));
        }
        if let (Some(a), Some(b)) = (self.rt.select_box, self.rt.select_box_end) {
            let r = Rect::from_two_pos(self.to_screen(canvas, a), self.to_screen(canvas, b));
            painter.rect_filled(r, 0.0, SELECT_COLOUR.gamma_multiply(0.1));
            painter.rect_stroke(
                r,
                0.0,
                Stroke::new(1.0, SELECT_COLOUR),
                egui::StrokeKind::Inside,
            );
        }
    }

    fn canvas(&mut self, ui: &mut Ui) {
        self.mode_bar(ui);
        self.note_bar(ui);
        let (canvas, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        self.rt.canvas = canvas;
        let painter = ui.painter_at(canvas);
        painter.rect_filled(canvas, 0.0, CANVAS_BACKGROUND);
        let ctx = ui.ctx().clone();
        let page_size = self.rt.pdf.as_ref().and_then(|p| p.page_size(self.page));
        if self.rt.fit_page
            && let Some([w, h]) = page_size
            && canvas.width() > 1.0
        {
            self.zoom = (canvas.width() / w).min(canvas.height() / h) * 0.98;
            self.pan = [
                (canvas.width() - w * self.zoom) / 2.0,
                (canvas.height() - h * self.zoom) / 2.0,
            ];
            self.rt.fit_page = false;
        }
        if self.rt.fit_width
            && let Some([w, _]) = page_size
            && canvas.width() > 1.0
        {
            // Full width, the page point in the middle of the view staying at the same height
            let mid = self.to_page(canvas, canvas.center());
            self.zoom = canvas.width() / w;
            self.pan = [0.0, canvas.height() / 2.0 - mid[1] * self.zoom];
            self.rt.fit_width = false;
            self.rt.overview = None;
        }
        // A page still being read is fitted first: centred before, the footprint would take the middle of the last
        // view, off the page once the fit moves the view
        let page_pending = self.rt.fit_page
            && self
                .rt
                .pdf
                .as_ref()
                .is_some_and(|p| p.error.is_none() && page_size.is_none());
        if self.rt.center_footprint && !page_pending && canvas.width() > 1.0 {
            // The middle of the footprint's extent to the middle of the view
            let target = self.to_page(canvas, canvas.center());
            self.place.origin = target;
            if let Some((lo, hi)) = outline::extent(&self.rt.items) {
                let mid = self.fp_to_page([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]);
                self.place.origin = [2.0 * target[0] - mid[0], 2.0 * target[1] - mid[1]];
            }
            self.rt.center_footprint = false;
        }
        self.model_views_frame(&ctx, canvas);
        self.solid_frame(&ctx, canvas);
        // What a mouse drag holds and the page point under the pointer: the view moving under it (the puck, the
        // wheel) carries it along, the same spot of it staying under the pointer
        let holding = resp.dragged_by(egui::PointerButton::Primary);
        let held = self.held(&resp, canvas, ui.input(|i| i.modifiers.command));
        // Zoom at the pointer, pan with the secondary or middle button
        if resp.hovered() {
            let (scroll, zoom_delta, pointer) = ui.input(|i| {
                (
                    i.smooth_scroll_delta.y,
                    i.zoom_delta(),
                    i.pointer.hover_pos(),
                )
            });
            let factor = zoom_delta * (scroll / 400.0).exp();
            if factor != 1.0
                && let Some(at) = pointer
            {
                let before = self.to_page(canvas, at);
                self.zoom = (self.zoom * factor).clamp(0.05, 400.0);
                let after = self.to_screen(canvas, before);
                self.pan[0] += at.x - after.x;
                self.pan[1] += at.y - after.y;
            }
        }
        if resp.dragged_by(egui::PointerButton::Secondary)
            || resp.dragged_by(egui::PointerButton::Middle)
        {
            let d = resp.drag_delta();
            self.pan[0] += d.x;
            self.pan[1] += d.y;
        }
        // The SpaceMouse's puck
        self.puck_nav(&ctx, canvas, resp.hover_pos(), holding);
        let (now, free) = ui.input(|i| (i.time, i.modifiers.alt));
        self.carry(canvas, held, free, now);
        // The page, inverted (white-ish on black) when asked: the picture's colours, not the footprint's
        let invert = self.page_inverted();
        if let (Some(pdf), Some([w, h])) = (&mut self.rt.pdf, page_size) {
            let ppp = ctx.pixels_per_point();
            let want = (self.zoom * ppp)
                .max(0.5)
                .log2()
                .ceil()
                .exp2()
                .min(self.rt.settings.max_render_scale);
            pdf.want(&ctx, self.page, want);
            let rect = Rect::from_min_size(
                canvas.min + vec2(self.pan[0], self.pan[1]),
                vec2(w, h) * self.zoom,
            );
            let inverted_tex: Option<egui::TextureId> = invert
                .then(|| pdf.inverted(&ctx).map(|(_, id, _)| id))
                .flatten();
            match &pdf.picture {
                Some(pic) if pic.page == self.page => {
                    let tex = inverted_tex.unwrap_or(pic.texture.id());
                    painter.image(
                        tex,
                        rect,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                _ => {
                    let (bg, fg) = if invert {
                        (Color32::from_gray(15), Color32::DARK_GRAY)
                    } else {
                        (Color32::WHITE, Color32::GRAY)
                    };
                    painter.rect_filled(rect, 0.0, bg);
                    painter.text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        "drawing the page…",
                        FontId::proportional(14.0),
                        fg,
                    );
                }
            }
        } else {
            painter.text(
                canvas.center() - vec2(0.0, 40.0),
                Align2::CENTER_CENTER,
                if self.rt.sourced.is_some() {
                    "Open its datasheet (left): the Datasheet field's file, the library search or a PDF"
                } else {
                    "Pick a symbol (left): its footprint and datasheet follow"
                },
                FontId::proportional(16.0),
                Color32::LIGHT_GRAY,
            );
        }
        // Primary drag: the footprint or the ruler
        let pointer_page = resp.interact_pointer_pos().map(|p| self.to_page(canvas, p));
        let hover_page = resp.hover_pos().map(|p| self.to_page(canvas, p));
        // The ruler key's other end follows the pointer; a click leaves it there
        // Shift: the ruler at any angle, not snapped level; Alt: free of the drawing's lines
        let (free, lines, other) =
            ui.input(|i| (i.modifiers.shift, !i.modifiers.alt, i.modifiers.command));
        self.rt.other_source = other;
        self.rt.snap = None;
        let now = ctx.input(|i| i.time);
        if self.rt.ruler_placing
            && self.ruler.is_some()
            && let Some(p) = hover_page
        {
            self.move_ruler_end(1, p, free, lines);
            if resp.clicked() {
                self.rt.ruler_placing = false;
                self.rt.ruler_anchor = None;
            }
        }
        // An end zoomed in on goes where a click or a drag puts it
        if let (true, Some(i), true, Some(p)) = (
            self.tool.ruler(),
            self.rt.ruler_focus,
            self.ruler.is_some(),
            pointer_page,
        ) && (resp.clicked() || resp.dragged_by(egui::PointerButton::Primary))
        {
            self.move_ruler_end(i, p, free, lines);
        } else if resp.dragged_by(egui::PointerButton::Primary) {
            match self.tool {
                // Ctrl+drag turns the shaded model (VIEW-27); Ctrl as this frame sees it
                Tool::Move if self.ctrl_turns(other) => {
                    self.solid_drag(resp.drag_delta());
                }
                // What is under the press moves; the empty page pans (VIEW-32)
                Tool::Move => {
                    if resp.drag_started() || self.rt.grab.is_none() {
                        let start = resp
                            .interact_pointer_pos()
                            .map(|s| s - resp.drag_delta())
                            .unwrap_or_default();
                        let g = self.grab_at(self.to_page(canvas, start));
                        if g != grab::Grab::Page {
                            self.rt.aim = g;
                        }
                        self.rt.grab = Some(g);
                        self.centre_restart();
                    }
                    let delta = resp.drag_delta();
                    let zoom = self.zoom;
                    if self.rt.grab == Some(grab::Grab::Footprint) {
                        // Its centre snaps to the drawing's lines (VIEW-35)
                        self.move_footprint([delta.x / zoom, delta.y / zoom], !lines, now);
                    } else if let Some(place) = self.rt.grab.and_then(|g| self.grab_place_mut(g)) {
                        place.origin[0] += delta.x / zoom;
                        place.origin[1] += delta.y / zoom;
                    } else {
                        self.pan[0] += delta.x;
                        self.pan[1] += delta.y;
                    }
                }
                Tool::Select => {
                    if resp.drag_started() {
                        let start = resp
                            .interact_pointer_pos()
                            .map(|s| s - resp.drag_delta())
                            .unwrap_or_default();
                        self.rt.select_box = Some(self.to_page(canvas, start));
                    }
                    self.rt.select_box_end = pointer_page;
                }
                // Not on the page: the 3D view has its own canvas
                Tool::MeasureModel => {}
                Tool::Scale | Tool::MeasurePdf | Tool::MeasureFootprint | Tool::MeasureAcross => {
                    if let Some(p) = pointer_page {
                        if resp.drag_started() {
                            let start = resp
                                .interact_pointer_pos()
                                .map(|s| s - resp.drag_delta())
                                .unwrap_or_default();
                            let near = self.ruler.and_then(|r| {
                                (0..2).find(|i| {
                                    (self.to_screen(canvas, r[*i]) - start).length() < 8.0
                                })
                            });
                            match near {
                                Some(i) => self.rt.ruler_end = Some(i),
                                None => {
                                    let s = self.start_point(self.to_page(canvas, start), lines);
                                    self.ruler = Some([s, s]);
                                    self.rt.measured = None;
                                    self.rt.ruler_anchor = Some(s);
                                    self.rt.ruler_end = Some(1);
                                }
                            }
                        }
                        if let Some(i) = self.rt.ruler_end {
                            self.move_ruler_end(i, p, free, lines);
                        }
                    }
                }
            }
        }
        if let Some(p) = pointer_page.or(hover_page) {
            self.bring_to_pointer(&resp, p);
        }
        self.model_menu(&ctx, &resp, pointer_page.or(hover_page), ui.id());
        // The Select mode: a box let go selects what is in it, a click the piece at the pointer
        if self.tool == Tool::Select {
            if resp.drag_stopped()
                && let (Some(a), Some(b)) = (
                    self.rt.select_box.take(),
                    pointer_page.or(self.rt.select_box_end),
                )
            {
                self.rt.select_box_end = None;
                self.select_in_box(a, b, free);
            } else if resp.clicked()
                && let Some(p) = pointer_page
            {
                self.select_click(p, free);
            }
            self.rt.select_hover = hover_page
                .filter(|_| self.rt.select_box.is_none())
                .and_then(|p| prims::pick(self.page_prims(), p, self.select_reach()));
        } else {
            self.rt.select_box = None;
            self.rt.select_box_end = None;
            self.rt.select_hover = None;
        }
        if resp.drag_stopped() {
            self.rt.grab = None;
            self.centre_restart();
            self.rt.ruler_end = None;
            if !self.rt.ruler_placing {
                self.rt.ruler_anchor = None;
            }
        }
        // What the pointer moves onto aims the keys and the puck; off the canvas, over the empty page or with the
        // pointer still (a key that aimed at something keeps it) the last one stays
        self.rt.pointer_on_canvas = resp.hovered();
        let hover = resp.hover_pos();
        if let (Some(p), Some(at)) = (hover_page, hover)
            && !resp.dragged()
            && self.rt.aim_from != Some(at)
        {
            let g = self.grab_at(p);
            if g != grab::Grab::Page {
                self.rt.aim = g;
            }
        }
        self.rt.aim_from = hover;
        // What a press in Move would drag, highlighted; the one dragged while a drag is on
        self.rt.hover_grab = if self.tool != Tool::Move || self.ctrl_turns(other) {
            None
        } else if resp.dragged_by(egui::PointerButton::Primary) {
            self.rt.grab
        } else {
            hover_page.map(|p| self.grab_at(p))
        };
        // Before an end is placed: where it would snap, at the pointer
        if self.tool.ruler()
            && self.rt.snap.is_none()
            && !resp.dragged_by(egui::PointerButton::Primary)
            && lines
            && let Some(p) = hover_page
        {
            self.rt.snap = self.end_snap(p, false);
        }
        // Keys while the pointer is over the canvas
        self.rt.peek = false;
        if resp.hovered() && !ctx.egui_wants_keyboard_input() {
            let km = self.keys();
            let (pressed, shift) = Pressed::read(ui, &km);
            self.rt.peek = pressed.peek;
            let step = if shift { 10.0 } else { 1.0 } / self.zoom;
            let p = pressed;
            let nudge = [
                (p.right as i32 - p.left as i32) as f32 * step,
                (p.down as i32 - p.up as i32) as f32 * step,
            ];
            if nudge != [0.0, 0.0] {
                if self.aimed() == grab::Grab::Footprint {
                    // Its centre snaps to the drawing's lines (VIEW-35); a run of presses pulls it off again
                    self.move_footprint(nudge, !lines, now);
                } else {
                    let place = self.moving_mut();
                    place.origin[0] += nudge[0];
                    place.origin[1] += nudge[1];
                }
            }
            for (on, action) in [
                (p.page_up, Action::PageUp),
                (p.page_down, Action::PageDown),
                (p.rotate, Action::Rotate),
                (p.mirror, Action::Mirror),
                (p.blink, Action::Blink),
                (p.cu_layer, Action::CuLayer),
                (p.invert, Action::Invert),
                (p.full_width, Action::FullWidth),
                (p.escape, Action::EndRuler),
                (p.move_tool, Action::Mode(Tool::Move)),
                (p.ruler, Action::Ruler),
                (p.measure_pdf, Action::Mode(Tool::MeasurePdf)),
                (p.measure_footprint, Action::Mode(Tool::MeasureFootprint)),
                (p.measure_across, Action::Mode(Tool::MeasureAcross)),
                (p.ruler_zoom, Action::RulerZoom),
                (p.scale, Action::Scale),
                (p.dimension, Action::Dimension),
                (p.puck, Action::Puck),
                (p.accept, Action::Accept),
                (p.next, Action::NextToReview),
                (p.note, Action::Note),
                (p.select, Action::Mode(Tool::Select)),
                (p.save_dxf, Action::SaveDxf),
                (p.view_3d, Action::View3d),
                (p.measure_model, Action::Mode(Tool::MeasureModel)),
                (p.model_view, Action::ModelView),
                (p.model_look, Action::ModelLook),
                (p.hide_footprint, Action::HideFootprint),
                (p.hide_model, Action::HideModel),
                (p.xray, Action::XRay),
                (p.reload, Action::Reload),
                (p.model_on_footprint, Action::ModelOnFootprint),
                (p.centre_snap, Action::CentreSnap),
            ] {
                if on {
                    self.act(&ctx, action, hover_page, shift, lines);
                }
            }
        }
        // The model's views (VIEW-24), then the footprint over them
        let rect = page_size.map(|[w, h]| {
            Rect::from_min_size(
                canvas.min + vec2(self.pan[0], self.pan[1]),
                vec2(w, h) * self.zoom,
            )
        });
        let page = rect.zip(self.page_image(&ctx, invert));
        if self.model_shown() && self.blinked(&ctx, self.model_views.blink) {
            self.draw_solid(&painter, canvas, page.clone(), ui.id());
            self.draw_model_views(&painter, canvas, page.clone(), ui.id());
        }
        if self.footprint_shown() && self.blinked(&ctx, self.blink) && !self.rt.items.is_empty() {
            self.draw_footprint(&painter, canvas, page, ui.id());
        }
        // What a press would pick; with the pointer off the canvas, what the keys and the puck act on
        match self.rt.hover_grab {
            Some(g) => self.draw_grab_hover(&painter, canvas, g),
            None if !self.rt.pointer_on_canvas && self.tool == Tool::Move => {
                self.draw_aim(&painter, canvas);
            }
            None => {}
        }
        self.draw_selection(&painter, canvas);
        // The ruler
        if let Some([a, b]) = self.ruler {
            let (sa, sb) = (self.to_screen(canvas, a), self.to_screen(canvas, b));
            let (line, fill) = ruler_colours(self.tool);
            let stroke = Stroke::new(1.5, line);
            painter.line_segment([sa, sb], stroke);
            let n = (sb - sa).normalized().rot90() * 6.0;
            for s in [sa, sb] {
                painter.line_segment([s - n, s + n], stroke);
                painter.circle_stroke(s, 3.0, stroke);
            }
            let (mm, dx, dy) = self.ruler_mm([a, b]);
            let label = if self.tool.measures() {
                let name = match self.noted() {
                    Some(m) => format!("M{} = ", m.n),
                    None => String::new(),
                };
                format!("{name}{mm:.3} mm · dx {dx:.3} · dy {dy:.3}")
            } else {
                format!("{mm:.3} mm")
            };
            let at = sa + (sb - sa) / 2.0 + n * 2.0;
            let galley = painter.layout_no_wrap(label, FontId::monospace(13.0), Color32::WHITE);
            let r = Align2::CENTER_CENTER
                .anchor_size(at, galley.size())
                .expand(2.0);
            painter.rect_filled(r, 2.0, fill);
            painter.galley(r.min + vec2(2.0, 2.0), galley, Color32::WHITE);
            if self.tool.measures() {
                self.note_chip(ui, &painter, r);
            } else {
                self.dimension_chip(ui, &painter, canvas, r);
            }
        }
        self.draw_end_snaps(&painter, canvas);
        self.draw_snap(&painter, canvas);
        if self.footprint_shown() {
            self.draw_centre_snap(&painter, canvas, ctx.input(|i| i.time));
        }
        if self.rt.length_box {
            self.length_box(&ctx, canvas, ui.id());
        }
        // The keys, under the canvas; the ruler step's hint above them
        let mut y = canvas.max.y - 4.0;
        let turns = self.ctrl_turns(other).then(|| {
            "Ctrl held: a drag turns the 3D model; let Ctrl go and it moves again".to_string()
        });
        for (text, bg) in [
            (Some(self.help_line()), Color32::from_black_alpha(170)),
            (self.ruler_hint(), Color32::from_rgb(0, 90, 180)),
            (turns, Color32::from_rgb(150, 80, 0)),
        ] {
            let Some(text) = text else { continue };
            let galley = painter.layout_no_wrap(text, FontId::proportional(12.0), Color32::WHITE);
            let r = Rect::from_min_size(
                pos2(canvas.min.x + 4.0, y - galley.size().y - 4.0),
                galley.size() + vec2(8.0, 4.0),
            );
            painter.rect_filled(r, 3.0, bg);
            painter.galley(r.min + vec2(4.0, 2.0), galley, Color32::WHITE);
            y = r.min.y - 2.0;
        }
    }

    /// What a mouse drag in Move holds (the footprint, a silhouette view, the 3D model), with the pointer and the
    /// page point under it before the view moves this frame; none for a drag that pans or turns
    fn held(
        &self,
        resp: &egui::Response,
        canvas: Rect,
        command: bool,
    ) -> Option<(grab::Grab, Pos2, [f32; 2])> {
        let g = self.rt.grab.filter(|g| *g != grab::Grab::Page)?;
        let at = resp.interact_pointer_pos()?;
        (self.tool == Tool::Move
            && resp.dragged_by(egui::PointerButton::Primary)
            && !self.ctrl_turns(command))
        .then(|| (g, at, self.to_page(canvas, at)))
    }

    /// The thing a drag holds moved with the view (VIEW-34): by as much as the page point under the pointer moved,
    /// so the spot held stays under the pointer at the page's scale
    /// A carried footprint's centre snaps to the drawing's lines unless `free` (Alt held) (VIEW-35)
    fn carry(
        &mut self,
        canvas: Rect,
        held: Option<(grab::Grab, Pos2, [f32; 2])>,
        free: bool,
        now: f64,
    ) {
        let Some((g, at, before)) = held else {
            return;
        };
        let after = self.to_page(canvas, at);
        let d = [after[0] - before[0], after[1] - before[1]];
        if g == grab::Grab::Footprint {
            if d != [0.0, 0.0] {
                self.move_footprint(d, free, now);
            }
        } else if let Some(place) = self.grab_place_mut(g) {
            place.origin[0] += d[0];
            place.origin[1] += d[1];
        }
    }

    /// A drag in Move turns the 3D model, not moves: Ctrl held (`command`, read from this frame's input) in 3D, the
    /// model shown (a hidden one is never dragged, VIEW-32)
    fn ctrl_turns(&self, command: bool) -> bool {
        command
            && self.tool == Tool::Move
            && self.model_views.look == modelviews::ModelLook::Solid
            && self.model_shown()
    }

    /// The ruler's length and its x and y spans, mm, at the scale set
    fn ruler_mm(&self, [a, b]: [[f32; 2]; 2]) -> (f64, f64, f64) {
        let k = self.mm_per_point();
        let (dx, dy) = ((b[0] - a[0]) as f64 * k, (b[1] - a[1]) as f64 * k);
        (dx.hypot(dy), dx.abs(), dy.abs())
    }

    /// The measurement in the note that the ruler shown is: its ends where they were when its button added it
    fn noted(&self) -> Option<&Measured> {
        let ends = self.ruler?;
        self.rt
            .measured
            .as_ref()
            .filter(|m| m.ends == ends && !m.text.is_empty())
    }

    /// Why the measuring ruler can't go into the note now, when it can't
    fn measurement_blocker(&self) -> Option<String> {
        if !self.tool.measures() {
            return Some("not measuring: pick Measure PDF or Measure footprint".into());
        }
        let Some(ends) = self.ruler else {
            return Some("no ruler yet: drag one on the canvas".into());
        };
        if let Some(m) = self.noted() {
            return Some(format!(
                "in the note as M{}: move an end for a new one",
                m.n
            ));
        }
        if self.ruler_mm(ends).0 <= 0.0 {
            return Some("the ruler has no length".into());
        }
        None
    }

    /// The text `t` at the end of the review note, a space after it for what is typed next
    fn append_to_note(&mut self, t: &str) {
        let note = self.rt.note.trim_end();
        self.rt.note = if note.is_empty() {
            format!("{t} ")
        } else {
            format!("{note} {t} ")
        };
    }

    /// The measuring ruler's length into the review note as `M1 = 1.234 mm`, on request (its button on the canvas
    /// or in the Measure section): each added takes the next number. Nothing goes in by itself.
    fn add_measurement(&mut self) {
        if self.measurement_blocker().is_some() {
            return;
        }
        let Some(ends) = self.ruler else { return };
        let (mm, _, _) = self.ruler_mm(ends);
        self.rt.measure_count += 1;
        let n = self.rt.measure_count;
        let text = match self.rt.end_snaps {
            [Some(a), Some(b)] if self.tool == Tool::MeasureAcross => {
                format!("M{n} = {mm:.3} mm ({} to {})", a.name(), b.name())
            }
            _ => format!("M{n} = {mm:.3} mm"),
        };
        self.append_to_note(&text);
        self.rt.measured = Some(Measured { n, ends, text });
        self.usage("measure");
    }

    /// The measuring ruler's button beside its label (`label`, on screen): adds it to the note, or says it is there
    fn note_chip(&mut self, ui: &Ui, painter: &egui::Painter, label: Rect) {
        let why = self.measurement_blocker();
        let text = match self.noted() {
            Some(m) => format!("in note as M{}", m.n),
            None => "+ note".to_string(),
        };
        let galley = painter.layout_no_wrap(text.clone(), FontId::monospace(13.0), Color32::BLACK);
        let r = Align2::LEFT_CENTER
            .anchor_size(label.right_center() + vec2(6.0, 0.0), galley.size())
            .expand(2.0);
        let resp = ui.interact(r, ui.id().with("measurement note chip"), Sense::click());
        let resp = match &why {
            Some(w) => resp.on_hover_text(w),
            None => resp.on_hover_text(format!(
                "adds this measurement to the review note as M{}",
                self.rt.measure_count + 1
            )),
        };
        resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, why.is_none(), &text)
        });
        let bg = match (&why, resp.hovered()) {
            (Some(_), _) => Color32::from_gray(150),
            (None, true) => Color32::from_rgb(140, 255, 160),
            (None, false) => Color32::from_rgb(90, 220, 120),
        };
        painter.rect_filled(r, 2.0, bg);
        painter.galley(r.min + vec2(2.0, 2.0), galley, Color32::BLACK);
        if resp.clicked() && why.is_none() {
            self.add_measurement();
        }
    }

    /// Why Measure across can't start, when it can't: it needs the drawing and something of the footprint's
    fn across_blocker(&self) -> Option<&'static str> {
        if !self.rt.pdf.as_ref().is_some_and(|p| p.page_count() > 0) {
            Some("open the datasheet first: one end lies on its drawing")
        } else if self.rt.items.is_empty() {
            Some("no footprint shown: pick a symbol")
        } else {
            None
        }
    }

    /// Measure across: what each ruler end snapped to, beside it (`pad centre`, `line end`, `free`)
    fn draw_end_snaps(&self, painter: &egui::Painter, canvas: Rect) {
        if self.tool != Tool::MeasureAcross {
            return;
        }
        let Some(ends) = self.ruler else { return };
        let (_, fill) = ruler_colours(self.tool);
        for (i, p) in ends.into_iter().enumerate() {
            let text = self.rt.end_snaps[i].map_or("free", SnapKind::name);
            let at = self.to_screen(canvas, p) + vec2(8.0, 8.0);
            let galley =
                painter.layout_no_wrap(text.into(), FontId::proportional(11.0), Color32::WHITE);
            let r = Rect::from_min_size(at, galley.size()).expand(2.0);
            painter.rect_filled(r, 2.0, fill);
            painter.galley(at, galley, Color32::WHITE);
        }
    }

    /// Where a ruler end snaps, at the pointer: the lines it snaps to drawn over, a square on a line's end, a cross
    /// where two lines cross, a ring on a line
    fn draw_snap(&self, painter: &egui::Painter, canvas: Rect) {
        if let Some(snap) = &self.rt.snap {
            self.draw_snap_mark(painter, canvas, snap);
        }
    }

    /// A snap target as a ruler end's is drawn (also the footprint centre's, VIEW-35)
    fn draw_snap_mark(&self, painter: &egui::Painter, canvas: Rect, snap: &Snap) {
        let geometry = self.rt.pdf.as_ref().and_then(|p| p.geometry(self.page));
        let stroke = Stroke::new(1.5, SNAP_COLOUR);
        if let Some(g) = geometry {
            for s in snap.segs.iter().filter_map(|&i| g.segs.get(i)) {
                let w = (s.width * self.zoom).max(1.5);
                painter.line_segment(
                    [self.to_screen(canvas, s.a), self.to_screen(canvas, s.b)],
                    Stroke::new(w, SNAP_COLOUR.gamma_multiply(0.6)),
                );
            }
        }
        let at = self.to_screen(canvas, snap.at);
        match snap.kind {
            SnapKind::End => {
                painter.rect_stroke(
                    Rect::from_center_size(at, vec2(9.0, 9.0)),
                    0.0,
                    stroke,
                    egui::StrokeKind::Middle,
                );
            }
            SnapKind::Crossing => {
                for d in [vec2(5.0, 5.0), vec2(5.0, -5.0)] {
                    painter.line_segment([at - d, at + d], stroke);
                }
            }
            SnapKind::Line => {
                painter.circle_stroke(at, 4.5, stroke);
            }
            SnapKind::PadCentre => {
                painter.circle_stroke(at, 5.0, stroke);
                for d in [vec2(7.0, 0.0), vec2(0.0, 7.0)] {
                    painter.line_segment([at - d, at + d], stroke);
                }
            }
            SnapKind::ModelCorner => {
                painter.circle_stroke(at, 5.0, stroke);
                painter.circle_filled(at, 1.5, SNAP_COLOUR);
            }
            SnapKind::PadSide => {
                let d = 5.0;
                painter.add(egui::Shape::closed_line(
                    vec![
                        at + vec2(0.0, -d),
                        at + vec2(d, 0.0),
                        at + vec2(0.0, d),
                        at + vec2(-d, 0.0),
                    ],
                    stroke,
                ));
            }
        }
    }

    /// The dimension's number between the ruler's ends, as a chip beside the ruler's own label (`label`, on
    /// screen) with its key; a click or the key sets the scale from it. Its box on the page is outlined.
    fn dimension_chip(&mut self, ui: &Ui, painter: &egui::Painter, canvas: Rect, label: Rect) {
        let Some(n) = self.dimension_number() else {
            return;
        };
        let word = Rect::from_two_pos(self.to_screen(canvas, n.min), self.to_screen(canvas, n.max))
            .expand(2.0);
        painter.rect_stroke(
            word,
            2.0,
            Stroke::new(1.0, SNAP_COLOUR),
            egui::StrokeKind::Outside,
        );
        let text = format!("{} mm · {}", n.text, key_name(self.keys().dimension));
        let galley = painter.layout_no_wrap(text.clone(), FontId::monospace(13.0), Color32::BLACK);
        let r = Align2::LEFT_CENTER
            .anchor_size(label.right_center() + vec2(6.0, 0.0), galley.size())
            .expand(2.0);
        let resp = ui
            .interact(r, ui.id().with("dimension chip"), Sense::click())
            .on_hover_text("the number the drawing prints for this dimension: sets the scale");
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &text));
        let bg = if resp.hovered() {
            Color32::from_rgb(255, 200, 80)
        } else {
            SNAP_COLOUR
        };
        painter.rect_filled(r, 2.0, bg);
        painter.galley(r.min + vec2(2.0, 2.0), galley, Color32::BLACK);
        if resp.clicked() {
            self.use_dimension_number();
        }
    }

    /// Whether the footprint is drawn over the page: not hidden by its key, the peek key not held (VIEW-28)
    fn footprint_shown(&self) -> bool {
        !self.rt.fp_hidden && !self.rt.peek
    }

    /// Whether the model is drawn over the page (its silhouettes or the 3D model), as [`Self::footprint_shown`]
    fn model_shown(&self) -> bool {
        !self.rt.model_hidden && !self.rt.peek
    }

    /// The footprint or the model hidden or shown again, where it was
    fn toggle_hidden(&mut self, model: bool) {
        let (hidden, what) = if model {
            (&mut self.rt.model_hidden, "model")
        } else {
            (&mut self.rt.fp_hidden, "footprint")
        };
        *hidden = !*hidden;
        let word = if *hidden { "hide" } else { "show" };
        self.usage(&format!("{word} {what}"));
    }

    /// What is over the page, each with its key, in the mode bar: the footprint and the model shown or hidden for a
    /// moment, and the key held for the page alone
    fn shown_switches(&mut self, ui: &mut Ui) {
        let k = self.keys();
        ui.label("Over the page");
        let mut toggle = None;
        for (model, hidden, key, what) in [
            (false, self.rt.fp_hidden, k.hide_footprint, "footprint"),
            (true, self.rt.model_hidden, k.hide_model, "model"),
        ] {
            let name = if model { "Model" } else { "Footprint" };
            let mut shown = !hidden && !self.rt.peek;
            let r = ui
                .checkbox(&mut shown, format!("{name} · {}", key_name(key)))
                .on_hover_text(format!(
                    "the {what} {} over the page; {} {} it, where it was",
                    if hidden { "hidden" } else { "shown" },
                    key_name(key),
                    if hidden { "shows" } else { "hides" },
                ));
            if r.clicked() {
                toggle = Some(model);
            }
        }
        let peek = format!("hold {}: the page alone", key_name(k.peek));
        if self.rt.peek {
            ui.label(RichText::new(peek).strong().color(SNAP_COLOUR));
        } else {
            ui.label(RichText::new(peek).weak());
        }
        if let Some(model) = toggle {
            self.toggle_hidden(model);
        }
    }

    /// Whether a group with a checkbox (the back side, courtyard, fab, silk, board edge) is shown
    fn group_shown(&self, name: &str) -> bool {
        !self.hidden.iter().any(|h| h == name)
    }

    /// Whether `item` is drawn: copper, mask and paste by the view picked, the back side's also by its checkbox, the
    /// others by their checkbox; holes and pad numbers over every view
    fn item_shown(&self, item: &Item) -> bool {
        match (item, item.kind()) {
            (Item::Number { back, .. }, _) => !back || self.group_shown(BACK),
            (_, None) => true,
            (_, Some(k)) => match k.view() {
                Some(v) => v == self.cu_shown && (!k.back() || self.group_shown(BACK)),
                None => self.group_shown(k.name()),
            },
        }
    }

    /// What of the footprint is drawn: the items shown
    fn shown_items(&self) -> impl Iterator<Item = &Item> {
        self.rt.items.iter().filter(|i| self.item_shown(i))
    }

    /// Whether something blinking (`on`) is shown this frame; asks for the frame it changes in
    fn blinked(&self, ctx: &egui::Context, on: bool) -> bool {
        if !on {
            return true;
        }
        let hz = self.rt.settings.blink_hz.max(0.1) as f64;
        let t = ctx.input(|i| i.time);
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(0.5 / hz));
        ((t * hz * 2.0).floor() as i64) % 2 == 0
    }

    /// Draws the footprint: by egui's painter in the normal mode, else by the blend pass over `page` (its rectangle
    /// on screen and its picture); holes, pad numbers and the origin by the painter on top
    fn draw_footprint(
        &self,
        painter: &egui::Painter,
        canvas: Rect,
        page: Option<(Rect, blend::PageImage)>,
        id: Id,
    ) {
        let a = self
            .opacity
            .unwrap_or(self.rt.settings.opacity)
            .clamp(0.0, 1.0);
        let alpha = |c: Color32| c.gamma_multiply(a);
        let colors = self.layer_colors();
        let colour = |k: Kind| {
            let [r, g, b] = layer_colour(colors, k).0;
            Color32::from_rgb(r, g, b)
        };
        let mode = self.blend_mode();
        let gpu = mode != BlendMode::Normal && blend::available(painter.ctx());
        let px_per_mm = (self.zoom as f64 / self.mm_per_point()) as f32;
        let screen = |p: outline::P| self.to_screen(canvas, self.fp_to_page(p));
        // The blend pass gets the shapes at full colour; the shader mixes them in by the opacity
        let mut blended: Vec<Shape> = Vec::new();
        for item in self.shown_items() {
            let c = item.kind().map_or(Color32::WHITE, colour);
            match item {
                Item::Area { points, convex, .. } => {
                    let pts: Vec<Pos2> = points.iter().map(|p| screen(*p)).collect();
                    let shape = match (*convex, gpu) {
                        (true, true) => Shape::convex_polygon(pts, c, Stroke::NONE),
                        (true, false) => Shape::convex_polygon(pts, alpha(c), Stroke::new(1.0, c)),
                        (false, _) => Shape::closed_line(pts, Stroke::new(1.5, c)),
                    };
                    if gpu {
                        blended.push(shape);
                    } else {
                        painter.add(shape);
                    }
                }
                Item::Line {
                    points,
                    closed,
                    width,
                    ..
                } => {
                    let pts: Vec<Pos2> = points.iter().map(|p| screen(*p)).collect();
                    // A mask or paste line: thick enough to read on the page
                    let least = if matches!(
                        item.kind().and_then(Kind::view),
                        Some(Kind::Mask | Kind::Paste)
                    ) {
                        2.0
                    } else {
                        1.0
                    };
                    let w = ((*width as f32) * px_per_mm).max(least);
                    let stroke = if gpu {
                        Stroke::new(w, c)
                    } else {
                        Stroke::new(w, alpha(c).to_opaque().gamma_multiply(a.max(0.6)))
                    };
                    let shape = if *closed {
                        Shape::closed_line(pts, stroke)
                    } else {
                        Shape::line(pts, stroke)
                    };
                    if gpu {
                        blended.push(shape);
                    } else {
                        painter.add(shape);
                    }
                }
                Item::Hole {
                    center,
                    size,
                    rotation,
                    ..
                } => {
                    let c0 = screen(*center);
                    let r = (size[0].min(size[1]) as f32) * px_per_mm / 2.0;
                    let stroke = Stroke::new(1.0, Color32::WHITE);
                    if (size[0] - size[1]).abs() < 1e-9 {
                        painter.circle(c0, r, Color32::from_black_alpha((a * 200.0) as u8), stroke);
                    } else {
                        // An oval drill along its long side, turned with the pad
                        let long = (size[0].max(size[1]) - size[0].min(size[1])) / 2.0;
                        let dir = if size[0] > size[1] {
                            [long, 0.0]
                        } else {
                            [0.0, long]
                        };
                        let d = outline::rotate(dir, *rotation);
                        let (p1, p2) = (
                            screen([center[0] - d[0], center[1] - d[1]]),
                            screen([center[0] + d[0], center[1] + d[1]]),
                        );
                        painter.line_segment(
                            [p1, p2],
                            Stroke::new(2.0 * r, Color32::from_black_alpha((a * 200.0) as u8)),
                        );
                    }
                }
                Item::Number { at, text, size, .. } => {
                    let h = (*size as f32 * px_per_mm * 0.5).min(18.0);
                    if h >= 7.0 {
                        painter.text(
                            screen(*at),
                            Align2::CENTER_CENTER,
                            text,
                            FontId::proportional(h),
                            Color32::WHITE,
                        );
                    }
                }
            }
        }
        if gpu && let Some(page) = page {
            let mut mesh = egui::Mesh::default();
            let mut tess = egui::epaint::Tessellator::new(
                painter.ctx().pixels_per_point(),
                egui::epaint::TessellationOptions::default(),
                [1, 1],
                Vec::new(),
            );
            for shape in blended {
                tess.tessellate_shape(shape, &mut mesh);
            }
            blend_pass(painter, canvas, page, id, mesh, a, mode);
        }
        self.draw_centre(painter, canvas);
    }
}

/// Mixes `mesh` (screen points, full colour) into the page (its rectangle on screen and its picture) by `mode` and
/// `opacity` in the blend pass, under `id` (one pass per id and frame)
fn blend_pass(
    painter: &egui::Painter,
    canvas: Rect,
    (page_rect, image): (Rect, blend::PageImage),
    id: Id,
    mesh: egui::Mesh,
    opacity: f32,
    mode: BlendMode,
) {
    painter.add(eframe::egui_wgpu::Callback::new_paint_callback(
        canvas,
        blend::BlendPass {
            id,
            mesh,
            page: image,
            page_rect,
            around: CANVAS_BACKGROUND,
            opacity,
            mode,
            viewport: canvas,
            layer: None,
        },
    ));
}

/// The canvas' keys, resolved from the settings' key names
#[derive(Clone, Copy)]
struct KeyMap {
    full_width: Option<egui::Key>,
    move_tool: Option<egui::Key>,
    ruler: Option<egui::Key>,
    measure_pdf: Option<egui::Key>,
    measure_footprint: Option<egui::Key>,
    ruler_zoom: Option<egui::Key>,
    scale: Option<egui::Key>,
    dimension: Option<egui::Key>,
    rotate: Option<egui::Key>,
    mirror: Option<egui::Key>,
    blink: Option<egui::Key>,
    cu_layer: Option<egui::Key>,
    invert: Option<egui::Key>,
    puck: Option<egui::Key>,
    accept: Option<egui::Key>,
    next: Option<egui::Key>,
    note: Option<egui::Key>,
    select: Option<egui::Key>,
    save_dxf: Option<egui::Key>,
    view_3d: Option<egui::Key>,
    measure_model: Option<egui::Key>,
    model_view: Option<egui::Key>,
    model_look: Option<egui::Key>,
    hide_footprint: Option<egui::Key>,
    hide_model: Option<egui::Key>,
    peek: Option<egui::Key>,
    measure_across: Option<egui::Key>,
    xray: Option<egui::Key>,
    reload: Option<egui::Key>,
    model_on_footprint: Option<egui::Key>,
    centre_snap: Option<egui::Key>,
}

impl From<&Keys> for KeyMap {
    fn from(k: &Keys) -> Self {
        let key = |name: &str| egui::Key::from_name(name.trim());
        KeyMap {
            full_width: key(&k.full_width),
            move_tool: key(&k.move_tool),
            ruler: key(&k.ruler),
            measure_pdf: key(&k.measure_pdf),
            measure_footprint: key(&k.measure_footprint),
            ruler_zoom: key(&k.ruler_zoom),
            scale: key(&k.scale),
            dimension: key(&k.dimension),
            rotate: key(&k.rotate),
            mirror: key(&k.mirror),
            blink: key(&k.blink),
            cu_layer: key(&k.cu_layer),
            invert: key(&k.invert),
            puck: key(&k.puck),
            accept: key(&k.accept),
            next: key(&k.next),
            note: key(&k.note),
            select: key(&k.select),
            save_dxf: key(&k.save_dxf),
            view_3d: key(&k.view_3d),
            measure_model: key(&k.measure_model),
            model_view: key(&k.model_view),
            model_look: key(&k.model_look),
            hide_footprint: key(&k.hide_footprint),
            hide_model: key(&k.hide_model),
            peek: key(&k.peek),
            measure_across: key(&k.measure_across),
            xray: key(&k.xray),
            reload: key(&k.reload),
            model_on_footprint: key(&k.model_on_footprint),
            centre_snap: key(&k.centre_snap),
        }
    }
}

/// The keys pressed this frame
struct Pressed {
    left: bool,
    right: bool,
    up: bool,
    down: bool,
    page_up: bool,
    page_down: bool,
    escape: bool,
    full_width: bool,
    move_tool: bool,
    ruler: bool,
    measure_pdf: bool,
    measure_footprint: bool,
    ruler_zoom: bool,
    scale: bool,
    dimension: bool,
    rotate: bool,
    mirror: bool,
    blink: bool,
    cu_layer: bool,
    invert: bool,
    puck: bool,
    accept: bool,
    next: bool,
    note: bool,
    select: bool,
    save_dxf: bool,
    view_3d: bool,
    measure_model: bool,
    model_view: bool,
    model_look: bool,
    hide_footprint: bool,
    hide_model: bool,
    /// The peek key is held down (not just pressed)
    peek: bool,
    measure_across: bool,
    xray: bool,
    reload: bool,
    model_on_footprint: bool,
    centre_snap: bool,
}

impl Pressed {
    /// The keys pressed this frame, and whether Shift is held
    fn read(ui: &Ui, km: &KeyMap) -> (Pressed, bool) {
        ui.input(|i| {
            let pressed = |k: Option<egui::Key>| k.is_some_and(|k| i.key_pressed(k));
            let p = Pressed {
                left: pressed(Some(egui::Key::ArrowLeft)),
                right: pressed(Some(egui::Key::ArrowRight)),
                up: pressed(Some(egui::Key::ArrowUp)),
                down: pressed(Some(egui::Key::ArrowDown)),
                page_up: pressed(Some(egui::Key::PageUp)),
                page_down: pressed(Some(egui::Key::PageDown)),
                escape: pressed(Some(egui::Key::Escape)),
                full_width: pressed(km.full_width),
                move_tool: pressed(km.move_tool),
                ruler: pressed(km.ruler),
                measure_pdf: pressed(km.measure_pdf),
                measure_footprint: pressed(km.measure_footprint),
                ruler_zoom: pressed(km.ruler_zoom),
                scale: pressed(km.scale),
                dimension: pressed(km.dimension),
                rotate: pressed(km.rotate),
                mirror: pressed(km.mirror),
                blink: pressed(km.blink),
                cu_layer: pressed(km.cu_layer),
                invert: pressed(km.invert),
                puck: pressed(km.puck),
                accept: pressed(km.accept),
                next: pressed(km.next),
                note: pressed(km.note),
                select: pressed(km.select),
                save_dxf: pressed(km.save_dxf),
                view_3d: pressed(km.view_3d),
                measure_model: pressed(km.measure_model),
                model_view: pressed(km.model_view),
                model_look: pressed(km.model_look),
                hide_footprint: pressed(km.hide_footprint),
                hide_model: pressed(km.hide_model),
                peek: km.peek.is_some_and(|k| i.key_down(k)),
                measure_across: pressed(km.measure_across),
                xray: pressed(km.xray),
                reload: pressed(km.reload),
                model_on_footprint: pressed(km.model_on_footprint),
                centre_snap: pressed(km.centre_snap),
            };
            (p, i.modifiers.shift)
        })
    }
}

/// The ruler's line and label colours in a mode: blue setting the scale, orange measuring the drawing, green
/// measuring the footprint
fn ruler_colours(t: Tool) -> (Color32, Color32) {
    match t {
        Tool::Move | Tool::Scale => (
            Color32::from_rgb(0, 140, 255),
            Color32::from_rgb(0, 90, 180),
        ),
        Tool::MeasurePdf => (
            Color32::from_rgb(255, 140, 0),
            Color32::from_rgb(190, 90, 0),
        ),
        Tool::MeasureFootprint => (
            Color32::from_rgb(40, 200, 90),
            Color32::from_rgb(20, 130, 60),
        ),
        Tool::MeasureAcross => (
            Color32::from_rgb(220, 90, 255),
            Color32::from_rgb(130, 40, 170),
        ),
        // No ruler of its own: the scale's is shown
        Tool::Select | Tool::MeasureModel => ruler_colours(Tool::Scale),
    }
}

/// A key as the help shows it; a setting that names no key shows so
fn key_name(k: Option<egui::Key>) -> String {
    k.map_or_else(|| "(no key: see Settings)".into(), |k| k.name().to_string())
}

/// The MPNs ticked in Accept's question
/// The id of the review `run` recorded, 0 on a dry run
fn review_id(run: &AcceptRun) -> i64 {
    run.review.as_ref().map_or(0, |r| r.id)
}

/// `a`, `a and b`, `a, b and c`
fn and_list(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

fn file_name(p: &Path) -> String {
    p.file_name().map_or_else(
        || p.display().to_string(),
        |f| f.to_string_lossy().into_owned(),
    )
}

fn blend_hint(m: BlendMode) -> &'static str {
    match m {
        BlendMode::Normal => "The footprint over the page, by its opacity",
        BlendMode::Multiply => {
            "Page times footprint: the drawing's lines stay dark through the footprint"
        }
        BlendMode::Screen => "The inverse of multiply: light shapes stay light",
        BlendMode::Difference => {
            "The difference of page and footprint: with white copper (Settings), white paper under it goes black and \
             the drawing's pads show light where the footprint misses them"
        }
    }
}

fn layer_colour(c: &LayerColors, k: Kind) -> Rgb {
    match k {
        Kind::Copper | Kind::BackCopper => c.copper,
        Kind::Mask | Kind::BackMask => c.mask,
        Kind::Paste | Kind::BackPaste => c.paste,
        Kind::Courtyard => c.courtyard,
        Kind::Fab => c.fab,
        Kind::Silk => c.silk,
        Kind::Edge => c.edge,
    }
}

/// The source by file name: `Mixed_Pads.kicad_mod`, `U3 on sensor.kicad_pcb`, `Lib:Name (library)`
fn short_source(s: &FootprintSource) -> String {
    let name = |p: &Path| {
        p.file_name().map_or_else(
            || p.display().to_string(),
            |f| f.to_string_lossy().into_owned(),
        )
    };
    match s {
        FootprintSource::File(p) => name(p),
        FootprintSource::Board { board, reference } => format!("{reference} on {}", name(board)),
        FootprintSource::Library { .. } => s.describe(),
    }
}

fn reference(s: &Sourced) -> String {
    match &s.source {
        FootprintSource::Board { reference, .. } => reference.clone(),
        _ => String::new(),
    }
}

/// What to search the library for, best first: the part numbers an `mx3:` datasheet link names, else the
/// datasheet's PDF file name and a part name in its web address; the part numbers (`Mpn1`, `MPN`, ...; packing
/// suffixes after a comma cut off), the value
fn search_queries(s: &Sourced) -> Vec<String> {
    field_queries(&s.fields)
}

/// [`search_queries`] of a footprint's fields.
fn field_queries(fields: &[(String, String)]) -> Vec<String> {
    use better_erc::parts::mpn::datasheet_link;
    let field = |name: &str| {
        fields
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.trim())
            .filter(|v| !v.is_empty())
    };
    let mut out: Vec<String> = Vec::new();
    let mut add = |q: &str| {
        let q = q.trim();
        let good = q.len() >= 3
            && q.chars()
                .all(|c| c.is_alphanumeric() || "-_.+ ".contains(c));
        if good && !out.iter().any(|o| o == q) {
            out.push(q.to_string());
        }
    };
    // an mx3: link names the part numbers whose documents to find (mx3's docs/kicad-datasheet.md)
    // (one too long to read names none)
    let link = field("Datasheet")
        .filter(|ds| datasheet_link::is_link(ds))
        .map(|ds| {
            datasheet_link::parse_resolved(ds, |n| {
                fields
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(n))
                    .map(|(_, v)| v.as_str())
            })
            .map(|l| l.mpns)
            .unwrap_or_default()
        });
    for m in link.iter().flatten() {
        add(m.split([',', '/']).next().unwrap_or(""));
    }
    if let Some(ds) = field("Datasheet").filter(|_| link.is_none()) {
        let (path, query) = ds.split_once('?').unwrap_or((ds, ""));
        let file = path.rsplit('/').next().unwrap_or("");
        if let Some(stem) = file
            .strip_suffix(".pdf")
            .or_else(|| file.strip_suffix(".PDF"))
        {
            add(stem);
        }
        for kv in query.split('&') {
            if let Some((k, v)) = kv.split_once('=') {
                let k = k.to_lowercase();
                if ["prodname", "part", "partnumber", "pn", "mpn", "product"].contains(&k.as_str())
                {
                    add(v);
                }
            }
        }
    }
    let mut mpns: Vec<&(String, String)> = fields
        .iter()
        .filter(|(k, _)| {
            let k = k.to_lowercase();
            k.starts_with("mpn") || k == "manufacturer_part_number" || k == "mfr_pn"
        })
        .collect();
    mpns.sort_by(|a, b| better_erc::model::natural_cmp(&a.0, &b.0));
    for (_, v) in mpns {
        add(v.split([',', '/']).next().unwrap_or(""));
    }
    if let Some(v) = field("Value") {
        add(v);
    }
    out
}

/// A drawing's own scale note in a page's text (`SCALE: 20X`, `SCALE 10:1`): the note and its factor
fn scale_note(text: &str) -> Option<(String, f64)> {
    let lower = text.to_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find("scale") {
        let start = from + i;
        let rest = &lower[start + 5..];
        let skip = rest.len() - rest.trim_start_matches([':', ' ', '=', '\t']).len();
        let num: String = rest[skip..]
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        let after = &rest[skip + num.len()..];
        let factor = num.parse::<f64>().ok().filter(|f| *f > 0.0);
        let end = if after.starts_with('x') {
            Some(1)
        } else if after.starts_with(":1") {
            Some(2)
        } else {
            None
        };
        if let (Some(f), Some(e)) = (factor, end) {
            let len = 5 + skip + num.len() + e;
            return Some((text[start..start + len].to_string(), f));
        }
        from = start + 5;
    }
    None
}

fn lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

/// The program on PATH (or the path itself, when it names a file)
fn find_program(name: &str) -> Option<PathBuf> {
    let p = Path::new(name);
    if p.components().count() > 1 {
        return p.is_file().then(|| p.to_path_buf());
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|d| d.join(name))
        .find(|f| f.is_file())
}

/// Runs the library search command with `words` added; it prints a JSON list of `{"path", "page"}`
pub fn run_library_search(cmd: &[String], words: &[String]) -> Result<Vec<LibraryHit>, String> {
    let (prog, args) = cmd.split_first().ok_or("no library search command")?;
    let out = std::process::Command::new(prog)
        .args(args)
        .args(words)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("can't run {prog}: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() && text.trim().is_empty() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{} failed: {}", cmd.join(" "), err.trim()));
    }
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str::<Vec<LibraryHit>>(&text)
        .map_err(|e| format!("{} printed no JSON list of paths: {e}", cmd.join(" ")))
}

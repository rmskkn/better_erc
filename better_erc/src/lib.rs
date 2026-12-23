//! better_erc as a library: one dependency for the whole core.
//!
//! - [`model`] ([`erc_model`]): the board model, values, facts with provenance, the importer trait, the canonical
//!   dump, the netlist and placement comparisons.
//! - [`kicad`] ([`erc_kicad`]): KiCad schematics, boards, project files and netlists, the s-expression reader.
//! - [`import`] ([`erc_import`]): the importer registry with KiCad, Altium, OrCAD and pick-and-place files.
//! - [`analysis`] ([`erc_analysis`]): part classes, values, graph queries, the power structure, I2C buses.
//! - [`checks`] ([`erc_checks`]): the check engine, the catalogue, findings and reports (JSON, SARIF, Markdown).
//! - [`diff`]: comparisons of two designs on disk, the library side of `berc diff`.
//! - [`step`] ([`erc_step`]): STEP models into parts, faces and edges in mm, and measurements on them.
//! - [`fp`]: footprint review hashes of library footprints and board copies, their 3D models against them, the
//!   library side of `berc fp`.
//! - [`fields`]: the display fields of resistors and capacitors written from the parts snapshot, the library side
//!   of `berc fields sync`.
//! - [`lookup`]: where a net goes, through passives, with pin types and rails, and a part's pins with their nets,
//!   the library side of `berc net` and `berc part`.
//! - [`calc`]: what the circuits of a design do, in figures with tolerances and sources ([`erc_calc`]), the library
//!   side of `berc calc`.
//! - [`probe`]: where a probe reaches each net of a board, by side, the library side of `berc probe-access`.
//! - [`place`]: symbol fields moved clear of what they overlap (`DRAW-9`, `DRAW-34`), the library side of
//!   `berc place-fields`.
//! - [`review`]: the verdicts on the nets and parts of a design, in a file beside its project file.
//! - [`workspace`]: a session with several open projects, loaded on threads and again when their files change, with
//!   the queries the GUI's views ask.
//!
//! The run entry is re-exported at the top: [`Project::open`] reads a design from a path (a directory with one
//! design, or a design file) through the registry, [`Project::check`] runs the checks into a [`CheckRun`] with its
//! [`Report`] and [`Verdict`]; [`check_path`] does both.
//!
//! ```no_run
//! use better_erc::{CheckOptions, Project};
//!
//! # fn main() -> Result<(), better_erc::CheckError> {
//! let project = Project::open(std::path::Path::new("hw/board"))?;
//! let run = project.check(&CheckOptions::default())?;
//! for f in &run.report.findings {
//!     println!("{} {}", f.check, f.message);
//! }
//! # Ok(())
//! # }
//! ```

pub use erc_analysis as analysis;
pub use erc_checks as checks;
pub use erc_import as import;
pub use erc_kicad as kicad;
pub use erc_model as model;
pub use erc_step as step;

pub mod arrange;
pub mod calc;
pub mod diff;
pub mod fields;
pub mod fp;
pub mod lookup;
pub mod parts;
pub mod place;
pub mod probe;
pub mod review;
pub mod usage;
pub mod workspace;

pub use erc_checks::{
    Availability, BaselineState, CheckError, CheckInfo, CheckOptions, CheckRun, CheckState,
    Confidence, Config, Delta, Exit, Explanation, Finding, FindingFact, Format, ListedCheck,
    Location, Need, NotRun, OpenOptions, Project, Render, Report, RunOptions, RunState, Severity,
    Stage, Status, SubjectRef, Tier, Unavailable, Units, Verdict, check_path, explain, list,
    list_for, read_baseline,
};
pub use erc_model::{Board, Design};

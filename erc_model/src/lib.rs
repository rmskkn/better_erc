//! The better_erc board model.
//!
//! A [`Design`] is one board or a system of boards. A [`Board`] holds arenas of sheets, library symbols, parts,
//! pin instances, nets, labels and no-connect flags, indexed by small integer ids ([`PartId`], [`PinId`],
//! [`NetId`], ...), with adjacency both ways, plus the project settings and the [`Layout`] when a board file was
//! read. Importers (KiCad, the KiCad netlist, later Altium and OrCAD) implement [`Importer`] and produce a
//! `Design`; checks and analyses read it.
//!
//! Every attribute is a [`Fact`] with its [`Provenance`] (a schematic file, the project file, a person, a
//! distributor, a derivation rule), a [`Rank`], a time and a note; [`Facts`] keeps one per source and resolves
//! to the highest rank, the newest on a tie, so a finding can say where each number came from and a correction
//! by a person survives the next import.
//!
//! [`dump::write`] renders a design as canonical text, one fact per line, sorted; [`dump::read`] reads it back.
//! It is the golden-file format of the importer tests. No I/O here beyond [`DirFiles`] (feature `fs`).

pub mod bus;
pub mod canon;
pub mod class;
pub mod design;
pub mod dump;
pub mod fact;
pub mod footprint;
pub mod fphash;
pub mod geometry;
pub mod import;
pub mod internals;
pub mod layout;
pub mod netcmp;
pub mod part_data;
pub mod passive;
pub mod paste;
pub mod placecmp;
pub mod system;
pub mod value;
pub mod view;

pub use canon::{link_layout, natural_cmp, part_paths};
pub use class::PartClass;
pub use design::*;
pub use fact::{Fact, Facts, PdfConfidence, Provenance, Rank, Time};
pub use footprint::LocalFootprint;
pub use geometry::Geometry;
#[cfg(feature = "fs")]
pub use import::DirFiles;
pub use import::{
    Confidence, Files, ImportError, ImportNote, ImportOptions, Imported, Importer, MemFiles,
    NoteKind, Source,
};
pub use internals::{Internals, Join, PinRole, Pull, RoleKind};
pub use layout::{Layout, MmPt, Nm, Pt, pt_mm};
pub use value::{ESeries, Quantity, Reading, Unit, Value, ValueWarning, Written};
pub use view::View;

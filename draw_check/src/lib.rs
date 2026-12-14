//! Drawing geometry and layout checks, independent of any drawing format.
//!
//! Points, boxes, segments, directions and shapes on integer coordinates, y down, in whatever unit the caller draws in
//! ([`Pt`], [`Rect`], [`Segment`], [`Shape`]). A [`Text`] gets its box from a font's [`FontMetrics`]; KiCad's stroke
//! font ([`Newstroke`]) is one. The checks return plain hits by item index: [`sweep`] scores every pair of items
//! with an exemption predicate, [`overlap_area`] and [`shortfall`] measure shared area and room short of a margin,
//! [`Axis::miss`] finds lines that just miss each other, [`line_up`] clusters positions into rows or columns.
//! [`Map::route`] finds the cheapest orthogonal wire between two places, and [`Map::score`] scores a drawn wire the
//! same way. Findings, severities and waivers are each tool's own.
//!
//! Feature `serde`: `Serialize` and `Deserialize` on the geometry and text types.

mod align;
mod geom;
mod newstroke;
mod route;
mod shape;
mod sweep;
mod text;

pub use align::{Axis, Line, Mark, Miss, line_up};
pub use geom::{Dir, Pt, Rect, Segment};
pub use newstroke::Newstroke;
pub use route::{CELLS_MAX, End, Map, MapError, Route, Score, Weights};
pub use shape::{Shape, separation_under};
pub use sweep::{Hit, overlap_area, shortfall, sweep};
pub use text::{FontMetrics, HAlign, Style, Text, VAlign, extent, text_rect};

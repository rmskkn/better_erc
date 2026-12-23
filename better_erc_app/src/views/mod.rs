//! The views, one module each. A view registers itself with the shell's menus.

mod boards;
mod findings;
mod footprint_review;
mod mcu;
mod nets;
mod parts;

pub use boards::{BoardsQuery, BoardsView};
pub use findings::{FindingsQuery, FindingsView};
pub use footprint_review::FootprintReviewView;
pub use mcu::{McuQuery, McuView};
pub use nets::{NetsQuery, NetsView};
pub(crate) use parts::sheet;
pub use parts::{PartsQuery, PartsView};

use ve_app::prelude::Widget;

/// The views of a fresh layout, the first one in front
pub(crate) fn fresh() -> Vec<Box<dyn Widget>> {
    vec![
        Box::<FindingsView>::default(),
        Box::<NetsView>::default(),
        Box::<PartsView>::default(),
        Box::<BoardsView>::default(),
        Box::<McuView>::default(),
        Box::<FootprintReviewView>::default(),
    ]
}

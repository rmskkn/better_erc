//! The views, one module each. A view registers itself with the shell's menus.

mod boards;
mod buses;
mod findings;
mod footprint_review;
mod mcu;
mod nets;

pub use boards::{BoardsQuery, BoardsView};
pub use buses::{BusesQuery, BusesView};
pub use findings::{FindingsQuery, FindingsView};
pub use footprint_review::FootprintReviewView;
pub use mcu::{McuQuery, McuView};
pub use nets::{NetsQuery, NetsView};

use ve_app::prelude::Widget;

/// The views of a fresh layout, the first one in front
pub(crate) fn fresh() -> Vec<Box<dyn Widget>> {
    vec![
        Box::<FindingsView>::default(),
        Box::<NetsView>::default(),
        Box::<BoardsView>::default(),
        Box::<BusesView>::default(),
        Box::<McuView>::default(),
        Box::<FootprintReviewView>::default(),
    ]
}

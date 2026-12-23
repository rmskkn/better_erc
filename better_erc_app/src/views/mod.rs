//! The views, one module each. A view registers itself with the shell's menus.

mod buses;
mod footprint_review;
mod nets;

pub use buses::{Buses, BusesQuery, BusesView};
pub use footprint_review::FootprintReviewView;
pub use nets::{NetsQuery, NetsView};

use ve_app::prelude::Widget;

/// The views of a fresh layout, the first one in front
pub(crate) fn fresh() -> Vec<Box<dyn Widget>> {
    vec![
        Box::<NetsView>::default(),
        Box::<BusesView>::default(),
        Box::<FootprintReviewView>::default(),
    ]
}

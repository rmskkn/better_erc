//! The views, one module each. A view registers itself with the shell's menus.

mod footprint_review;
mod nets;
mod parts;

pub use footprint_review::FootprintReviewView;
pub use nets::{NetsQuery, NetsView};
pub(crate) use parts::sheet;
pub use parts::{PartsQuery, PartsView};

use ve_app::prelude::Widget;

/// The views of a fresh layout, the first one in front
pub(crate) fn fresh() -> Vec<Box<dyn Widget>> {
    vec![
        Box::<NetsView>::default(),
        Box::<PartsView>::default(),
        Box::<FootprintReviewView>::default(),
    ]
}

//! The views, one module each. A view registers itself with the shell's menus.

mod footprint_review;
mod mcu;
mod nets;

pub use footprint_review::FootprintReviewView;
pub use mcu::{McuQuery, McuView};
pub use nets::{NetsQuery, NetsView};

use ve_app::prelude::Widget;

/// The views of a fresh layout, the first one in front
pub(crate) fn fresh() -> Vec<Box<dyn Widget>> {
    vec![
        Box::<NetsView>::default(),
        Box::<McuView>::default(),
        Box::<FootprintReviewView>::default(),
    ]
}

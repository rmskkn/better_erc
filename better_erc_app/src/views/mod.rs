//! The views, one module each. A view registers itself with the shell's menus.

mod findings;
mod footprint_review;
mod nets;

pub use findings::{FindingsQuery, FindingsView};
pub use footprint_review::FootprintReviewView;
pub use nets::{NetsQuery, NetsView};

use ve_app::prelude::Widget;

/// The views of a fresh layout, the first one in front
pub(crate) fn fresh() -> Vec<Box<dyn Widget>> {
    vec![
        Box::<FindingsView>::default(),
        Box::<NetsView>::default(),
        Box::<FootprintReviewView>::default(),
    ]
}

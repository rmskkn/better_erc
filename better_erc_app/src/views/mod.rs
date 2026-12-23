//! The views, one module each. A view registers itself with the shell's menus.

mod footprint_review;

pub use footprint_review::FootprintReviewView;

use ve_app::prelude::Widget;

/// The views of a fresh layout, the first one in front
pub(crate) fn fresh() -> Vec<Box<dyn Widget>> {
    vec![Box::<FootprintReviewView>::default()]
}

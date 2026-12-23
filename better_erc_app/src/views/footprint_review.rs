//! The footprint review of `better_erc_review` in a tile.

use better_erc_review::FootprintReview;
use ve_app::prelude::*;

/// A footprint drawn over its datasheet drawing
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FootprintReviewView {
    review: Box<FootprintReview>,
}

#[typetag::serde(name = "footprint_review")]
impl Widget for FootprintReviewView {
    fn init(&mut self, _cx: &Context) {
        self.review.init();
    }

    fn base_title(&self) -> &'static str {
        "Footprint review"
    }

    fn ui(&mut self, ui: &mut Ui, _cx: &Context, id: Id) {
        self.review.ui(ui, id);
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "A footprint over its datasheet drawing, scaled by a ruler, with its copper, mask and paste; \
                    Accept records the review."
                .into(),
            flush: true,
            ..FrameSpec::default()
        }
    }
}

inventory::submit!(WidgetInfo {
    base_title: "Footprint review",
    group_path: "",
    tags: &["footprint", "datasheet"],
    spawn_fn: || Box::<FootprintReviewView>::default(),
});

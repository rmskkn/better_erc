//! The parts every view draws with. Each takes plain data, draws it, and adds what the person asked for to a list of
//! [`Request`](crate::session::Request)s; none keeps or changes anything.
//!
//! | Need | Part |
//! |---|---|
//! | A view's rows, or why there are none | [`content`] |
//! | A part, pin, net or board to click and to find in the other views | [`name`], [`net_name`], [`names`] |
//! | Whether a net has its supply | [`supply`] |
//! | A voltage, or a dash with what is missing | [`volts`], [`net_volts`] |
//! | Where a value comes from, in words | [`source`] |
//! | A text that may be missing | [`text_or_dash`] |
//! | An icon beside a text in one label or button | [`with_icon`] |
//! | Which boards a view shows | [`scope_picker`] |
//! | A group of a page's panel | [`Filtered::row`] |
//! | The page's filter in a view's toolbar | [`Filtered::chip`] |
//! | The rows a filter leaves, without filtering in every frame | [`Shown`] |
//! | To scroll to what another view selected | [`Follow`] |

mod content;
mod group;
mod list;
mod name;
mod part_icon;
mod scope;
mod sign;
mod source;
mod supply;

pub use content::content;
pub use group::{Filtered, Group, GroupCount};
pub use list::{Follow, Shown};
pub use name::{name, name_width, names, net_name};
pub use part_icon::{part_icon, part_type};
pub use scope::{scope_name, scope_picker};
pub use sign::{Side, with_icon};
pub use source::source;
pub use supply::{net_volts, supply, volts};

use egui::{Response, RichText, Ui};
use ve_theme::UiExt;

/// A text, or a dash that says on hover why there is none; a text that is cut shows whole on hover
pub fn text_or_dash(ui: &mut Ui, text: Option<&str>, why_none: &str) -> Response {
    match text {
        Some(text) => ui.add(egui::Label::new(text).truncate()),
        None => {
            let muted = ui.tokens().colors.text_muted;
            ui.label(RichText::new("—").color(muted))
                .on_hover_text(why_none)
        }
    }
}

//! An icon in a line of text.

use egui::text::LayoutJob;
use egui::{Align, Color32, FontFamily, FontId, TextFormat, TextStyle, Ui};
use ve_theme::icons::ICON_FAMILY;

/// The room between the icon and the text, as a share of the text's size
const GAP: f32 = 0.3;

/// Which side of the text the icon is on
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Before,
    After,
}

/// `text` with the icon `glyph` (`ph::X`) beside it, for a label or a button.
///
/// The icon comes from the icon font. In a plain text it would come from the first text font that has its code point,
/// and those have logos there.
pub fn with_icon(ui: &Ui, (side, glyph): (Side, &str), text: &str, ink: Color32) -> LayoutJob {
    let font = TextStyle::Body.resolve(ui.style());
    let gap = font.size * GAP;
    let valign = Align::Center;
    let icon = TextFormat {
        font_id: FontId::new(font.size, FontFamily::Name(ICON_FAMILY.into())),
        color: ink,
        valign,
        ..TextFormat::default()
    };
    let words = TextFormat {
        font_id: font,
        color: ink,
        valign,
        ..TextFormat::default()
    };
    let mut job = LayoutJob::default();
    match side {
        Side::Before => {
            job.append(glyph, 0.0, icon);
            job.append(text, gap, words);
        }
        Side::After => {
            job.append(text, 0.0, words);
            job.append(glyph, gap, icon);
        }
    }
    job
}

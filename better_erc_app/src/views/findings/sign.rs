//! The sign of a severity: its shape tells it without the colour.

use better_erc::Severity;
use egui::{Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use ve_theme::{Tone, UiExt};

/// Width and height of a sign, points
pub(super) const SIZE: f32 = 14.0;

/// The colour of a severity
pub(super) fn tone(severity: Severity) -> Tone {
    match severity {
        Severity::Error => Tone::Crit,
        Severity::Warning => Tone::Warn,
        Severity::Suggestion => Tone::Accent,
        Severity::Info => Tone::Neutral,
    }
}

/// How severe a finding of `severity` is, for a hover text
pub(super) fn help(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "Error: the board does not work, or gets damaged",
        Severity::Warning => "Warning: likely wrong, or it works only under some conditions",
        Severity::Suggestion => "Suggestion: it works, and could be made better",
        Severity::Info => "Info: worth knowing, nothing to fix",
    }
}

/// Draws the sign in the room of a letter
pub(super) fn sign(ui: &mut Ui, severity: Severity) {
    let (rect, _) = ui.allocate_exact_size(vec2(SIZE, SIZE), Sense::hover());
    let t = ui.tokens();
    let ink = tone(severity).ink(&t);
    paint(
        ui.painter(),
        rect,
        severity,
        ink,
        t.on(ink),
        t.stroke.medium,
    );
}

fn paint(
    painter: &Painter,
    rect: Rect,
    severity: Severity,
    ink: egui::Color32,
    on: egui::Color32,
    width: f32,
) {
    let c = rect.center();
    let r = rect.width() * 0.5;
    let at = |x: f32, y: f32| pos2(c.x + x * r, c.y + y * r);
    let line = |a: Pos2, b: Pos2, color| {
        painter.line_segment([a, b], Stroke::new(width, color));
    };
    match severity {
        // A filled disc with a cross
        Severity::Error => {
            painter.circle_filled(c, r, ink);
            line(at(-0.38, -0.38), at(0.38, 0.38), on);
            line(at(-0.38, 0.38), at(0.38, -0.38), on);
        }
        // A filled triangle with an exclamation mark
        Severity::Warning => {
            let corners = vec![at(0.0, -0.95), at(1.0, 0.85), at(-1.0, 0.85)];
            painter.add(Shape::convex_polygon(corners, ink, Stroke::NONE));
            line(at(0.0, -0.35), at(0.0, 0.25), on);
            line(at(0.0, 0.45), at(0.0, 0.68), on);
        }
        // An empty diamond
        Severity::Suggestion => {
            let corners = vec![at(0.0, -0.9), at(0.9, 0.0), at(0.0, 0.9), at(-0.9, 0.0)];
            painter.add(Shape::closed_line(corners, Stroke::new(width, ink)));
        }
        // A ring with an i
        Severity::Info => {
            painter.circle_stroke(c, r * 0.88, Stroke::new(width * 0.75, ink));
            line(at(0.0, -0.1), at(0.0, 0.45), ink);
            line(at(0.0, -0.48), at(0.0, -0.28), ink);
        }
    }
}

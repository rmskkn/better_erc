//! A curve as a plot. A logarithmic axis is drawn in powers of ten: the plot gets the logarithm of each value, and
//! the labels turn it back.

use better_erc::calc::{Axis, Curve, Scale};
use egui::{Align2, Color32, RichText, Sense, Stroke, Ui};
use egui_plot::{
    GridInput, GridMark, HoverPosition, Line, Plot, PlotPoint, PlotPoints, Points, Text,
};
use std::ops::RangeInclusive;
use ve_theme::UiExt;

pub(super) const HELP: &str = "Drag moves it, Ctrl and the wheel zoom, a double click shows all of it again. The \
                               pointer on a line shows its values";

const HEIGHT: f32 = 240.0;
const LINE_WIDTH: f32 = 2.0;
/// The length of a line's colour before its name
const KEY_WIDTH: f32 = 16.0;
const MARK_RADIUS: f32 = 4.0;
/// An axis over more decades than this has no lines between them
const FINE_DECADES: f64 = 8.0;
/// An axis has at most about so many lines of decades
const MOST_DECADES: f64 = 12.0;
/// Over fewer decades than this, 2 and 5 of each have a label too
const LABELLED_DECADES: f64 = 1.5;

/// Draws a curve over the width there is
pub(super) fn show(ui: &mut Ui, curve: &Curve) {
    let t = ui.tokens();
    let (x, y) = (&curve.x, &curve.y);
    if curve.lines.len() > 1 {
        legend(ui, curve);
    }
    let mut plot = Plot::new(("curve", &curve.name))
        .height(HEIGHT)
        .width(ui.available_width())
        // The wheel scrolls the page
        .allow_scroll(false)
        .x_axis_label(label(x))
        .y_axis_label(label(y))
        .x_axis_formatter(|mark, range| tick(x, mark, range))
        .y_axis_formatter(|mark, range| tick(y, mark, range))
        .label_formatter(|at| Some(hover(curve, at)));
    if x.scale == Scale::Logarithmic {
        plot = plot.x_grid_spacer(decades);
    }
    if y.scale == Scale::Logarithmic {
        plot = plot.y_grid_spacer(decades);
    }
    let place = |[a, b]: [f64; 2]| [to_plot(x, a), to_plot(y, b)];
    plot.show(ui, |plot| {
        for (line, colour) in curve.lines.iter().zip(t.colors.cat.iter().cycle()) {
            let points: PlotPoints<'_> = line.points.iter().copied().map(place).collect();
            plot.line(
                Line::new(line.name.as_str(), points)
                    .color(*colour)
                    .width(LINE_WIDTH),
            );
        }
        for mark in &curve.marks {
            let at = place(mark.at);
            let ink: Color32 = t.colors.text;
            // Without a name in the legend: the words stand beside the point
            plot.points(Points::new("", vec![at]).color(ink).radius(MARK_RADIUS));
            let words = RichText::new(format!(" {}", mark.name)).color(ink);
            plot.text(
                Text::new("", PlotPoint::new(at[0], at[1]), words).anchor(Align2::LEFT_BOTTOM),
            );
        }
    });
}

/// The names of the lines in their colours, above the plot: within it they would cover the lines
fn legend(ui: &mut Ui, curve: &Curve) {
    let t = ui.tokens();
    ui.horizontal_wrapped(|ui| {
        for (line, colour) in curve.lines.iter().zip(t.colors.cat.iter().cycle()) {
            let size = egui::vec2(KEY_WIDTH, ui.spacing().interact_size.y);
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let stroke = Stroke::new(LINE_WIDTH, *colour);
            ui.painter().hline(rect.x_range(), rect.center().y, stroke);
            ui.muted_label(&line.name);
            ui.add_space(t.space.s);
        }
    });
}

fn to_plot(axis: &Axis, value: f64) -> f64 {
    match axis.scale {
        Scale::Linear => value,
        Scale::Logarithmic => value.log10(),
    }
}

fn from_plot(axis: &Axis, place: f64) -> f64 {
    match axis.scale {
        Scale::Linear => place,
        Scale::Logarithmic => 10_f64.powf(place),
    }
}

/// `Frequency, Hz`
fn label(axis: &Axis) -> String {
    match axis.unit.symbol() {
        "" => axis.name.clone(),
        symbol => format!("{}, {symbol}", axis.name),
    }
}

fn tick(axis: &Axis, mark: GridMark, range: &RangeInclusive<f64>) -> String {
    let has_label = axis.scale == Scale::Linear || {
        let part = mark.value - mark.value.floor();
        let is_decade = part < 1e-6 || part > 1.0 - 1e-6;
        let is_near = |digit: f64| (part - digit.log10()).abs() < 1e-6;
        let is_narrow = range.end() - range.start() < LABELLED_DECADES;
        is_decade || (is_narrow && (is_near(2.0) || is_near(5.0)))
    };
    match has_label {
        true => axis.unit.show(from_plot(axis, clean(axis, mark))),
        false => String::new(),
    }
}

/// The place of a grid line without what rounding left of a zero
fn clean(axis: &Axis, mark: GridMark) -> f64 {
    let is_zero = axis.scale == Scale::Linear && mark.value.abs() < mark.step_size * 1e-6;
    if is_zero { 0.0 } else { mark.value }
}

/// The lines of a logarithmic axis: each power of ten, and 2 to 9 of it while they are far enough apart
fn decades(input: GridInput) -> Vec<GridMark> {
    let (low, high) = input.bounds;
    let step = ((high - low) / MOST_DECADES).ceil().max(1.0);
    let digits = if high - low <= FINE_DECADES { 9 } else { 1 };
    let first = (low / step).floor();
    let count = ((high / step).floor() - first).clamp(0.0, 2.0 * MOST_DECADES) as usize;
    let powers = (0..=count).map(|i| (first + i as f64) * step);
    let marks = powers.flat_map(|power| {
        (1..=digits).map(move |digit| GridMark {
            value: power + f64::from(digit).log10(),
            step_size: if digit == 1 { step } else { step / 10.0 },
        })
    });
    marks.filter(|m| (low..=high).contains(&m.value)).collect()
}

fn hover(curve: &Curve, at: &HoverPosition<'_>) -> String {
    let (name, at) = match at {
        HoverPosition::NearDataPoint {
            plot_name,
            position,
            ..
        } => (*plot_name, position),
        HoverPosition::Elsewhere { position } => ("", position),
    };
    let of =
        |axis: &Axis, place| format!("{}: {}", axis.name, axis.unit.show(from_plot(axis, place)));
    let values = format!("{}\n{}", of(&curve.x, at.x), of(&curve.y, at.y));
    match name {
        "" => values,
        name => format!("{name}\n{values}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use better_erc::calc::Unit;

    fn marks(low: f64, high: f64) -> Vec<GridMark> {
        decades(GridInput {
            bounds: (low, high),
            base_step_size: 0.01,
        })
    }

    #[test]
    fn a_logarithmic_axis_has_lines_at_each_decade() {
        let axis = Axis::logarithmic("Frequency", Unit::Hertz);
        let range = 0.0..=3.0;
        let labels = marks(0.0, 3.0).into_iter().map(|m| tick(&axis, m, &range));
        let labels: Vec<String> = labels.filter(|l| !l.is_empty()).collect();
        assert_eq!(labels, ["1 Hz", "10 Hz", "100 Hz", "1 kHz"]);
        assert_eq!(marks(0.0, 3.0).len(), 3 * 9 + 1);
    }

    #[test]
    fn a_narrow_axis_has_labels_within_a_decade() {
        let axis = Axis::logarithmic("Frequency", Unit::Hertz);
        let range = 0.1..=0.9;
        let labels = marks(0.1, 0.9).into_iter().map(|m| tick(&axis, m, &range));
        let labels: Vec<String> = labels.filter(|l| !l.is_empty()).collect();
        assert_eq!(labels, ["2 Hz", "5 Hz"]);
    }

    #[test]
    fn a_far_zoom_keeps_the_lines_few() {
        assert!(marks(-1e9, 1e9).len() < 30);
    }
}

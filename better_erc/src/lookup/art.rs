//! A net drawn in the terminal, top to bottom: the net is a vertical spine, and each piece hangs off it to the right
//! on its own row, so names, values and pin functions never cover each other. A passive is drawn inline as
//! `──[R303 10K]──`, the net behind it continues as a short spine of its own, and a rail or a ground ends the line
//! with its symbol.

use super::text::{BOLD, DIM, ROLE, WARN, divider, paint};
use super::{Branch, FarNet, NetPower, NetReport, PinEnd};
use std::fmt::Write as _;

/// The characters a drawing is made of
pub(super) struct Glyphs {
    down: &'static str,
    tee: &'static str,
    last: &'static str,
    across: &'static str,
    /// A far net that goes on below: the corner its spine starts from
    split: &'static str,
    rail: &'static str,
    ground: &'static str,
}

/// Box-drawing characters
pub(super) const UNICODE: Glyphs = Glyphs {
    down: "│",
    tee: "├",
    last: "└",
    across: "─",
    split: "┬",
    rail: "△",
    ground: "▽",
};

/// Plain ASCII, for a terminal or a file without box drawing
pub(super) const ASCII: Glyphs = Glyphs {
    down: "|",
    tee: "+",
    last: "`",
    across: "-",
    split: "+",
    rail: "^",
    ground: "v",
};

/// One piece on a spine
enum Row<'a> {
    Pin(&'a PinEnd),
    Branch(&'a Branch),
    Text(String),
}

/// The net of `report` drawn with `g`, each line after `indent`
pub(super) fn draw(out: &mut String, report: &NetReport, g: &Glyphs, indent: &str, colour: bool) {
    let _ = writeln!(
        out,
        "{indent}{}{}",
        marker(report.power, g),
        paint(colour, BOLD, &report.net)
    );
    let branched = |p: &PinEnd| {
        report
            .tree
            .iter()
            .any(|b| b.part == p.reference && b.pin == p.pin)
    };
    let mut rows: Vec<Row> = report
        .pins
        .iter()
        .filter(|p| !branched(p))
        .map(Row::Pin)
        .collect();
    rows.extend(report.tree.iter().map(Row::Branch));
    if !report.decoupling.is_empty() {
        rows.push(Row::Text(format!(
            "{} {}",
            paint(colour, ROLE, "capacitors to rails and grounds:"),
            report.decoupling.join(", ")
        )));
    }
    if rows.is_empty() {
        rows.push(Row::Text(paint(colour, DIM, "no pins")));
    }
    spine(out, indent, &rows, g, colour);
}

/// `△ `, `▽ `, nothing for a signal
fn marker(power: NetPower, g: &Glyphs) -> String {
    match power {
        NetPower::Signal => String::new(),
        NetPower::Rail { .. } => format!("{} ", g.rail),
        NetPower::Ground => format!("{} ", g.ground),
    }
}

/// The rows hanging off a spine whose line runs down at the column `prefix` ends at
fn spine(out: &mut String, prefix: &str, rows: &[Row], g: &Glyphs, colour: bool) {
    let pins: Vec<&PinEnd> = rows
        .iter()
        .filter_map(|r| match r {
            Row::Pin(p) => Some(*p),
            _ => None,
        })
        .collect();
    let widths = PinWidths::of(&pins);
    for (i, row) in rows.iter().enumerate() {
        let last = i + 1 == rows.len();
        let conn = if last { g.last } else { g.tee };
        let below = format!("{prefix}{}", if last { " " } else { g.down });
        let lead = format!("{prefix}{conn}{}{} ", g.across, g.across);
        match row {
            Row::Pin(p) => {
                let _ = writeln!(out, "{lead}{}", widths.line(p, colour));
            }
            Row::Text(t) => {
                let _ = writeln!(out, "{lead}{t}");
            }
            Row::Branch(b) => branch(out, prefix, conn, &below, b, g, colour),
        }
    }
}

/// A passive inline, `├──[R303 10K]──`, then the net behind it: on the same line when nothing hangs off it, else
/// as the head of a spine of its own
fn branch(
    out: &mut String,
    prefix: &str,
    conn: &str,
    below: &str,
    b: &Branch,
    g: &Glyphs,
    colour: bool,
) {
    let a = g.across;
    let part = if b.value.is_empty() {
        b.part.clone()
    } else {
        format!("{} {}", b.part, b.value)
    };
    let head = format!("{conn}{a}{a}[{part}]{a}{a}");
    let shown = format!("{conn}{a}{a}[{}]{a}{a}", paint(colour, BOLD, &part));
    let rows = far_rows(&b.far, colour);
    let mut note = vec![paint(colour, DIM, &b.class)];
    if let Some(r) = b.role {
        note.push(paint(colour, ROLE, r.name()));
    }
    if b.dnp {
        note.push(paint(colour, WARN, "DNP"));
    }
    let name = far_name(&b.far, g, colour);
    let note = note.join(", ");
    if rows.is_empty() {
        let _ = writeln!(out, "{prefix}{shown}{a}{a} {name}  {note}");
        return;
    }
    let _ = writeln!(out, "{prefix}{shown}{}{a} {name}  {note}", g.split);
    let width = head.chars().count();
    let child = format!("{below}{}", " ".repeat(width - 1));
    spine(out, &child, &rows, g, colour);
}

/// What hangs off a far net: its pins, its divider and its passives; nothing for a ground, a net shown above, or a
/// pin on no net
fn far_rows<'a>(f: &'a FarNet, colour: bool) -> Vec<Row<'a>> {
    if f.repeat || f.net.is_none() || f.power == NetPower::Ground {
        return Vec::new();
    }
    let mut rows: Vec<Row> = f.ends.iter().map(Row::Pin).collect();
    if let Some(d) = &f.divider {
        rows.push(Row::Text(format!(
            "{} {}",
            paint(colour, ROLE, "divider"),
            divider(d)
        )));
    }
    rows.extend(f.branches.iter().map(Row::Branch));
    rows
}

/// `△ +5V (rail 5 V)`, `▽ GND`, `/USB_VBUS`, `/HUB_EN (above)`, `no net`
fn far_name(f: &FarNet, g: &Glyphs, colour: bool) -> String {
    let Some(net) = &f.net else {
        return paint(colour, DIM, "no net");
    };
    let mut s = format!("{}{}", marker(f.power, g), paint(colour, BOLD, net));
    if let NetPower::Rail { volts: Some(_) } = f.power {
        let _ = write!(s, " ({})", f.power);
    }
    if f.repeat {
        s.push_str(" (above)");
    }
    s
}

/// The widths of the columns of the pins on one spine, so they line up
struct PinWidths {
    label: usize,
    function: usize,
    etype: usize,
    value: usize,
}

impl PinWidths {
    fn of(pins: &[&PinEnd]) -> PinWidths {
        let w = |f: &dyn Fn(&PinEnd) -> String| {
            pins.iter().map(|p| f(p).chars().count()).max().unwrap_or(0)
        };
        PinWidths {
            label: w(&|p| p.label()),
            function: w(&|p| p.function()),
            etype: w(&|p| p.etype.clone().unwrap_or_default()),
            value: w(&|p| p.value.clone()),
        }
    }

    /// `U301.55  PD2  bidirectional  STM32G474RET6  MCU`, padded to the spine's columns
    fn line(&self, p: &PinEnd, colour: bool) -> String {
        let pad = |s: &str, w: usize| {
            if w == 0 {
                String::new()
            } else {
                format!("{s}{}  ", " ".repeat(w - s.chars().count()))
            }
        };
        let label = p.label();
        let mut line = paint(colour, BOLD, &label);
        line.push_str(&" ".repeat(self.label - label.chars().count() + 2));
        line.push_str(&pad(&p.function(), self.function));
        line.push_str(&pad(&p.etype.clone().unwrap_or_default(), self.etype));
        line.push_str(&pad(&p.value, self.value));
        let mut extra = Vec::new();
        if let Some(u) = &p.unit {
            extra.push(format!("unit {u}"));
        }
        let class = super::text::ic_class(p);
        if !class.is_empty() {
            extra.push(paint(colour, DIM, &class));
        }
        if p.dnp {
            extra.push(paint(colour, WARN, "DNP"));
        }
        line.push_str(&extra.join("  "));
        line.trim_end().to_owned()
    }
}

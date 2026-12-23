//! The reports as a terminal shows them: aligned columns, the tree drawn with box lines, colour on request.

use super::art;
use super::{
    Branch, Divider, FarNet, FindingLine, NetPower, NetReport, PartReport, PartsReport, PinEnd,
};
use anstyle::{AnsiColor, Style};
use std::fmt::Write as _;

pub(crate) const BOLD: Style = Style::new().bold();
pub(crate) const DIM: Style = Style::new().dimmed();
pub(super) const ROLE: Style = AnsiColor::Cyan.on_default();
pub(crate) const WARN: Style = AnsiColor::Yellow.on_default().bold();

/// Text with the style it is shown in when colour is on
pub(crate) struct Cell(pub(crate) String, pub(crate) Style);

/// Text in a style, or plain without colour
pub(crate) fn paint(colour: bool, style: Style, text: &str) -> String {
    if colour && !text.is_empty() {
        format!("{}{text}{}", style.render(), style.render_reset())
    } else {
        text.to_owned()
    }
}

/// Rows with their columns padded to the widest cell, each line after `indent`; a column empty in every row is
/// dropped
pub(crate) fn table(out: &mut String, indent: &str, rows: &[Vec<Cell>], colour: bool) {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..columns)
        .map(|c| {
            rows.iter()
                .filter_map(|r| r.get(c))
                .map(|cell| cell.0.chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    for row in rows {
        let mut line = String::from(indent);
        let last = row.iter().rposition(|c| !c.0.is_empty()).unwrap_or(0);
        for (c, cell) in row.iter().enumerate().take(last + 1) {
            if widths[c] == 0 {
                continue;
            }
            line.push_str(&paint(colour, cell.1, &cell.0));
            if c < last {
                let pad = widths[c] - cell.0.chars().count() + 2;
                line.push_str(&" ".repeat(pad));
            }
        }
        out.push_str(&line);
        out.push('\n');
    }
}

pub(crate) fn plain(s: impl Into<String>) -> Cell {
    Cell(s.into(), Style::new())
}

/// `(rail 5 V)`, `(ground)`, empty for a signal
fn power_note(p: NetPower) -> String {
    match p {
        NetPower::Signal => String::new(),
        p => format!(" ({p})"),
    }
}

impl NetReport {
    /// The report as text, coloured when `colour`
    pub fn render(&self, colour: bool) -> String {
        self.compose(colour, None)
    }

    /// The report as text with the net drawn top to bottom in place of the pin list and the tree: box-drawing
    /// characters, or plain ASCII when `ascii`
    pub fn render_drawn(&self, colour: bool, ascii: bool) -> String {
        self.compose(
            colour,
            Some(if ascii { &art::ASCII } else { &art::UNICODE }),
        )
    }

    fn compose(&self, colour: bool, drawn: Option<&art::Glyphs>) -> String {
        let mut out = String::new();
        let _ = write!(out, "{}  {}", paint(colour, BOLD, &self.net), self.power);
        if let Some(pin) = &self.named_by {
            let _ = write!(out, "  at {pin}");
        }
        if let Some(v) = &self.variant {
            let _ = write!(out, "  variant {v}");
        }
        out.push('\n');
        let mut head: Vec<Vec<Cell>> = Vec::new();
        for (i, n) in self.names.iter().enumerate() {
            let sheets: Vec<String> = n
                .sheets
                .iter()
                .map(|s| {
                    if s.count > 1 {
                        format!("{} x{}", s.sheet, s.count)
                    } else {
                        s.sheet.clone()
                    }
                })
                .collect();
            head.push(vec![
                plain(if i == 0 { "names " } else { "" }),
                plain(n.text.clone()),
                Cell(n.kind.replace('_', " "), DIM),
                plain(sheets.join(", ")),
            ]);
        }
        table(&mut out, "  ", &head, colour);
        let _ = writeln!(out, "  sheets  {}", self.sheets.join(", "));
        out.push('\n');
        if let Some(g) = drawn {
            art::draw(&mut out, self, g, "  ", colour);
        } else {
            self.sections(&mut out, colour);
        }
        self.tail(&mut out, colour);
        out
    }

    /// The pin list and the tree
    fn sections(&self, out: &mut String, colour: bool) {
        let _ = writeln!(out, "pins ({})", self.pins.len());
        table(out, "  ", &pin_rows(&self.pins, true), colour);
        if self.depth > 0 {
            out.push('\n');
            let _ = writeln!(out, "through passives (depth {})", self.depth);
            if self.tree.is_empty() {
                out.push_str("  none\n");
            }
            tree(out, "  ", &self.tree, colour);
            if !self.decoupling.is_empty() {
                let _ = writeln!(
                    out,
                    "  {} {}",
                    paint(colour, ROLE, "capacitors to rails and grounds:"),
                    self.decoupling.join(", ")
                );
            }
        }
    }

    /// The divider, the rails and the findings
    fn tail(&self, out: &mut String, colour: bool) {
        if let Some(d) = &self.divider {
            out.push('\n');
            let _ = writeln!(out, "divider  {}", divider(d));
        }
        if !self.rails.is_empty() {
            out.push('\n');
            let note = if self.cross_rail {
                paint(colour, WARN, "  parts on different rails")
            } else {
                String::new()
            };
            let _ = writeln!(out, "rails{note}");
            let rows: Vec<Vec<Cell>> = self
                .rails
                .iter()
                .map(|r| {
                    let rails = if r.rails.is_empty() {
                        "no rail found".to_owned()
                    } else {
                        r.rails.join(", ")
                    };
                    let through = if r.through.is_empty() {
                        String::new()
                    } else {
                        format!("through {}", r.through.join(", "))
                    };
                    vec![plain(r.reference.clone()), plain(rails), Cell(through, DIM)]
                })
                .collect();
            table(out, "  ", &rows, colour);
        }
        findings(out, self.findings.as_deref(), colour);
    }
}

/// The rows of a pin list: group (on its first row), pin, function, type, unit, value, class, sheet, DNP
fn pin_rows(pins: &[PinEnd], sheet: bool) -> Vec<Vec<Cell>> {
    let mut rows = Vec::new();
    let mut group = None;
    for p in pins {
        let first = group != Some(p.group);
        group = Some(p.group);
        rows.push(vec![
            Cell(
                if first {
                    p.group.name().to_owned()
                } else {
                    String::new()
                },
                DIM,
            ),
            Cell(p.label(), BOLD),
            plain(p.function()),
            plain(p.etype.clone().unwrap_or_default()),
            plain(
                p.unit
                    .as_ref()
                    .map(|u| format!("unit {u}"))
                    .unwrap_or_default(),
            ),
            plain(p.value.clone()),
            Cell(ic_class(p), DIM),
            plain(if sheet {
                p.sheet.clone()
            } else {
                String::new()
            }),
            Cell(
                if p.dnp {
                    "DNP".to_owned()
                } else {
                    String::new()
                },
                WARN,
            ),
        ]);
    }
    rows
}

/// The class of an IC when it says more than `IC`, else nothing
pub(super) fn ic_class(p: &PinEnd) -> String {
    if p.group == super::Group::Ic && p.class != "IC" {
        p.class.clone()
    } else {
        String::new()
    }
}

/// The branches of a tree, each line after `indent`
fn tree(out: &mut String, indent: &str, branches: &[Branch], colour: bool) {
    for (i, b) in branches.iter().enumerate() {
        let last = i + 1 == branches.len();
        let (here, below) = if last {
            ("└─ ", "   ")
        } else {
            ("├─ ", "│  ")
        };
        let mut line = format!("{indent}{here}{}", paint(colour, BOLD, &b.part));
        if !b.value.is_empty() {
            let _ = write!(line, " {}", b.value);
        }
        let _ = write!(line, " {}", paint(colour, DIM, &b.class));
        if b.dnp {
            let _ = write!(line, " {}", paint(colour, WARN, "DNP"));
        }
        if let Some(r) = b.role {
            let _ = write!(line, ", {}", paint(colour, ROLE, r.name()));
        }
        let _ = write!(line, " -> {}", far_name(&b.far, colour));
        out.push_str(&line);
        out.push('\n');
        far(out, &format!("{indent}{below}"), &b.far, colour);
    }
}

/// `/USB_VBUS (rail 5 V)`, `no net`, `GND (ground)`
fn far_name(f: &FarNet, colour: bool) -> String {
    let Some(net) = &f.net else {
        return "no net".to_owned();
    };
    let mut s = format!("{}{}", paint(colour, BOLD, net), power_note(f.power));
    if f.repeat {
        s.push_str(" (above)");
    }
    s
}

/// What is on a far net: its ends, its divider, its branches
fn far(out: &mut String, indent: &str, f: &FarNet, colour: bool) {
    let mut rows = Vec::new();
    for e in &f.ends {
        let mut row = vec![
            plain("="),
            Cell(e.label(), BOLD),
            plain(e.function()),
            plain(e.etype.clone().unwrap_or_default()),
            plain(e.value.clone()),
        ];
        row.push(Cell(ic_class(e), DIM));
        if e.dnp {
            row.push(Cell("DNP".to_owned(), WARN));
        }
        rows.push(row);
    }
    table(out, indent, &rows, colour);
    if let Some(d) = &f.divider {
        let _ = writeln!(out, "{indent}divider  {}", divider(d));
    }
    tree(out, indent, &f.branches, colour);
}

/// `R303 10K from /USB_VBUS, R304 100K to GND: 0.909, 4.55 V`
pub(super) fn divider(d: &Divider) -> String {
    let mut s = format!(
        "{} from {}, {} to {}",
        d.upper.join(" || "),
        d.from.join(", "),
        d.lower.join(" || "),
        d.to.join(", ")
    );
    if let Some(r) = d.ratio {
        let _ = write!(s, ": ratio {r:.3}");
    }
    if let Some(v) = d.volts {
        let _ = write!(s, ", {}", super::volts(v));
    }
    s
}

/// The findings section; nothing when the checks did not run
fn findings(out: &mut String, findings: Option<&[FindingLine]>, colour: bool) {
    let Some(findings) = findings else {
        return;
    };
    out.push('\n');
    let _ = writeln!(out, "findings ({})", findings.len());
    if findings.is_empty() {
        out.push_str("  none\n");
    }
    let rows: Vec<Vec<Cell>> = findings
        .iter()
        .map(|f| {
            let waived = f
                .waived
                .as_ref()
                .map(|w| format!("waived: {w}"))
                .unwrap_or_default();
            vec![
                Cell(f.check.clone(), BOLD),
                plain(f.severity.clone()),
                Cell(format!("#{}", f.id), DIM),
                plain(f.message.clone()),
                Cell(waived, DIM),
            ]
        })
        .collect();
    table(out, "  ", &rows, colour);
}

impl PartsReport {
    /// The lists as text, coloured when `colour`: each design with one line per part
    pub fn render(&self, colour: bool) -> String {
        let mut out = String::new();
        for (i, d) in self.designs.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            let path = paint(colour, BOLD, &d.path.display().to_string());
            if let Some(e) = &d.error {
                let _ = writeln!(out, "{path}  {}: {e}", paint(colour, WARN, "not read"));
                continue;
            }
            let _ = writeln!(out, "{path} ({} parts)", d.parts.len());
            let rows: Vec<Vec<Cell>> = d.parts.iter().map(part_row).collect();
            table(&mut out, "  ", &rows, colour);
        }
        out
    }
}

/// A part of a list: reference, value, class, symbol, MPNs, footprint, pin count and `DNP`
fn part_row(p: &PartReport) -> Vec<Cell> {
    let dnp = if p.dnp { "DNP" } else { "" };
    let mpns: Vec<&str> = p.mpns.iter().map(|(_, mpn)| mpn.as_str()).collect();
    vec![
        Cell(p.reference.clone(), BOLD),
        plain(p.value.clone()),
        plain(p.class.clone()),
        plain(p.symbol.clone()),
        plain(mpns.join(", ")),
        plain(p.footprint.clone().unwrap_or_default()),
        plain(format!("{} pins", p.pins.len())),
        Cell(dnp.to_owned(), WARN),
    ]
}

impl PartReport {
    /// The report as text, coloured when `colour`
    pub fn render(&self, colour: bool) -> String {
        let mut out = String::new();
        let _ = write!(
            out,
            "{}  {}  {}",
            paint(colour, BOLD, &self.reference),
            self.value,
            self.class
        );
        if self.dnp {
            let _ = write!(out, "  {}", paint(colour, WARN, "DNP"));
        }
        if let Some(v) = &self.variant {
            let _ = write!(out, "  variant {v}");
        }
        out.push('\n');
        let mut head = vec![vec![plain("symbol"), plain(self.symbol.clone())]];
        if let Some(d) = &self.description {
            head.push(vec![plain("description"), plain(d.clone())]);
        }
        for (field, mpn) in &self.mpns {
            head.push(vec![plain("mpn"), plain(format!("{mpn} ({field})"))]);
        }
        if let Some(f) = &self.footprint {
            head.push(vec![plain("footprint"), plain(f.clone())]);
        }
        head.push(vec![plain("sheet"), plain(self.sheets.join(", "))]);
        if !self.rails.is_empty() {
            head.push(vec![plain("rails"), plain(self.rails.join(", "))]);
        }
        table(&mut out, "  ", &head, colour);
        out.push('\n');
        match &self.pattern {
            Some(p) => {
                let _ = writeln!(out, "pins matching {p} ({})", self.pins.len());
            }
            None => {
                let _ = writeln!(out, "pins ({})", self.pins.len());
            }
        }
        let rows: Vec<Vec<Cell>> = self
            .pins
            .iter()
            .map(|p| {
                let function = match &p.alt {
                    Some(a) if *a != p.name => format!("{} ({a})", p.name),
                    _ => p.name.clone(),
                };
                let (net, style) = match (&p.net, p.no_connect) {
                    (Some(n), _) => (n.clone(), BOLD),
                    (None, true) => ("no connect".to_owned(), DIM),
                    (None, false) => ("no net".to_owned(), WARN),
                };
                let ends = match p.power {
                    Some(NetPower::Signal) | None => p.others.join(", "),
                    Some(power) => power.to_string(),
                };
                let ends = if ends.is_empty() || p.net.is_none() {
                    ends
                } else {
                    format!("-> {ends}")
                };
                vec![
                    plain(p.pin.clone()),
                    plain(function),
                    plain(p.etype.clone().unwrap_or_default()),
                    plain(
                        p.unit
                            .as_ref()
                            .map(|u| format!("unit {u}"))
                            .unwrap_or_default(),
                    ),
                    Cell(net, style),
                    plain(ends),
                ]
            })
            .collect();
        table(&mut out, "  ", &rows, colour);
        findings(&mut out, self.findings.as_deref(), colour);
        out
    }
}

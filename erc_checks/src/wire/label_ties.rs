//! The wires a label sits on, for the checks that tell a name joined by drawing from one joined by its text
//! (`WIRE-5`, `WIRE-12`)

use crate::Ctx;
use erc_analysis::scene::Tie;
use erc_model::geometry::SheetGeometry;
use erc_model::{LabelId, LabelKind};

/// A label as drawn, with the wires, pins and labels it touches
pub(super) struct LabelTie<'c> {
    pub geometry: &'c SheetGeometry,
    pub tie: &'c Tie,
    /// The label's text as shown
    text: &'c str,
}

impl LabelTie<'_> {
    /// Whether a global label of the same text is on the same wires
    pub fn has_global_label(&self) -> bool {
        self.tie.labels.iter().any(|i| {
            let l = &self.geometry.labels[*i];
            l.kind == LabelKind::Global && l.text.text == self.text
        })
    }

    /// Whether a power symbol of the same text is on the same wires
    pub fn has_power_symbol(&self) -> bool {
        self.tie.pins.iter().any(|p| {
            let s = &self.geometry.symbols[p.symbol];
            s.power && s.value == self.text
        })
    }
}

/// The wires of a label, found by its kind and position in its sheet file; `None` for a sheet pin, a power symbol
/// and a label the drawing does not hold
pub(super) fn label_tie<'c>(cx: &'c Ctx, label: LabelId) -> Option<LabelTie<'c>> {
    let b = cx.board();
    let l = b.label(label);
    let at = l.at?;
    let file = &b.sheet(l.sheet).file;
    let scene = cx.scenes().iter().find(|s| s.geometry.file == *file)?;
    let geometry = scene.geometry;
    let (index, drawn) = geometry
        .labels
        .iter()
        .enumerate()
        .find(|(_, d)| d.kind == l.kind && d.at == at)?;
    let tie = scene.ties.iter().find(|t| t.labels.contains(&index))?;
    Some(LabelTie {
        geometry,
        tie,
        text: &drawn.text.text,
    })
}

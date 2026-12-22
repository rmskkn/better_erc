//! The wires of a sheet one by one, each with its scene item, and where two of them share a run: read by the checks
//! of single segments (`DRAW-3` to `DRAW-6`)

use erc_analysis::scene::{Item, ItemKind, Scene, SheetPinRef};
use erc_model::Pt;
use erc_model::geometry::{DrawnWire, Segment};
use std::collections::BTreeSet;

/// Every wire of the sheet with its item, by the wire's index in the geometry
pub(super) fn drawn_wires<'s>(scene: &'s Scene) -> Vec<(&'s DrawnWire, &'s Item)> {
    let items = scene.items.iter().filter(|i| i.kind == ItemKind::Wire);
    scene.geometry.wires.iter().zip(items).collect()
}

/// The item of a sheet symbol's pin
pub(super) fn sheet_pin_item<'s>(scene: &'s Scene, pin: SheetPinRef) -> Option<&'s Item> {
    let own = |i: &&Item| i.kind == ItemKind::SheetPin && i.owner == Some(pin.sheet);
    scene.items.iter().filter(own).nth(pin.pin)
}

/// The run two segments share, when they lie on one line and overlap by more than a point
pub(super) fn shared_run(a: Segment, b: Segment) -> Option<Segment> {
    let of_a = [a.a, a.b].into_iter().filter(|p| b.contains(*p));
    let of_b = [b.a, b.b].into_iter().filter(|p| a.contains(*p));
    // Two points on both segments put them on one line
    let common: BTreeSet<Pt> = of_a.chain(of_b).collect();
    let (first, last) = (common.first()?, common.last()?);
    (first != last).then(|| Segment::new(*first, *last))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(a: (i64, i64), b: (i64, i64)) -> Segment {
        Segment::new(Pt::new(a.0, a.1), Pt::new(b.0, b.1))
    }

    #[test]
    fn runs_are_shared_on_one_line_only() {
        let s = seg((0, 0), (10, 0));
        assert_eq!(
            shared_run(s, seg((15, 0), (5, 0))),
            Some(seg((5, 0), (10, 0)))
        );
        assert_eq!(
            shared_run(s, seg((2, 0), (4, 0))),
            Some(seg((2, 0), (4, 0)))
        );
        assert_eq!(shared_run(s, s), Some(s));
        assert_eq!(
            shared_run(seg((0, 0), (10, 10)), seg((5, 5), (20, 20))),
            Some(seg((5, 5), (10, 10)))
        );
        // End to end, a T, a crossing, side by side, no length
        for other in [
            seg((10, 0), (20, 0)),
            seg((5, 0), (5, 10)),
            seg((5, -5), (5, 5)),
            seg((0, 1), (10, 1)),
            seg((5, 0), (5, 0)),
        ] {
            assert_eq!(shared_run(s, other), None, "{other:?}");
        }
    }
}

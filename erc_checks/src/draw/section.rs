//! The sections of a sheet: each heading with its Spec note and the parts below it, by where they stand and by what
//! they are wired to

use super::{HEADING_SIZE, SECTION_REACH, nm};
use crate::Ctx;
use crate::meta::CheckMeta;
use erc_analysis::scene::{Item, ItemKind as K, PinRef, Scene};
use erc_model::Pt;
use erc_model::geometry::Rect;
use std::collections::BTreeMap;

/// A heading with what it heads
pub(super) struct Section<'s> {
    /// The heading's text
    pub title: String,
    pub heading: &'s Item,
    /// Parts, power symbols and labels, wires left out: they run between sections
    pub items: Vec<&'s Item>,
    /// The box around the heading, its Spec note and the items
    pub rect: Rect,
}

/// The heading of the sections that may hold a thing at `p`: above it, and at most `reach` right of it when a reach is
/// given; the nearest
fn heading_of(heads: &[&Item], p: Pt, reach: Option<i64>) -> Option<usize> {
    let within = |h: &Item| reach.is_none_or(|r| h.rect.min.x - r <= p.x);
    let above = |h: &&&Item| h.rect.min.y <= p.y && within(h);
    let by = |h: &&&Item| (p.x - h.rect.min.x).abs() + (p.y - h.rect.min.y).abs();
    let near = heads.iter().filter(above).min_by_key(by)?;
    heads.iter().position(|h| std::ptr::eq(*h, *near))
}

/// A symbol or a label to sort into a section
struct Thing {
    rect: Rect,
    /// The ties it is on
    ties: Vec<usize>,
    /// The heading it stands under within the reach, by index
    home: Option<usize>,
    /// The nearest heading above it, however far left of that heading it stands
    nearest: Option<usize>,
}

/// How a thing is linked to one whose section is known: not by wire, the gap between them, the heading. The least is
/// the best: a wire first, then the nearest.
type Link = (bool, i64, usize);

/// The link of `open` to `known`: over a shared tie into any section, else only into one of its own two headings
fn link(open: &Thing, known: &Thing) -> Option<Link> {
    let home = known.home?;
    let wired = open.ties.iter().any(|t| known.ties.contains(t));
    let own = [open.home, open.nearest].contains(&Some(home));
    (wired || own).then(|| (!wired, open.rect.gap(known.rect), home))
}

/// Settles the things left of the reach of the heading nearest to them: each goes to the section of the thing it is
/// wired to, or of the one beside it when no wire says, the closest pair first
fn settle(things: &mut [Thing]) {
    let (mut open, known): (Vec<usize>, Vec<usize>) =
        (0..things.len()).partition(|i| things[*i].home != things[*i].nearest);
    let mut best: BTreeMap<usize, Link> = open
        .iter()
        .filter_map(|o| {
            let links = known.iter().filter_map(|k| link(&things[*o], &things[*k]));
            Some((*o, links.min()?))
        })
        .collect();
    while let Some((at, i)) = best.iter().map(|(i, l)| (*l, *i)).min() {
        best.remove(&i);
        open.retain(|o| *o != i);
        things[i].home = Some(at.2);
        for o in &open {
            if let Some(l) = link(&things[*o], &things[i]) {
                best.entry(*o).and_modify(|b| *b = (*b).min(l)).or_insert(l);
            }
        }
    }
}

/// The heading of each symbol, by its index in the scene's geometry, and of each label, by its index in the scene's
/// items; a thing under no heading is left out
fn homes(
    scene: &Scene,
    heads: &[&Item],
    reach: i64,
) -> (BTreeMap<usize, usize>, BTreeMap<usize, usize>) {
    let mut pin_ties: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (t, tie) in scene.ties.iter().enumerate() {
        for PinRef { symbol, .. } in &tie.pins {
            pin_ties.entry(*symbol).or_default().push(t);
        }
    }
    // Which symbol (`Ok`) or label (`Err`) each thing is
    let mut whose: Vec<Result<usize, usize>> = Vec::new();
    let mut things: Vec<Thing> = Vec::new();
    for (i, item) in scene.items.iter().enumerate() {
        let (who, ties) = match (item.kind, item.owner) {
            (K::Body | K::Power, Some(s)) => (Ok(s), pin_ties.remove(&s).unwrap_or_default()),
            (K::Label, _) => (Err(i), item.tie.into_iter().collect()),
            _ => continue,
        };
        let center = item.rect.center();
        whose.push(who);
        things.push(Thing {
            rect: item.rect,
            ties,
            home: heading_of(heads, center, Some(reach)),
            nearest: heading_of(heads, center, None),
        });
    }
    settle(&mut things);
    let (mut symbols, mut labels) = (BTreeMap::new(), BTreeMap::new());
    for (who, thing) in whose.into_iter().zip(&things) {
        if let Some(home) = thing.home {
            match who {
                Ok(s) => symbols.insert(s, home),
                Err(l) => labels.insert(l, home),
            };
        }
    }
    (symbols, labels)
}

/// The sheet's sections, in file order; a symbol's things go with its body
pub(super) fn sections<'s>(cx: &Ctx, meta: &CheckMeta, scene: &'s Scene) -> Vec<Section<'s>> {
    let size = nm(cx, meta, &HEADING_SIZE);
    let reach = nm(cx, meta, &SECTION_REACH);
    let texts = scene.items.iter().filter(|i| i.kind == K::Text);
    // A heading is any free text at the heading size, bold or not (the drawing guide)
    let heads: Vec<(&Item, &str)> = texts
        .zip(&scene.geometry.texts)
        .filter(|(_, t)| t.text.size.0 == size)
        .map(|(i, t)| (i, t.text.text.as_str()))
        .collect();
    let items: Vec<&Item> = heads.iter().map(|(i, _)| *i).collect();
    let mut out: Vec<Section> = heads
        .iter()
        .map(|(item, title)| {
            let boxes = scene.items.iter().filter(|o| o.kind == K::TextBox);
            let own = boxes.filter(|o| scene.grouped(item, o));
            Section {
                title: title.lines().next().unwrap_or("").to_string(),
                heading: item,
                items: Vec::new(),
                rect: own.fold(item.rect, |r, o| r.union(o.rect)),
            }
        })
        .collect();
    let (of_symbol, of_label) = homes(scene, &items, reach);
    for (i, item) in scene.items.iter().enumerate() {
        let home = match item.kind {
            K::Body | K::Pin | K::Power | K::Field => item.owner.and_then(|o| of_symbol.get(&o)),
            K::Label => of_label.get(&i),
            _ => None,
        };
        if let Some(home) = home {
            out[*home].rect = out[*home].rect.union(item.rect);
            out[*home].items.push(item);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 10 by 10 thing at `x`, on these ties, between the headings `home` and `nearest`
    fn thing(x: i64, ties: &[usize], home: usize, nearest: usize) -> Thing {
        Thing {
            rect: Rect::of(Pt::new(x, 0), Pt::new(x + 10, 10)),
            ties: ties.to_vec(),
            home: Some(home),
            nearest: Some(nearest),
        }
    }

    #[test]
    fn a_wire_goes_before_a_neighbour() {
        // The open one stands beside the first section's thing and is wired to the second's
        let mut things = [
            thing(0, &[1], 0, 0),
            thing(20, &[2], 0, 1),
            thing(90, &[2], 1, 1),
        ];
        settle(&mut things);
        assert_eq!(things[1].home, Some(1));
    }

    #[test]
    fn a_chain_follows_its_first_link() {
        // Wired to each other only: the one beside the second section's thing takes the other along
        let mut things = [
            thing(0, &[1], 0, 0),
            thing(30, &[3], 0, 1),
            thing(70, &[3], 0, 1),
            thing(90, &[2], 1, 1),
        ];
        settle(&mut things);
        assert_eq!((things[1].home, things[2].home), (Some(1), Some(1)));
    }

    #[test]
    fn without_a_known_neighbour_the_reach_decides() {
        let mut things = [thing(0, &[], 0, 1)];
        settle(&mut things);
        assert_eq!(things[0].home, Some(0));
    }
}

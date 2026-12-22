//! The nets of a pin number drawn more than once on one part: in several units, or twice in one. The board graph
//! keeps one pin per number, so its other nets are read from the drawing.

use crate::Ctx;
use erc_analysis::scene::{PinRef, Scene};
use erc_model::geometry::DrawnSymbol;
use erc_model::{Board, EcadPinType, NetId, PartId, Pt, SheetId, UnitPlacement};
use std::collections::BTreeMap;

/// One place a repeated pin is drawn whose net is known
pub(super) struct DrawnNet {
    /// The placed unit, by index into the part's units
    pub placement: usize,
    /// Its unit number
    pub unit: u32,
    pub net: NetId,
}

/// A pin number drawn more than once on one part
pub(super) struct RepeatedPin {
    pub part: PartId,
    pub number: String,
    /// The drawings whose net is known; one wired to nothing with a name or another part's pin is left out
    pub nets: Vec<DrawnNet>,
}

/// One drawing of a pin
struct Site<'s, 'a> {
    placement: usize,
    unit: u32,
    sheet: SheetId,
    scene: &'s Scene<'a>,
    pin: PinRef,
}

type Sites<'s, 'a> = BTreeMap<(PartId, &'a str), Vec<Site<'s, 'a>>>;
type Symbols<'a> = BTreeMap<(SheetId, &'a str), PartId>;

/// The scene a placed unit is drawn in, and its index among the scene's symbols
fn find<'s, 'a>(
    scenes: &'s [Scene<'a>],
    b: &Board,
    u: &UnitPlacement,
) -> Option<(&'s Scene<'a>, usize)> {
    let file = &b.sheet(u.sheet).file;
    let scene = scenes.iter().find(|s| s.geometry.file == *file)?;
    let symbol = scene
        .geometry
        .symbols
        .iter()
        .position(|s| !s.uuid.is_empty() && s.uuid == u.uuid && s.unit == u.unit)?;
    Some((scene, symbol))
}

/// The placed unit as drawn
pub(super) fn drawn_unit<'a>(cx: &Ctx<'a>, u: &UnitPlacement) -> Option<&'a DrawnSymbol> {
    let (scene, symbol) = find(cx.scenes(), cx.board(), u)?;
    let geometry = scene.geometry;
    Some(&geometry.symbols[symbol])
}

/// The net of the label, sheet pin or power symbol drawn at `at`
fn label_net(b: &Board, sheet: SheetId, at: Pt, power: bool) -> Option<NetId> {
    b.labels
        .iter()
        .filter(|l| l.sheet == sheet && l.at == Some(at) && l.kind.is_power() == power)
        .find_map(|l| l.net)
}

/// The net of a hidden pin that nothing on the sheet touches: a power input joins the net of its name
fn hidden_net(b: &Board, site: &Site) -> Option<NetId> {
    let g = site.scene.geometry;
    let pin = &g.symbols[site.pin.symbol].pins[site.pin.pin];
    let touched = g.wires.iter().any(|w| w.segment().contains(pin.at))
        || g.labels.iter().any(|l| l.at == pin.at)
        || g.symbols
            .iter()
            .flat_map(|s| &s.pins)
            .filter(|p| p.at == pin.at)
            .count()
            > 1;
    if touched || pin.etype != EcadPinType::PowerIn {
        return None;
    }
    b.net_by_name(&pin.name)
}

/// The net of a drawn pin, by what it is tied to on its sheet: a label, a power symbol, a pin that is drawn once,
/// a sheet pin
fn site_net(b: &Board, symbols: &Symbols, sites: &Sites, site: &Site) -> Option<NetId> {
    let g = site.scene.geometry;
    if g.symbols[site.pin.symbol].pins[site.pin.pin].hidden {
        return hidden_net(b, site);
    }
    let tie = site
        .scene
        .ties
        .iter()
        .find(|t| t.pins.contains(&site.pin))?;
    let by_label = || {
        tie.labels
            .iter()
            .find_map(|l| label_net(b, site.sheet, g.labels[*l].at, false))
    };
    let by_pin = || {
        tie.pins.iter().find_map(|p| {
            let s = &g.symbols[p.symbol];
            if s.power {
                return label_net(b, site.sheet, s.at, true);
            }
            let part = *symbols.get(&(site.sheet, s.uuid.as_str()))?;
            let number = s.pins[p.pin].number.as_str();
            if sites.get(&(part, number)).is_none_or(|at| at.len() != 1) {
                return None;
            }
            let pin = b.pins_by_number(part, number).next()?;
            b.pin(pin).net
        })
    };
    let by_sheet_pin = || {
        tie.sheet_pins
            .iter()
            .find_map(|p| label_net(b, site.sheet, g.sheets[p.sheet].pins[p.pin].at, false))
    };
    by_label().or_else(by_pin).or_else(by_sheet_pin)
}

/// Every pin number drawn more than once on a part, with the nets it is drawn on. A symbol that joins its repeated
/// pins inside the part (KiCad 10's jumper pins) is left out.
pub(super) fn repeated_pins(cx: &Ctx) -> Vec<RepeatedPin> {
    let b = cx.board();
    let mut symbols: Symbols = BTreeMap::new();
    let mut sites: Sites = BTreeMap::new();
    for part in cx.components() {
        for (placement, u) in b.part(part).units.iter().enumerate() {
            let Some((scene, symbol)) = find(cx.scenes(), b, u) else {
                continue;
            };
            let geometry = scene.geometry;
            symbols.insert((u.sheet, u.uuid.as_str()), part);
            for (pin, drawn) in geometry.symbols[symbol].pins.iter().enumerate() {
                sites
                    .entry((part, drawn.number.as_str()))
                    .or_default()
                    .push(Site {
                        placement,
                        unit: u.unit,
                        sheet: u.sheet,
                        scene,
                        pin: PinRef { symbol, pin },
                    });
            }
        }
    }
    let jumpers = |part: PartId| {
        b.part(part)
            .symbol
            .is_some_and(|s| b.symbols[s.index()].duplicate_pins_are_jumpers)
    };
    sites
        .iter()
        .filter(|((part, number), at)| at.len() > 1 && !number.is_empty() && !jumpers(*part))
        .map(|((part, number), at)| RepeatedPin {
            part: *part,
            number: (*number).to_owned(),
            nets: at
                .iter()
                .filter_map(|s| {
                    let net = site_net(b, &symbols, &sites, s)?;
                    Some(DrawnNet {
                        placement: s.placement,
                        unit: s.unit,
                        net,
                    })
                })
                .collect(),
        })
        .collect()
}

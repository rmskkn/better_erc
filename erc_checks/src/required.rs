//! The parts a datasheet requires at a pin (`Required` entries of the part database), looked up on the board and
//! compared: what `RAIL-10`, `RAIL-16`, `DEC-2`, `DEC-3`, `DEC-5` and `DEC-13` share. [`Owner`] gives every requirement
//! to one of these checks, so that a fault is reported once.

use crate::Ctx;
use crate::component::SAME_REL;
use crate::finding::{Finding, FindingBuilder};
use crate::meta::CheckMeta;
use crate::text::{and_list, designators, pin_list};
use erc_analysis::conduction::{Element, Limits, Mode};
use erc_analysis::feed::LinkKind;
use erc_analysis::graph::{net_degree, net_pins};
use erc_analysis::pins::{PinUse, named_pins};
use erc_analysis::value::format_si;
use erc_model::part_data::{Figure, PartEntry, Required, RequiredKind, RequiredTo};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

/// The check a requirement belongs to
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Owner {
    /// `RAIL-10`: the capacitor between a bootstrap pin and its switching node
    Bootstrap,
    /// `RAIL-16`: any part at a soft-start, compensation or timing pin
    Timing,
    /// `DEC-3`: the capacitor of an MCU's core regulator (VCAP)
    CoreSupply,
    /// `DEC-5`: any other capacitor, except at a supply input, a reference input or a regulator's output
    Filter,
    /// `DEC-2`: the capacitors at a supply input
    Supply,
    /// `DEC-13`: any other resistor
    SetResistor,
}

/// Names of soft-start, compensation and timing pins, for the pins the pin model has no use for
const TIMING_NAMES: &[&str] = &[
    "SS", "CSS", "COMP", "ITH", "RT", "CT", "ROSC", "COSC", "RFREQ", "FSET",
];

/// A requirement of a part's datasheet, at the pins it is for
pub(crate) struct Case<'c> {
    owner: Owner,
    pub part: PartId,
    pub required: &'c Required,
    entry: &'c PartEntry,
    /// The pins the datasheet names; a part at any of them meets the requirement
    pub pins: Vec<PinId>,
    /// The nets of these pins
    pub nets: BTreeSet<NetId>,
}

/// The parts found for a case
pub(crate) struct Fitted {
    pub parts: Vec<PartId>,
    /// Their value together; `None` when one does not read
    pub value: Option<f64>,
}

/// What the board has for a case
pub(crate) enum Found {
    Fitted(Fitted),
    /// The pin is wired to this net, where the part should lead
    Tied(NetId),
    Missing {
        /// Parts of the kind at the pin that lead to another net
        elsewhere: Vec<(PartId, NetId)>,
        /// Nothing but test points is on the pin's net
        open: bool,
    },
    /// Something else on the net may do the part's work, or the symbol lacks the pin the part leads to
    Unclear,
}

/// The lowest and highest value a check accepts
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Accepted {
    pub min: Option<f64>,
    pub max: Option<f64>,
}

impl Accepted {
    fn takes(self, value: f64) -> bool {
        self.min.is_none_or(|min| value >= min * (1.0 - SAME_REL))
            && self.max.is_none_or(|max| value <= max * (1.0 + SAME_REL))
    }
}

/// The requirements of the board's parts that belong to `owner`, one case for each. A core supply has one for each
/// net its pins are on, because every such pin needs the capacitor.
pub(crate) fn cases<'c>(cx: &'c Ctx<'_>, owner: Owner) -> Vec<Case<'c>> {
    let b = cx.board();
    let mut out = Vec::new();
    for (part, entry) in &cx.part_data().entries {
        for required in entry.data.required.iter().filter(|r| !r.optional) {
            let pins = named_pins(cx.view(), *part, &required.pins);
            if pins.is_empty() || owner_of(cx, *part, required, &pins) != Some(owner) {
                continue;
            }
            let groups: Vec<Vec<PinId>> = if owner == Owner::CoreSupply {
                let mut by_net: BTreeMap<Option<NetId>, Vec<PinId>> = BTreeMap::new();
                for pin in pins {
                    by_net.entry(b.pin(pin).net).or_default().push(pin);
                }
                by_net.into_values().collect()
            } else {
                vec![pins]
            };
            out.extend(groups.into_iter().map(|pins| Case {
                owner,
                part: *part,
                required,
                entry,
                nets: pins.iter().filter_map(|p| b.pin(*p).net).collect(),
                pins,
            }));
        }
    }
    out
}

/// The parts fitted where a datasheet says what kind of part the pin takes ([`Required::select`]), with that
/// requirement. The checks of [`Owner`] judge their value, `PAS-1` their kind.
pub(crate) fn selections<'c>(cx: &'c Ctx<'_>) -> Vec<(Case<'c>, Vec<PartId>)> {
    let b = cx.board();
    let mut out = Vec::new();
    for (part, entry) in &cx.part_data().entries {
        for required in entry.data.required.iter().filter(|r| !r.select.is_empty()) {
            let pins = named_pins(cx.view(), *part, &required.pins);
            if pins.is_empty() {
                continue;
            }
            let case = Case {
                owner: owner_of(cx, *part, required, &pins).unwrap_or(Owner::Filter),
                part: *part,
                required,
                entry,
                nets: pins.iter().filter_map(|p| b.pin(*p).net).collect(),
                pins,
            };
            if let Found::Fitted(fitted) = find(cx, &case) {
                out.push((case, fitted.parts));
            }
        }
    }
    out
}

fn owner_of(cx: &Ctx, part: PartId, required: &Required, pins: &[PinId]) -> Option<Owner> {
    let uses: Vec<PinUse> = pins.iter().filter_map(|p| cx.pins().what(*p)).collect();
    let timing = uses
        .iter()
        .any(|u| matches!(u, PinUse::SoftStart | PinUse::Compensation))
        || required.pins.iter().any(|name| is_timing_name(name));
    match required.kind {
        RequiredKind::Tie | RequiredKind::Inductor => None,
        _ if timing => Some(Owner::Timing),
        RequiredKind::Resistor => Some(Owner::SetResistor),
        RequiredKind::Capacitor => capacitor_owner(cx, part, required, &uses),
    }
}

fn capacitor_owner(cx: &Ctx, part: PartId, required: &Required, uses: &[PinUse]) -> Option<Owner> {
    if let RequiredTo::Pin(to) = &required.to {
        let switched = named_pins(cx.view(), part, std::slice::from_ref(to))
            .iter()
            .any(|p| cx.pins().what(*p) == Some(PinUse::SwitchNode));
        if switched || uses.contains(&PinUse::Bootstrap) {
            return Some(Owner::Bootstrap);
        }
    }
    let class = cx.classes().get(part);
    let core = required
        .pins
        .iter()
        .all(|name| name.to_uppercase().starts_with("VCAP"));
    if class.is_programmable() && core {
        return Some(Owner::CoreSupply);
    }
    let elsewhere = uses.iter().any(|u| match u {
        PinUse::Reference => true,
        PinUse::PowerOutput => class.is_regulator(),
        _ => false,
    });
    if elsewhere {
        return None;
    }
    if uses.contains(&PinUse::Supply) {
        return Some(Owner::Supply);
    }
    Some(Owner::Filter)
}

/// `SS`, `RT/SYNC`, `CT1`
fn is_timing_name(name: &str) -> bool {
    name.split('/').any(|function| {
        let word = function
            .trim()
            .trim_end_matches(|c: char| c.is_ascii_digit())
            .to_uppercase();
        TIMING_NAMES.contains(&word.as_str())
    })
}

/// Whether the pin of a case is supplied by something else than its own regulator: another part's output, a converter's
/// inductor, or a supply input of the part on the same net. The datasheet's minimum then applies, not its typical value.
pub(crate) fn supplied(cx: &Ctx, case: &Case) -> bool {
    let b = cx.board();
    joined(cx, case.nets.iter().copied(), false)
        .iter()
        .any(|net| {
            let feeds = cx.feeds();
            let own_supply = |p: PinId| {
                b.pin(p).part == case.part
                    && !case.pins.contains(&p)
                    && cx.pins().what(p) == Some(PinUse::Supply)
            };
            feeds.sources_on(*net).iter().any(|s| s.part != case.part)
                || feeds.links_at(*net).any(|l| l.kind == LinkKind::Inductor)
                || net_pins(b, *net).any(own_supply)
        })
}

/// The lowest capacitance to accept: `share` of the typical value and never less than the minimum; for a pin supplied
/// from outside ([`supplied`]) the minimum alone, when the datasheet gives one
pub(crate) fn least(figure: &Figure, share: f64, supplied: bool) -> Option<f64> {
    let typ = figure.typ.map(|typ| typ * share);
    match figure.min {
        Some(min) if supplied => Some(min),
        Some(min) => Some(typ.map_or(min, |typ| typ.max(min))),
        None => typ,
    }
}

/// The nets joined to `from` without resistance (0 Ω, net ties, closed jumpers); with `through`, also those behind
/// resistors and ferrites, where a rail or a ground is reached but not passed
pub(crate) fn joined(
    cx: &Ctx,
    from: impl IntoIterator<Item = NetId>,
    through: bool,
) -> BTreeSet<NetId> {
    let mut seen: BTreeSet<NetId> = from.into_iter().collect();
    let mut todo: Vec<NetId> = seen.iter().copied().collect();
    while let Some(net) = todo.pop() {
        for edge in cx.conduction().edges_at(net) {
            let passes = match edge.element {
                Element::Short | Element::Resistor(Some(0.0)) => true,
                Element::Resistor(_) | Element::Ferrite => through && !cx.power().is_power_net(net),
                _ => false,
            };
            let far = edge.far(net);
            if passes && seen.insert(far) {
                todo.push(far);
            }
        }
    }
    seen
}

/// Where the required part leads
enum Goal {
    Ground,
    Supply,
    Pins(BTreeSet<NetId>),
}

impl Goal {
    /// `None` when the symbol has no such pin
    fn of(cx: &Ctx, case: &Case) -> Option<Goal> {
        Some(match &case.required.to {
            RequiredTo::Ground => Goal::Ground,
            RequiredTo::Supply => Goal::Supply,
            RequiredTo::Pin(name) => {
                let pins = named_pins(cx.view(), case.part, std::slice::from_ref(name));
                if pins.is_empty() {
                    return None;
                }
                let nets = pins.iter().filter_map(|p| cx.board().pin(*p).net);
                Goal::Pins(nets.collect())
            }
        })
    }

    fn is(&self, cx: &Ctx, net: NetId) -> bool {
        match self {
            Goal::Ground => cx.power().is_ground(net),
            Goal::Supply => cx.power().is_rail(net),
            Goal::Pins(nets) => nets.contains(&net),
        }
    }
}

/// Looks for the part a case asks for. At a bootstrap, soft-start, compensation or timing pin a resistor or a ferrite
/// in series with a capacitor counts as part of the network.
pub(crate) fn find(cx: &Ctx, case: &Case) -> Found {
    let through = matches!(case.owner, Owner::Bootstrap | Owner::Timing);
    let Some(goal) = Goal::of(cx, case) else {
        return Found::Unclear;
    };
    let own = joined(cx, case.nets.iter().copied(), false);
    if let Some(net) = own.iter().find(|n| goal.is(cx, **n)) {
        return Found::Tied(*net);
    }
    let mut near = joined(cx, case.nets.iter().copied(), through);
    near.retain(|n| own.contains(n) || !cx.power().is_power_net(*n));

    let capacitor = case.required.kind == RequiredKind::Capacitor;
    let mut fitted: BTreeMap<PartId, Option<f64>> = BTreeMap::new();
    let mut elsewhere: Vec<(PartId, NetId)> = Vec::new();
    let nets = if capacitor { &near } else { &own };
    for net in nets {
        for edge in cx.conduction().edges_at(*net) {
            let value = match edge.element {
                Element::Capacitor(farads) if capacitor => farads,
                Element::Resistor(ohms) if !capacitor && ohms != Some(0.0) => ohms,
                _ => continue,
            };
            let far = edge.far(*net);
            if near.contains(&far) {
                continue;
            }
            let ends = joined(cx, [far], through && capacitor);
            if ends.iter().any(|n| goal.is(cx, *n)) {
                fitted.insert(edge.part, value);
            } else if !elsewhere.contains(&(edge.part, far)) {
                elsewhere.push((edge.part, far));
            }
        }
    }
    if !fitted.is_empty() {
        return Found::Fitted(Fitted {
            value: together(cx, &fitted, capacitor),
            parts: fitted.into_keys().collect(),
        });
    }
    if !capacitor && let Some(series) = in_series(cx, &own, &goal) {
        return Found::Fitted(series);
    }
    if unclear(cx, case, &near) {
        return Found::Unclear;
    }
    let open = own.iter().all(|net| {
        net_pins(cx.board(), *net).all(|p| {
            let part = cx.board().pin(p).part;
            case.pins.contains(&p)
                || !cx.fitted(part)
                || cx.classes().get(part) == PartClass::TestPoint
        })
    });
    Found::Missing { elsewhere, open }
}

/// The value of parallel parts: the sum of capacitors, the parallel resistance of resistors. A capacitor array counts
/// as one of its elements, so its value is not known.
fn together(cx: &Ctx, parts: &BTreeMap<PartId, Option<f64>>, capacitors: bool) -> Option<f64> {
    if !capacitors {
        let siemens: Option<f64> = parts.values().map(|ohms| ohms.map(|r| 1.0 / r)).sum();
        return siemens.map(|s| 1.0 / s);
    }
    parts
        .iter()
        .map(|(part, farads)| farads.filter(|_| cx.board().part(*part).pins.len() == 2))
        .sum()
}

/// Resistors in series from a net to the goal (two resistors trimmed to one value). Their sum is known only when
/// nothing else is on the nets between them.
fn in_series(cx: &Ctx, own: &BTreeSet<NetId>, goal: &Goal) -> Option<Fitted> {
    let graph = cx.conduction();
    for net in own {
        for path in graph.reach(cx.power(), *net, Mode::Dc, Limits::default()) {
            let edges: Vec<_> = path.edges.iter().map(|i| &graph.edges[*i]).collect();
            let resistors = edges
                .iter()
                .all(|e| matches!(e.element, Element::Resistor(_) | Element::Short));
            if !goal.is(cx, path.end) || !resistors {
                continue;
            }
            let mut at = *net;
            let mut alone = true;
            for edge in &edges {
                at = edge.far(at);
                alone &= at == path.end || net_degree(cx.board(), at) == 2;
            }
            return Some(Fitted {
                parts: graph.parts(&path).collect(),
                value: path.ohms.filter(|_| alone),
            });
        }
    }
    None
}

/// Whether another part at the pin may do the work of the missing one: a connector (the part is on another board), and,
/// at a timing pin or in place of a resistor, any part that is not passive (a transistor or a converter that sets it)
fn unclear(cx: &Ctx, case: &Case, near: &BTreeSet<NetId>) -> bool {
    let b = cx.board();
    let any_active = case.owner == Owner::Timing || case.required.kind == RequiredKind::Resistor;
    near.iter()
        .flat_map(|net| net_pins(b, *net))
        .map(|p| b.pin(p).part)
        .filter(|p| *p != case.part && cx.fitted(*p))
        .any(|p| {
            let class = cx.classes().get(p);
            let passive = class.is_resistor()
                || class.is_capacitor()
                || matches!(
                    class,
                    PartClass::Inductor
                        | PartClass::FerriteBead
                        | PartClass::NetTie
                        | PartClass::Jumper
                        | PartClass::TestPoint
                );
            class.is_connector() || any_active && !passive
        })
}

fn unit(kind: RequiredKind) -> Unit {
    match kind {
        RequiredKind::Capacitor => Unit::Farad,
        RequiredKind::Inductor => Unit::Henry,
        RequiredKind::Resistor | RequiredKind::Tie => Unit::Ohm,
    }
}

fn kind_name(kind: RequiredKind) -> &'static str {
    match kind {
        RequiredKind::Capacitor => "capacitor",
        RequiredKind::Resistor => "resistor",
        RequiredKind::Inductor => "inductor",
        RequiredKind::Tie => "connection",
    }
}

fn goal_name(to: &RequiredTo) -> &str {
    match to {
        RequiredTo::Ground => "ground",
        RequiredTo::Supply => "a supply",
        RequiredTo::Pin(name) => name,
    }
}

impl Case<'_> {
    /// `U1.24 (RBIAS)`
    pub fn pin_text(&self, cx: &Ctx) -> String {
        pin_list(cx, &self.pins)
    }

    /// `a resistor of 8.06 kΩ to ground`: what the datasheet asks for
    fn asked(&self) -> String {
        let what = kind_name(self.required.kind);
        let to = goal_name(&self.required.to);
        match self.value_text() {
            Some(value) => format!("a {what} of {value} to {to}"),
            None => format!("a {what} to {to}"),
        }
    }

    /// `at least 1 µF`: the value the datasheet asks for
    pub fn value_text(&self) -> Option<String> {
        let figure = self.required.value.as_ref()?;
        let si = |v: f64| format_si(v, unit(self.required.kind));
        Some(match (figure.min, figure.typ, figure.max) {
            (_, Some(typ), _) => si(typ),
            (Some(min), None, Some(max)) => format!("{} to {}", si(min), si(max)),
            (Some(min), None, None) => format!("at least {}", si(min)),
            (None, None, Some(max)) => format!("at most {}", si(max)),
            (None, None, None) => return None,
        })
    }

    /// A finding on the pins of the case, with the datasheet's requirement as a fact
    pub fn finding<'x, 'a>(
        &self,
        cx: &'x Ctx<'a>,
        meta: &'static CheckMeta,
    ) -> FindingBuilder<'x, 'a> {
        let doc = self
            .required
            .value
            .as_ref()
            .map_or(&self.required.doc, |figure| &figure.doc);
        cx.finding(meta)
            .pins(self.pins.iter().copied())
            .fact(
                format!("required at {}", self.required.pins.join(", ")),
                format!("{} ({doc})", self.asked()),
                Provenance::PartDb {
                    file: self.entry.file.clone(),
                    entry: self.entry.entry.clone(),
                },
            )
            .input("required", self.asked())
    }

    /// Adds the fitted parts and their value to a finding
    pub fn with_fitted<'x, 'a>(
        &self,
        cx: &Ctx,
        f: FindingBuilder<'x, 'a>,
        fitted: &Fitted,
    ) -> FindingBuilder<'x, 'a> {
        let f = f.parts(fitted.parts.iter().copied());
        let Some(value) = fitted.value else {
            return f;
        };
        let source = match fitted.parts[..] {
            [one] => cx.values().get(one).source.clone(),
            _ => None,
        };
        f.fact(
            designators(cx, fitted.parts.iter().copied()),
            format_si(value, unit(self.required.kind)),
            source.unwrap_or_else(|| Provenance::Derived {
                rule: "the parts at the pin taken together".into(),
            }),
        )
        .input("fitted", value)
    }

    /// The finding on a case whose part is missing or has a value outside `accepted`
    pub fn judge(
        &self,
        cx: &Ctx,
        meta: &'static CheckMeta,
        found: &Found,
        accepted: Accepted,
        fix: &str,
    ) -> Option<Finding> {
        let b = cx.board();
        let pin = self.pin_text(cx);
        let asked = self.asked();
        let what = kind_name(self.required.kind);
        let f = self.finding(cx, meta);
        let f = match found {
            Found::Unclear => return None,
            Found::Fitted(fitted) => {
                let value = fitted.value.filter(|v| !accepted.takes(*v))?;
                let shown = format_si(value, unit(self.required.kind));
                self.with_fitted(cx, f, fitted).message(format!(
                    "{} at {pin}: {shown}; the datasheet asks for {asked}",
                    designators(cx, fitted.parts.iter().copied())
                ))
            }
            Found::Tied(net) => f.net(*net).message(format!(
                "{pin} is wired to {}; the datasheet asks for {asked}",
                b.net(*net).name
            )),
            Found::Missing { open: true, .. } => f.message(format!(
                "{pin} is connected to nothing; the datasheet asks for {asked}"
            )),
            Found::Missing { elsewhere, .. } if elsewhere.is_empty() => f.message(format!(
                "{pin} has no {what} to {}; the datasheet asks for {asked}",
                goal_name(&self.required.to)
            )),
            Found::Missing { elsewhere, .. } => {
                let wrong: Vec<String> = elsewhere
                    .iter()
                    .map(|(part, net)| {
                        format!("{} to {}", b.part(*part).designator, b.net(*net).name)
                    })
                    .collect();
                f.parts(elsewhere.iter().map(|(part, _)| *part))
                    .related_nets(elsewhere.iter().map(|(_, net)| *net))
                    .message(format!(
                        "{pin} has {} and no {what} to {}; the datasheet asks for {asked}",
                        and_list(&wrong),
                        goal_name(&self.required.to)
                    ))
            }
        };
        Some(f.fix(fix).build())
    }
}

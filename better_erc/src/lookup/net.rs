//! The report of one net: its names, its pins, the tree of two-pin passives around it, its divider and the rails of
//! the ICs it joins.

use super::{
    FindingLine, Group, LookupError, LookupOptions, NetPower, Opened, PinEnd, SCHEMA_VERSION,
    Target, is_passive, resolve,
};
use erc_analysis::access::series_neighbours;
use erc_analysis::graph::net_pins;
use erc_analysis::power::logic_driven;
use erc_analysis::pull::{Pull, pulls};
use erc_analysis::supply::part_rails;
use erc_checks::Ctx;
use erc_model::{EcadPinType, LabelKind, NetId, PartClass, PartId, PinId, natural_cmp};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// One net as a person asks about it
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NetReport {
    /// [`SCHEMA_VERSION`]
    pub schema: u32,
    pub board: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    /// The net's full name, `/MCU/USB_VBUS_S`
    pub net: String,
    pub power: NetPower,
    /// The pin the net was asked for by (`U301.55`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named_by: Option<String>,
    /// Its labels, power symbols, hierarchical labels and sheet pins, one entry per text and kind
    pub names: Vec<NetName>,
    /// Every sheet a pin or a label of it is on
    pub sheets: Vec<String>,
    /// Every component pin on it, by [`Group`], reference and pin
    pub pins: Vec<PinEnd>,
    /// How many passives deep [`NetReport::tree`] goes
    pub depth: usize,
    /// The two-pin passives on it and what is behind each
    pub tree: Vec<Branch>,
    /// On a rail or ground: the capacitors from it to another rail or ground, kept out of the tree
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decoupling: Vec<String>,
    /// Its pull-ups and pull-downs together, when it has both
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub divider: Option<Divider>,
    /// The ICs on it and behind its resistors, ferrites, inductors, fuses and links, with the rails they are on
    pub rails: Vec<PartRails>,
    /// Two of [`NetReport::rails`] share no rail: the net joins parts supplied from different rails
    pub cross_rail: bool,
    /// The findings that name it; `None` when the checks did not run
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub findings: Option<Vec<FindingLine>>,
}

/// A name the net is drawn with
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetName {
    pub text: String,
    /// `local`, `global`, `hierarchical`, `sheet_pin`, `power`, `local_power`
    pub kind: String,
    /// The sheets it is drawn on, each with how many times
    pub sheets: Vec<OnSheet>,
}

/// A sheet and how many times a name is drawn on it
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnSheet {
    /// The sheet's path, `/MCU/`
    pub sheet: String,
    pub count: usize,
}

/// A two-pin passive on a net and the net at its other end
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Branch {
    /// `R303`
    pub part: String,
    /// The value as written, `10K`
    pub value: String,
    /// The class with its kind, `resistor`, `Schottky diode`
    pub class: String,
    /// Its pin on the near net
    pub pin: String,
    pub dnp: bool,
    /// What the part is between its two nets, as the analyses see it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<BranchRole>,
    pub far: FarNet,
}

/// What a two-pin passive does to the net it hangs on
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BranchRole {
    /// A resistor to a rail
    PullUp,
    /// A resistor to a ground
    PullDown,
    /// A resistor to a net a controller or a transistor switches high
    SwitchedPullUp,
    /// A resistor, ferrite, net tie or jumper to another signal
    Series,
    /// A capacitor from a rail to a ground
    Decoupling,
    /// A capacitor from a signal to a ground
    Filter,
    /// The upper resistor of a divider: to a rail or to a net a part drives
    DividerTop,
    /// The lower resistor of a divider, to a ground
    DividerBottom,
}

impl BranchRole {
    /// `pull-up`, `series`
    pub fn name(self) -> &'static str {
        match self {
            BranchRole::PullUp => "pull-up",
            BranchRole::PullDown => "pull-down",
            BranchRole::SwitchedPullUp => "switched pull-up",
            BranchRole::Series => "series",
            BranchRole::Decoupling => "decoupling",
            BranchRole::Filter => "filter",
            BranchRole::DividerTop => "divider top",
            BranchRole::DividerBottom => "divider bottom",
        }
    }
}

/// The net at the far end of a branch
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FarNet {
    /// Its full name; `None` when the far pin is on no net
    pub net: Option<String>,
    pub power: NetPower,
    /// Already shown nearer the root: its ends and branches are there
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repeat: bool,
    /// The pins on it other than the branch's own: parts the tree does not follow, and every part at the depth's
    /// end. A rail or ground lists none.
    pub ends: Vec<PinEnd>,
    pub branches: Vec<Branch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub divider: Option<Divider>,
}

/// Pull-ups and pull-downs on one net: what it sits at between them
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Divider {
    /// The pull-ups with their values, `R303 10K`
    pub upper: Vec<String>,
    /// The nets they go to
    pub from: Vec<String>,
    /// The pull-downs with their values
    pub lower: Vec<String>,
    pub to: Vec<String>,
    /// Lower over upper plus lower, the resistors of each side in parallel; `None` when a value does not read
    pub ratio: Option<f64>,
    /// The net's voltage: the ratio of the pull-ups' one rail of known voltage
    pub volts: Option<f64>,
}

/// An IC and the rails it is on
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartRails {
    pub reference: String,
    pub rails: Vec<String>,
    /// The parts between the net and it, nearest first; empty for an IC on the net itself
    pub through: Vec<String>,
}

/// The report of the net `name` names in the design at `path`
pub fn net(path: &Path, name: &str, opts: &LookupOptions) -> Result<NetReport, LookupError> {
    let opened = Opened::open(path)?;
    let Target::Net { board, net, pin } = resolve::net(opened.design(), name)? else {
        unreachable!("resolve::net gives only nets")
    };
    let cx = opened.ctx(board, opts)?;
    let mut report = of(&cx, net, opts.depth);
    report.named_by = pin.map(|p| cx.board().pin_name(p));
    let full = report.net.clone();
    report.findings =
        opened.findings(opts, &report.board, &|s| s.kind == "net" && s.name == full)?;
    Ok(report)
}

/// The report of a net of the board `cx` reads, its tree `depth` passives deep, without findings
pub fn of(cx: &Ctx, net: NetId, depth: usize) -> NetReport {
    let b = cx.board();
    let power = NetPower::of(cx, net);
    let mut pins: Vec<PinEnd> = net_pins(b, net).map(|p| PinEnd::of(cx, p)).collect();
    pins.sort_by(PinEnd::order);
    let mut walk = Walk {
        cx,
        depth,
        seen: BTreeSet::from([net]),
        rails: (!power.is_power()).then(BTreeMap::new),
    };
    walk.rails_of(net, &[], false);
    let (tree, decoupling) = if depth == 0 {
        (Vec::new(), Vec::new())
    } else {
        walk.branches(net, None, 1, &[])
    };
    let rails: Vec<PartRails> = walk.rails.unwrap_or_default().into_values().collect();
    let cross_rail = rails.iter().enumerate().any(|(i, a)| {
        rails[i + 1..].iter().any(|c| {
            !a.rails.is_empty()
                && !c.rails.is_empty()
                && !a.rails.iter().any(|r| c.rails.contains(r))
        })
    });
    NetReport {
        schema: SCHEMA_VERSION,
        board: b.name.clone(),
        variant: cx.view().variant_name().map(str::to_owned),
        net: b.net(net).name.clone(),
        power,
        named_by: None,
        names: names(cx, net),
        sheets: sheets(cx, net),
        pins,
        depth,
        tree,
        decoupling,
        divider: divider(cx, net),
        rails,
        cross_rail,
        findings: None,
    }
}

/// The labels of a net, one entry per text and kind, directive labels left out
fn names(cx: &Ctx, net: NetId) -> Vec<NetName> {
    let b = cx.board();
    let mut by: BTreeMap<(String, LabelKind), BTreeMap<String, usize>> = BTreeMap::new();
    for l in &b.net(net).labels {
        let l = b.label(*l);
        if l.kind == LabelKind::Directive {
            continue;
        }
        *by.entry((l.text.clone(), l.kind))
            .or_default()
            .entry(b.sheet_path(l.sheet))
            .or_default() += 1;
    }
    let mut out: Vec<NetName> = by
        .into_iter()
        .map(|((text, kind), sheets)| NetName {
            text,
            kind: kind.name().to_owned(),
            sheets: sheets
                .into_iter()
                .map(|(sheet, count)| OnSheet { sheet, count })
                .collect(),
        })
        .collect();
    out.sort_by(|x, y| natural_cmp(&x.text, &y.text).then_with(|| x.kind.cmp(&y.kind)));
    out
}

/// The sheets a net's component pins and labels are on, by path
fn sheets(cx: &Ctx, net: NetId) -> Vec<String> {
    let b = cx.board();
    let mut out: BTreeSet<String> = net_pins(b, net)
        .map(|p| b.sheet_path(super::pin_sheet(b, p)))
        .collect();
    out.extend(
        b.net(net)
            .labels
            .iter()
            .map(|l| b.sheet_path(b.label(*l).sheet)),
    );
    let mut out: Vec<String> = out.into_iter().collect();
    out.sort_by(|x, y| natural_cmp(x, y));
    out
}

/// A part the tree passes through: a two-pin passive
fn followed(cx: &Ctx, part: PartId) -> bool {
    is_passive(cx.classes().get(part)) && cx.board().part(part).pins.len() == 2
}

/// A part a DC current passes through, so an IC behind it shares the net's level: anything followed but a
/// capacitor or a diode
fn conducts(cx: &Ctx, part: PartId) -> bool {
    let c = cx.classes().get(part);
    !c.is_capacitor() && !c.is_diode()
}

/// The walk of the tree from the net asked about
struct Walk<'c, 'a> {
    cx: &'c Ctx<'a>,
    depth: usize,
    /// The nets already shown
    seen: BTreeSet<NetId>,
    /// The ICs with their rails, by reference, each at its nearest; `None` from a rail or ground, where they
    /// say nothing
    rails: Option<BTreeMap<String, PartRails>>,
}

impl Walk<'_, '_> {
    /// The branches of the passives on `net` but `from`, at `level` passives from the root, and on a rail or
    /// ground the decoupling capacitors kept out of them
    fn branches(
        &mut self,
        net: NetId,
        from: Option<PartId>,
        level: usize,
        path: &[PartId],
    ) -> (Vec<Branch>, Vec<String>) {
        let cx = self.cx;
        let b = cx.board();
        let here = NetPower::of(cx, net);
        let roles = Roles::of(cx, net);
        let mut parts: Vec<(PartId, PinId)> = Vec::new();
        for pin in net_pins(b, net) {
            let part = b.pin(pin).part;
            if Some(part) != from && followed(cx, part) && !parts.iter().any(|(p, _)| *p == part) {
                parts.push((part, pin));
            }
        }
        parts.sort_by(|x, y| natural_cmp(&b.part(x.0).designator, &b.part(y.0).designator));
        let mut out = Vec::new();
        let mut decoupling = Vec::new();
        for (part, pin) in parts {
            let far_pin = b.part(part).pins.iter().copied().find(|p| *p != pin);
            let far_net = far_pin.and_then(|p| b.pin(p).net);
            let class = cx.classes().get(part);
            // From a rail or ground the part is what it is to the signal behind it.
            let role = match far_net {
                Some(far) if here.is_power() && !NetPower::of(cx, far).is_power() => {
                    Roles::of(cx, far).role(part, class, Some(net))
                }
                _ => roles.role(part, class, far_net),
            };
            let far_power = far_net.map(|n| NetPower::of(cx, n));
            if here.is_power()
                && cx.classes().get(part).is_capacitor()
                && far_power.is_some_and(NetPower::is_power)
            {
                decoupling.push(with_value(cx, part));
                continue;
            }
            let mut through = path.to_vec();
            through.push(part);
            out.push(Branch {
                part: b.part(part).designator.clone(),
                value: cx.view().value_text(part).unwrap_or_default().to_owned(),
                class: cx.classes().get(part).describe(),
                pin: b.pin(pin).number.clone(),
                dnp: !cx.fitted(part),
                role,
                far: self.far(far_net, part, level, &through),
            });
        }
        (out, decoupling)
    }

    /// The net behind `through`, `level` passives from the root
    fn far(
        &mut self,
        net: Option<NetId>,
        through: PartId,
        level: usize,
        path: &[PartId],
    ) -> FarNet {
        let cx = self.cx;
        let b = cx.board();
        let Some(net) = net else {
            return FarNet {
                net: None,
                power: NetPower::Signal,
                repeat: false,
                ends: Vec::new(),
                branches: Vec::new(),
                divider: None,
            };
        };
        let power = NetPower::of(cx, net);
        let repeat = power != NetPower::Ground && !self.seen.insert(net);
        let mut far = FarNet {
            net: Some(b.net(net).name.clone()),
            power,
            repeat,
            ends: Vec::new(),
            branches: Vec::new(),
            divider: None,
        };
        if repeat || power == NetPower::Ground {
            return far;
        }
        let conducting = path.iter().all(|p| conducts(cx, *p));
        if power.is_power() {
            far.ends = net_pins(b, net)
                .filter(|p| on_rail_as_signal(cx, *p))
                .map(|p| PinEnd::of(cx, p))
                .collect();
            far.ends.sort_by(PinEnd::order);
            if conducting {
                self.rails_of(net, path, true);
            }
            return far;
        }
        if conducting {
            self.rails_of(net, path, false);
        }
        let deeper = level < self.depth;
        far.ends = net_pins(b, net)
            .filter(|p| b.pin(*p).part != through)
            .filter(|p| !deeper || !followed(cx, b.pin(*p).part))
            .map(|p| PinEnd::of(cx, p))
            .collect();
        far.ends.sort_by(PinEnd::order);
        if deeper {
            far.branches = self.branches(net, Some(through), level + 1, path).0;
        }
        far.divider = divider(cx, net);
        far
    }

    /// Records the rails of the ICs on `net`, reached through `path`, unless an IC was reached nearer; on a rail
    /// (`rail`) only the ICs with a signal pin on it
    fn rails_of(&mut self, net: NetId, path: &[PartId], rail: bool) {
        let cx = self.cx;
        let b = cx.board();
        let Some(found) = self.rails.as_mut() else {
            return;
        };
        for pin in net_pins(b, net) {
            if rail && !on_rail_as_signal(cx, pin) {
                continue;
            }
            let part = b.pin(pin).part;
            if Group::of(cx.classes().get(part)) != Group::Ic {
                continue;
            }
            let reference = b.part(part).designator.clone();
            if found.contains_key(&reference) {
                continue;
            }
            let mut rails: Vec<String> = part_rails(cx.view(), cx.power(), part)
                .into_iter()
                .map(|n| b.net(n).name.clone())
                .collect();
            rails.sort_by(|x, y| natural_cmp(x, y));
            found.insert(
                reference.clone(),
                PartRails {
                    reference,
                    rails,
                    through: path.iter().map(|p| b.part(*p).designator.clone()).collect(),
                },
            );
        }
    }
}

/// A pin that drives or senses a rail as a signal: of an IC, other part or connector, typed neither power input nor
/// power output. A rail's ends are only these; its loads would bury them.
fn on_rail_as_signal(cx: &Ctx, pin: PinId) -> bool {
    let b = cx.board();
    let p = b.pin(pin);
    let group = Group::of(cx.classes().get(p.part));
    matches!(group, Group::Ic | Group::Other | Group::Connector)
        && !matches!(
            p.etype.get(),
            Some(EcadPinType::PowerIn | EcadPinType::PowerOut)
        )
}

/// `R303 10K`
fn with_value(cx: &Ctx, part: PartId) -> String {
    let d = &cx.board().part(part).designator;
    match cx.view().value_text(part) {
        Some(v) if !v.is_empty() => format!("{d} {v}"),
        _ => d.clone(),
    }
}

/// The roles the analyses give the passives of one net
struct Roles {
    up: BTreeSet<PartId>,
    down: BTreeSet<PartId>,
    switched: BTreeSet<PartId>,
    series: BTreeSet<PartId>,
    /// The net has a pull-up and a pull-down on it: a divider
    divided: bool,
    power: NetPower,
    grounds: BTreeSet<NetId>,
    rails: BTreeSet<NetId>,
}

impl Roles {
    fn of(cx: &Ctx, net: NetId) -> Roles {
        let p = pulls(
            cx.view(),
            cx.classes(),
            cx.values(),
            cx.power(),
            cx.feeds(),
            net,
        );
        let direct = |v: &[Pull]| -> BTreeSet<PartId> {
            v.iter()
                .filter(|p| p.via.is_none())
                .map(|p| p.part)
                .collect()
        };
        let driven: Vec<Pull> = driven_tops(cx, net, &p.down);
        Roles {
            divided: (p.pulled_up() || !driven.is_empty()) && !p.down.is_empty(),
            up: direct(&p.up),
            down: direct(&p.down),
            switched: direct(&p.switched)
                .into_iter()
                .chain(direct(&driven))
                .collect(),
            series: series_neighbours(cx.view(), cx.classes(), cx.power(), net)
                .into_iter()
                .map(|(part, _)| part)
                .collect(),
            power: NetPower::of(cx, net),
            grounds: cx.power().grounds.keys().copied().collect(),
            rails: cx.power().rails.keys().copied().collect(),
        }
    }

    /// The role of a passive of class `class` on the net, its far end on `far`: as the pull and series analyses
    /// see it, else, for a part they skip (not fitted), by what it joins
    fn role(&self, part: PartId, class: PartClass, far: Option<NetId>) -> Option<BranchRole> {
        let far_power = far.map(|n| self.power_of(n));
        let upper = self.up.contains(&part) || self.switched.contains(&part);
        if self.divided && upper {
            Some(BranchRole::DividerTop)
        } else if self.divided && self.down.contains(&part) {
            Some(BranchRole::DividerBottom)
        } else if self.up.contains(&part) {
            Some(BranchRole::PullUp)
        } else if self.down.contains(&part) {
            Some(BranchRole::PullDown)
        } else if self.switched.contains(&part) {
            Some(BranchRole::SwitchedPullUp)
        } else if self.series.contains(&part) {
            Some(BranchRole::Series)
        } else if class.is_resistor() && self.power == NetPower::Signal {
            match far_power {
                Some(NetPower::Rail { .. }) => Some(BranchRole::PullUp),
                Some(NetPower::Ground) => Some(BranchRole::PullDown),
                _ => None,
            }
        } else if class.is_capacitor() && far_power == Some(NetPower::Ground) {
            match self.power {
                NetPower::Rail { .. } => Some(BranchRole::Decoupling),
                NetPower::Signal => Some(BranchRole::Filter),
                NetPower::Ground => None,
            }
        } else {
            None
        }
    }

    fn power_of(&self, net: NetId) -> NetPower {
        if self.grounds.contains(&net) {
            NetPower::Ground
        } else if self.rails.contains(&net) {
            NetPower::Rail { volts: None }
        } else {
            NetPower::Signal
        }
    }
}

/// The tops of a divider that are no pull-ups: with a pull-down of `down` on the net itself, each other fitted two-pin
/// resistor from it to a signal that logic outputs drive ([`logic_driven`]), such as a hub's `USB_VBUS` port power
/// enable
fn driven_tops(cx: &Ctx, net: NetId, down: &[Pull]) -> Vec<Pull> {
    let b = cx.board();
    if down.iter().all(|d| d.via.is_some()) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for pin in net_pins(b, net) {
        let r = b.pin(pin).part;
        if !cx.view().fitted(r)
            || !cx.classes().get(r).is_resistor()
            || b.part(r).pins.len() != 2
            || down.iter().any(|d| d.part == r || d.via == Some(r))
        {
            continue;
        }
        let far = b
            .part(r)
            .pins
            .iter()
            .filter(|p| **p != pin)
            .find_map(|p| b.pin(*p).net);
        let Some(to) = far.filter(|to| *to != net && !NetPower::of(cx, *to).is_power()) else {
            continue;
        };
        let pins: Vec<_> = net_pins(b, to).map(|p| b.pin(p)).collect();
        if logic_driven(&pins, cx.classes()) {
            out.push(Pull {
                part: r,
                to,
                via: None,
            });
        }
    }
    out
}

/// The divider a net sits on: its pull-ups (from rails, switched or driven) and pull-downs, when it has both
fn divider(cx: &Ctx, net: NetId) -> Option<Divider> {
    if NetPower::of(cx, net).is_power() {
        return None;
    }
    let p = pulls(
        cx.view(),
        cx.classes(),
        cx.values(),
        cx.power(),
        cx.feeds(),
        net,
    );
    let driven = driven_tops(cx, net, &p.down);
    let upper: Vec<&Pull> = p.up.iter().chain(&p.switched).chain(&driven).collect();
    if upper.is_empty() || p.down.is_empty() {
        return None;
    }
    let b = cx.board();
    let parallel = |rs: &[&Pull]| -> Option<f64> {
        rs.iter()
            .map(|r| r.ohms(cx.classes(), cx.values()).filter(|v| *v > 0.0))
            .try_fold(0.0, |g, v| v.map(|v| g + 1.0 / v))
            .map(|g| 1.0 / g)
    };
    let lower: Vec<&Pull> = p.down.iter().collect();
    let ratio = parallel(&upper)
        .zip(parallel(&lower))
        .map(|(u, d)| d / (u + d));
    let mut from: Vec<NetId> = upper.iter().map(|r| r.to).collect();
    from.sort();
    from.dedup();
    let rail = match from.as_slice() {
        [one]
            if p.switched.is_empty() && driven.is_empty() && NetPower::of(cx, *one).is_power() =>
        {
            cx.power().volts(*one)
        }
        _ => None,
    };
    let names = |rs: &[&Pull]| -> Vec<String> {
        rs.iter()
            .map(|r| match r.via {
                Some(v) => format!("{} + {}", with_value(cx, v), with_value(cx, r.part)),
                None => with_value(cx, r.part),
            })
            .collect()
    };
    let nets = |ns: &mut Vec<NetId>| -> Vec<String> {
        ns.sort();
        ns.dedup();
        ns.iter().map(|n| b.net(*n).name.clone()).collect()
    };
    Some(Divider {
        upper: names(&upper),
        from: nets(&mut from),
        lower: names(&lower),
        to: nets(&mut lower.iter().map(|r| r.to).collect()),
        ratio,
        volts: rail.zip(ratio).map(|(v, r)| v * r),
    })
}

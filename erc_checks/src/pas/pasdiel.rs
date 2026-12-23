//! What the capacitors of a circuit are made of, order code by order code, and which of them belong to one circuit:
//! shared by the checks on dielectrics (`PAS-6` to `PAS-12`, `CLK-2`)

use crate::Ctx;
use crate::finding::FindingBuilder;
use crate::meta::CheckMeta;
use crate::text::and_list;
use erc_analysis::analog::{AmpUnit, amp_units};
use erc_analysis::conduction::{Edge, Element};
use erc_model::passive::{DielectricClass, PassiveParam, Technology, dielectric_code};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, natural_cmp};
use erc_parts::mpn::mpns;
use std::collections::{BTreeMap, BTreeSet};

/// What one order code of a capacitor is made of
pub(crate) struct Body {
    /// The order code, for a part that names any
    pub code: Option<String>,
    pub technology: Option<Technology>,
    /// F
    pub farads: Option<f64>,
    /// The larger side of its tolerance, percent
    pub tolerance: Option<f64>,
    /// The length of its case, mm, by the EIA code
    pub length: Option<f64>,
    /// Of a series made not to sing
    pub low_acoustic: bool,
    /// The dielectric of a ceramic (`X7R`) and its class
    dielectric: Option<(String, DielectricClass)>,
    source: Provenance,
}

impl Body {
    /// The class of a ceramic whose dielectric is known
    pub fn class(&self) -> Option<DielectricClass> {
        let ceramic = matches!(
            self.technology,
            None | Some(Technology::Mlcc | Technology::CeramicDisc)
        );
        self.dielectric
            .as_ref()
            .filter(|_| ceramic)
            .map(|(_, class)| *class)
    }

    /// A class 2 or 3 ceramic: its capacitance moves with voltage, temperature and age, and it is piezoelectric
    pub fn is_ferroelectric(&self) -> bool {
        self.class().is_some_and(DielectricClass::is_ferroelectric)
    }

    /// `X7R ceramic`, `polyester film`
    pub fn describe(&self) -> String {
        match (&self.dielectric, self.class(), self.technology) {
            (Some((code, _)), Some(_), _) => format!("{code} ceramic"),
            (_, _, Some(technology)) => technology.describe().to_owned(),
            _ => "unknown".to_owned(),
        }
    }
}

/// The order codes of a capacitor and what each is made of; one entry for a part without order codes, none for a
/// part of which nothing is known
pub(crate) fn bodies(cx: &Ctx, part: PartId) -> Vec<Body> {
    let Some(passive) = cx.passive_tech().get(part) else {
        return Vec::new();
    };
    let codes: BTreeMap<&str, &str> = mpns(cx.view(), part).into_iter().collect();
    let [technologies, dielectrics, farads, tolerances, cases, quiet] = [
        PassiveParam::Technology,
        PassiveParam::Dielectric,
        PassiveParam::Capacitance,
        PassiveParam::Tolerance,
        PassiveParam::Case,
        PassiveParam::LowAcoustic,
    ]
    .map(|param| passive.each(param));
    (0..technologies.len())
        .filter_map(|i| {
            let (technology, dielectric) = (technologies[i], dielectrics[i]);
            let farads = farads[i].and_then(|s| s.value().number());
            let source = dielectric.or(technology)?.fact.source.clone();
            let code = passive.mpns.get(i).and_then(|field| {
                let code = codes.get(field.as_str())?;
                Some((*code).to_owned())
            });
            let dielectric = dielectric.and_then(|s| {
                let word = s.value().word()?;
                Some((dielectric_code(word), DielectricClass::of(word)?))
            });
            Some(Body {
                code,
                technology: technology.and_then(|s| s.technology()),
                farads,
                tolerance: tolerances[i].and_then(|s| s.value().band()?.percent(farads)),
                length: cases[i].and_then(|s| case_length(s.value().word()?)),
                low_acoustic: quiet[i].and_then(|s| s.value().flag()) == Some(true),
                dielectric,
                source,
            })
        })
        .collect()
}

/// The length of a case in mm by its EIA code: the first two digits are hundredths of an inch
fn case_length(code: &str) -> Option<f64> {
    if code.len() != 4 {
        return None;
    }
    let hundredths: f64 = code.get(..2)?.parse().ok()?;
    Some(hundredths * 0.254)
}

/// A passive of which at least one order code does not suit its place
pub(crate) struct Unfit {
    pub part: PartId,
    /// What the order codes that do not suit are (`X7R ceramic`)
    pub what: String,
    /// Those order codes, where the part names others that suit or of which nothing is known
    pub codes: Vec<String>,
    pub source: Provenance,
}

/// The capacitor, when `wrong` says so of at least one of its order codes, with what those are made of
pub(crate) fn unfit(cx: &Ctx, part: PartId, wrong: impl Fn(&Body) -> bool) -> Option<Unfit> {
    unfit_as(cx, part, wrong, Body::describe)
}

/// [`unfit`] with other words for what is wrong of an order code
pub(crate) fn unfit_as(
    cx: &Ctx,
    part: PartId,
    wrong: impl Fn(&Body) -> bool,
    describe: impl Fn(&Body) -> String,
) -> Option<Unfit> {
    let bodies = bodies(cx, part);
    let failing: Vec<&Body> = bodies.iter().filter(|b| wrong(b)).collect();
    let first = failing.first()?;
    let mut kinds: Vec<String> = Vec::new();
    for body in &failing {
        let kind = describe(body);
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    let named = mpns(cx.view(), part).len();
    let codes = if failing.len() < named {
        failing.iter().filter_map(|b| b.code.clone()).collect()
    } else {
        Vec::new()
    };
    Some(Unfit {
        part,
        what: kinds.join(" or "),
        codes,
        source: first.source.clone(),
    })
}

/// `C1 and C2 (X7R ceramic)`, `C5 (X7R ceramic as ABC123)`: passives with what they are, in natural order
pub(crate) fn listed(cx: &Ctx, unfit: &[Unfit]) -> String {
    let b = cx.board();
    let mut by_kind: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for u in unfit {
        let kind = if u.codes.is_empty() {
            u.what.clone()
        } else {
            format!("{} as {}", u.what, and_list(&u.codes))
        };
        by_kind
            .entry(kind)
            .or_default()
            .push(&b.part(u.part).designator);
    }
    let mut groups: Vec<(Vec<&str>, String)> = by_kind
        .into_iter()
        .map(|(kind, mut names)| {
            names.sort_by(|a, b| natural_cmp(a, b));
            names.dedup();
            (names, kind)
        })
        .collect();
    groups.sort_by(|(a, _), (b, _)| natural_cmp(a[0], b[0]));
    let groups: Vec<String> = groups
        .into_iter()
        .map(|(names, kind)| format!("{} ({kind})", and_list(&names)))
        .collect();
    and_list(&groups)
}

/// A finding on passives that do not suit their place, with what each is as facts and inputs
pub(crate) fn finding<'c, 'a>(
    cx: &'c Ctx<'a>,
    meta: &'static CheckMeta,
    unfit: &[Unfit],
) -> FindingBuilder<'c, 'a> {
    let b = cx.board();
    unfit.iter().fold(cx.finding(meta), |f, u| {
        let name = &b.part(u.part).designator;
        let codes = u.codes.join(", ");
        f.part(u.part)
            .fact(name.clone(), &u.what, u.source.clone())
            .input(format!("{name}.kind"), format!("{} {codes}", u.what))
    })
}

/// The first of the nets joined to `net` through resistors, capacitors, inductors and beads without passing a rail
/// or a ground: the same for every net of one passive network
pub(crate) fn network(cx: &Ctx, net: NetId) -> NetId {
    let mut seen = BTreeSet::from([net]);
    let mut todo = vec![net];
    while let Some(net) = todo.pop() {
        for edge in cx.conduction().edges_at(net) {
            let passes = matches!(
                edge.element,
                Element::Resistor(_)
                    | Element::Capacitor(_)
                    | Element::Inductor
                    | Element::Ferrite
                    | Element::Short
            );
            let far = edge.far(net);
            if passes && !cx.power().is_power_net(far) && seen.insert(far) {
                todo.push(far);
            }
        }
    }
    seen.first().copied().unwrap_or(net)
}

/// The ends of a capacitor that are no rail and no ground
pub(crate) fn signal_ends(cx: &Ctx, edge: &Edge) -> Vec<NetId> {
    [edge.a, edge.b]
        .into_iter()
        .filter(|n| !cx.power().is_power_net(*n))
        .collect()
}

/// The capacitors of the board as edges between two nets, one for each element of an array
pub(crate) fn capacitors<'c>(cx: &'c Ctx) -> impl Iterator<Item = &'c Edge> {
    cx.conduction()
        .edges
        .iter()
        .filter(|e| matches!(e.element, Element::Capacitor(_)))
}

/// The words of a pin name in upper case without the digits around them: `RT/CT1` gives `RT` and `CT`
pub(crate) fn words(name: &str) -> Vec<String> {
    name.to_uppercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(|w| w.trim_matches(|c: char| c.is_ascii_digit()))
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The first pin of a part with one of `names` among the words of its name
pub(crate) fn pin_named(cx: &Ctx, part: PartId, names: &[&str]) -> Option<PinId> {
    let b = cx.board();
    b.part(part).pins.iter().copied().find(|p| {
        words(&b.pin(*p).name)
            .iter()
            .any(|w| names.contains(&w.as_str()))
    })
}

/// The channels of the board's op-amps
pub(crate) fn op_amps(cx: &Ctx) -> Vec<AmpUnit> {
    cx.view()
        .fitted_components()
        .filter(|p| cx.classes().get(*p) == PartClass::Opamp)
        .flat_map(|p| amp_units(cx.board(), p))
        .collect()
}

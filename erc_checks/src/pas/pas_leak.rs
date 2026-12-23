//! What `PAS-1` to `PAS-4` share: the pins that drive a small current into their own network, the capacitors there, and
//! what these leak at the hottest ambient.

use crate::finding::FindingBuilder;
use crate::losses::{about, datasheet, hottest_ambient};
use crate::required::joined;
use crate::text::designators;
use crate::{CheckMeta, Ctx};
use erc_analysis::calc::leakage::{Leakage, worst};
use erc_analysis::conduction::Element;
use erc_analysis::pins::{PinUse, named_pins};
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

/// The temperature the makers state leakage at, taken where the project states no ambient, °C
const ROOM_CELSIUS: f64 = 25.0;

/// A net with the current that one part or several drive into it (a SET, a soft-start or a timing pin)
pub(super) struct Node<'c> {
    pub pins: Vec<PinId>,
    /// The pin's net and those joined to it without resistance
    pub nets: BTreeSet<NetId>,
    /// The current of each part
    pub currents: BTreeMap<PartId, &'c Figure>,
    /// The voltage a ramp has to reach there
    pub ramp_end: Option<f64>,
}

/// The nodes whose current the part data states, except those tied to ground
pub(super) fn nodes<'c>(cx: &'c Ctx<'_>) -> Vec<Node<'c>> {
    let mut out: Vec<Node> = Vec::new();
    for (part, entry) in &cx.part_data().entries {
        for data in &entry.data.pins {
            let Some(current) = &data.source_current else {
                continue;
            };
            for pin in named_pins(cx.view(), *part, &data.names) {
                let Some(net) = cx.board().pin(pin).net else {
                    continue;
                };
                if let Some(node) = out.iter_mut().find(|n| n.nets.contains(&net)) {
                    node.pins.push(pin);
                    node.currents.insert(*part, current);
                    continue;
                }
                let nets = joined(cx, [net], false);
                if nets.iter().any(|n| cx.power().is_ground(*n)) {
                    continue;
                }
                out.push(Node {
                    pins: vec![pin],
                    nets,
                    currents: BTreeMap::from([(*part, current)]),
                    ramp_end: data.ramp_end,
                });
            }
        }
    }
    out
}

impl Node<'_> {
    /// The typical current of all its parts together, A
    pub fn amps(&self) -> Option<f64> {
        self.currents.values().map(|f| typical(f)).sum()
    }

    /// Whether something else than the parts' own current sets the voltage there: an output, a supply, another board
    pub fn is_driven(&self, cx: &Ctx) -> bool {
        let b = cx.board();
        self.nets.iter().any(|net| {
            !cx.feeds().sources_on(*net).is_empty()
                || b.net(*net).pins.iter().any(|p| {
                    let output = matches!(
                        cx.pins().what(*p),
                        Some(PinUse::AnalogOutput | PinUse::PowerOutput)
                    );
                    !self.pins.contains(p)
                        && cx.fitted(b.pin(*p).part)
                        && (output || cx.classes().get(b.pin(*p).part).is_connector())
                })
        })
    }

    /// The resistance to ground; `None` without one, and where a resistor leads elsewhere or has no value
    pub fn ohms_to_ground(&self, cx: &Ctx) -> Option<f64> {
        let mut siemens = 0.0;
        for net in &self.nets {
            for edge in cx.conduction().edges_at(*net) {
                let far = edge.far(*net);
                let Element::Resistor(ohms) = edge.element else {
                    continue;
                };
                if self.nets.contains(&far) {
                    continue;
                }
                let ohms = ohms.filter(|r| *r > 0.0 && cx.power().is_ground(far))?;
                siemens += 1.0 / ohms;
            }
        }
        (siemens > 0.0).then(|| 1.0 / siemens)
    }

    /// The facts on the current of each part
    pub fn with_currents<'x, 'a>(
        &self,
        cx: &Ctx,
        f: FindingBuilder<'x, 'a>,
    ) -> FindingBuilder<'x, 'a> {
        self.currents.iter().fold(f, |f, (part, figure)| {
            let amps = typical(figure).unwrap_or_default();
            f.fact(
                format!("{} pin current", cx.board().part(*part).designator),
                format_si(amps, Unit::Ampere),
                datasheet(figure),
            )
            .input("pin current", amps)
        })
    }
}

/// The typical value of a figure, else the middle of its range
pub(super) fn typical(figure: &Figure) -> Option<f64> {
    let middle = || figure.min.zip(figure.max).map(|(a, b)| (a + b) / 2.0);
    figure.typ.or_else(middle).or(figure.max).or(figure.min)
}

/// The capacitors from any of `nets` to ground, also through a small network of resistors, with their values
pub(super) fn capacitors(cx: &Ctx, nets: &BTreeSet<NetId>) -> BTreeMap<PartId, Option<f64>> {
    let mut out = BTreeMap::new();
    for net in nets {
        for edge in cx.conduction().edges_at(*net) {
            let Element::Capacitor(farads) = edge.element else {
                continue;
            };
            let ends = joined(cx, [edge.far(*net)], true);
            if ends.iter().any(|n| cx.power().is_ground(*n)) {
                out.insert(edge.part, farads);
            }
        }
    }
    out
}

/// The hottest ambient, °C, and whether the project states it
pub(super) struct Ambient {
    pub celsius: f64,
    source: Provenance,
    stated: bool,
}

impl Ambient {
    pub fn of(cx: &Ctx) -> Ambient {
        match hottest_ambient(cx) {
            Some((celsius, source)) => Ambient {
                celsius: celsius.max(ROOM_CELSIUS),
                source,
                stated: true,
            },
            None => Ambient {
                celsius: ROOM_CELSIUS,
                source: Provenance::Derived {
                    rule: "room temperature, as `intent.ambient` of the project file is not set"
                        .to_owned(),
                },
                stated: false,
            },
        }
    }

    /// `85 °C`, `25 °C and more when hot`
    fn text(&self) -> String {
        let more = if self.stated {
            ""
        } else {
            ", and more when hot"
        };
        format!("{} °C{more}", self.celsius)
    }
}

/// What the capacitors of a node leak together
pub(super) struct Leaking {
    /// The leakage of each, of the order code that leaks the most
    each: BTreeMap<PartId, Leakage>,
    pub amps: f64,
    volts: f64,
    ambient: Ambient,
}

impl Leaking {
    /// `None` when no maker's figure is known for any of them
    pub fn of(cx: &Ctx, capacitors: &BTreeMap<PartId, Option<f64>>, volts: f64) -> Option<Leaking> {
        let ambient = Ambient::of(cx);
        let each: BTreeMap<PartId, Leakage> = capacitors
            .iter()
            .filter_map(|(part, farads)| {
                let passive = cx.passive_tech().get(*part)?;
                Some((*part, worst(passive, *farads, volts, ambient.celsius)?))
            })
            .collect();
        (!each.is_empty()).then(|| Leaking {
            amps: each.values().map(|l| l.amps).sum(),
            each,
            volts,
            ambient,
        })
    }

    /// `C1 at U1.7 (SET) may leak 3 µA at 3.3 V and 85 °C`
    pub fn text(&self, cx: &Ctx, at: &str) -> String {
        format!(
            "{} at {at} may leak {} at {} and {}",
            designators(cx, self.each.keys().copied()),
            about(self.amps, Unit::Ampere),
            about(self.volts, Unit::Volt),
            self.ambient.text(),
        )
    }

    /// The capacitors as subjects, with the leakage of each and the ambient as facts
    pub fn finding<'x, 'a>(
        &self,
        cx: &'x Ctx<'a>,
        meta: &'static CheckMeta,
    ) -> FindingBuilder<'x, 'a> {
        let b = cx.board();
        let f = self
            .each
            .iter()
            .fold(cx.finding(meta), |f, (part, leakage)| {
                let who = &b.part(*part).designator;
                let code = leakage
                    .mpn
                    .as_ref()
                    .map_or_else(String::new, |mpn| format!(" ({mpn})"));
                f.part(*part)
                    .fact(
                        format!("{who} leakage{code}"),
                        format!("{}, {}", about(leakage.amps, Unit::Ampere), leakage.how),
                        leakage.source.clone(),
                    )
                    .input(format!("{who}.leakage"), about(leakage.amps, Unit::Ampere))
            });
        f.fact(
            "hottest ambient",
            format!("{} °C", self.ambient.celsius),
            self.ambient.source.clone(),
        )
    }
}

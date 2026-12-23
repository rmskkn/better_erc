//! Capacitance under DC bias: what a capacitor keeps of its nominal value at the voltage it works at.
//!
//! A ferroelectric ceramic (class 2 and 3) loses capacitance with the voltage across it, and how much differs from
//! part to part: case, thickness and maker count as much as the dielectric. So the only source is the curve of the
//! order code itself, `[part.bias]` of a part file. Without one a ceramic keeps an unknown part, and its nominal
//! value is no more than an upper bound. Class 1 ceramics and every other technology keep their value.

use crate::passive_tech::{Passive, PassiveKind, PassiveTech};
use erc_model::part_data::BiasCurve;
use erc_model::passive::{DielectricClass, PassiveParam, Technology};
use erc_model::{PartId, Provenance, View};
use erc_parts::db::{ProjectParts, entries_of};
use erc_parts::mpn::mpns;
use std::collections::BTreeMap;

/// The fraction of the nominal capacitance left at a voltage of either sign, between the points of the curve in a
/// straight line. Above the last point its value stands: no more than that is left there.
pub fn fraction_left(curve: &BiasCurve, volts: f64) -> Option<f64> {
    let volts = volts.abs();
    let after = curve.left.iter().position(|[v, _]| *v >= volts);
    let Some(after) = after else {
        return curve.left.last().map(|[_, left]| *left);
    };
    let [v1, f1] = curve.left[after];
    let Some([v0, f0]) = after.checked_sub(1).map(|before| curve.left[before]) else {
        return Some(f1);
    };
    Some(f0 + (f1 - f0) * (volts - v0) / (v1 - v0))
}

/// The curve of an order code and where it is from
#[derive(Clone, Debug, PartialEq)]
struct Curve {
    curve: BiasCurve,
    source: Provenance,
}

/// What is left of a capacitor at a voltage, of the order code that keeps the least
#[derive(Clone, Debug, PartialEq)]
pub struct Left {
    /// F: the capacitance left when `exact`, else no more than this
    pub farads: f64,
    /// The nominal value of the same order code, F
    pub nominal: f64,
    /// Every order code has a curve, or loses nothing with bias
    pub exact: bool,
    /// The order code
    pub mpn: Option<String>,
    /// Its curve, for one that was read from a curve: where it is from, and the document
    pub curve: Option<(Provenance, String)>,
}

/// The bias curves of a board's capacitors
pub struct Bias<'a> {
    view: View<'a>,
    tech: &'a PassiveTech,
    curves: BTreeMap<&'a str, Curve>,
}

/// The order codes of a part: its MPN fields, else its Value field
fn numbers(view: View<'_>, part: PartId) -> Vec<&str> {
    let named: Vec<&str> = mpns(view, part).into_iter().map(|(_, mpn)| mpn).collect();
    if named.is_empty() {
        return view
            .value_text(part)
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .into_iter()
            .collect();
    }
    named
}

/// Whether a capacitor of this technology and dielectric keeps its value under bias; `None` when that is not known
fn keeps_value(technology: Option<Technology>, class: Option<DielectricClass>) -> Option<bool> {
    match technology? {
        Technology::Mlcc | Technology::CeramicDisc => class.map(|c| !c.is_ferroelectric()),
        _ => Some(true),
    }
}

impl<'a> Bias<'a> {
    /// Reads the curves of the order codes that the board's capacitors name; `part_files` are the project's own
    pub fn of(view: View<'a>, tech: &'a PassiveTech, part_files: &ProjectParts) -> Bias<'a> {
        let mut codes: Vec<&str> = tech
            .iter()
            .filter(|(_, p)| is_capacitor(p))
            .flat_map(|(part, _)| numbers(view, part))
            .collect();
        codes.sort_unstable();
        codes.dedup();
        let entries = entries_of(part_files, &codes);
        let curves = codes
            .into_iter()
            .zip(entries)
            .filter_map(|(code, entry)| {
                let entry = entry?;
                let curve = Curve {
                    curve: entry.data.bias?,
                    source: Provenance::PartDb {
                        file: entry.file,
                        entry: format!("{} bias", entry.entry),
                    },
                };
                Some((code, curve))
            })
            .collect();
        Bias { view, tech, curves }
    }

    /// What is left of a capacitor at `volts` across it, whichever of its order codes is mounted; `None` for a part
    /// that is no capacitor or has no known value
    pub fn left(&self, part: PartId, volts: f64) -> Option<Left> {
        let passive = self.tech.get(part).filter(|p| is_capacitor(p))?;
        let numbers = numbers(self.view, part);
        let technologies = passive.each(PassiveParam::Technology);
        let dielectrics = passive.each(PassiveParam::Dielectric);
        let mut least: Option<Left> = None;
        let mut exact = true;
        for (i, value) in passive
            .each(PassiveParam::Capacitance)
            .into_iter()
            .enumerate()
        {
            let nominal = value?.value().number()?;
            let mpn = numbers.get(i).copied();
            let curve = mpn.and_then(|n| self.curves.get(n));
            let class = dielectrics
                .get(i)
                .and_then(|s| DielectricClass::of((*s)?.value().word()?));
            let technology = technologies.get(i).and_then(|s| (*s)?.technology());
            let keeps = keeps_value(technology, class) == Some(true);
            exact &= curve.is_some() || keeps;
            let left = Left {
                farads: curve
                    .and_then(|c| fraction_left(&c.curve, volts))
                    .map_or(nominal, |f| nominal * f),
                nominal,
                exact: false,
                mpn: mpn.map(str::to_owned),
                curve: curve.map(|c| (c.source.clone(), c.curve.doc.clone())),
            };
            if least.as_ref().is_none_or(|l| left.farads < l.farads) {
                least = Some(left);
            }
        }
        least.map(|l| Left { exact, ..l })
    }
}

fn is_capacitor(passive: &Passive) -> bool {
    passive.kind == PassiveKind::Capacitor
}

#[cfg(test)]
mod tests {
    use super::*;

    fn curve(left: &[[f64; 2]]) -> BiasCurve {
        BiasCurve {
            left: left.to_vec(),
            doc: "EX p. 2".to_owned(),
        }
    }

    #[test]
    fn between_the_points_and_beyond() {
        let c = curve(&[[0.0, 1.0], [5.0, 0.8], [10.0, 0.4]]);
        let at = |volts| fraction_left(&c, volts).unwrap();
        for (volts, want) in [
            (0.0, 1.0),
            (2.5, 0.9),
            (5.0, 0.8),
            (7.5, 0.6),
            (-7.5, 0.6),
            (10.0, 0.4),
            (25.0, 0.4),
        ] {
            assert!((at(volts) - want).abs() < 1e-9, "{volts} V: {}", at(volts));
        }
        assert_eq!(fraction_left(&curve(&[]), 1.0), None);
    }

    #[test]
    fn which_technologies_keep_their_value() {
        use DielectricClass::{Class1, Class2};
        for (technology, class, want) in [
            (Some(Technology::Mlcc), Some(Class1), Some(true)),
            (Some(Technology::Mlcc), Some(Class2), Some(false)),
            (Some(Technology::Mlcc), None, None),
            (Some(Technology::TaPolymer), None, Some(true)),
            (None, None, None),
        ] {
            assert_eq!(keeps_value(technology, class), want, "{technology:?}");
        }
    }
}

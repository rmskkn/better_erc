//! What a resistor is made of and how good it is, for each of its order codes, and how much of its circuit's error it
//! may make: a share of the error that the part it serves has itself.

use super::pasres_net::{Network, Purpose};
use crate::Ctx;
use crate::losses::datasheet;
use crate::meta::CheckMeta;
use erc_analysis::calc::drift;
use erc_analysis::passive_tech::Stated;
use erc_analysis::pins::named_pins;
use erc_model::part_data::{Figure, RequiredKind};
use erc_model::passive::{PassiveParam, Technology};
use erc_model::{PartId, Provenance};

/// A figure of a resistor and where it is from
pub(super) type Sourced = (f64, Provenance);

/// One order code of a resistor, or the resistor itself when it has none
pub(super) struct Grade {
    /// The order code, for a part that names several
    pub mpn: Option<String>,
    pub technology: Option<(Technology, Provenance)>,
    /// ± %
    pub tolerance: Option<Sourced>,
    /// ± ppm/K
    pub tcr: Option<Sourced>,
    /// The change over the maker's load life test, ± %
    pub life: Option<Sourced>,
}

impl Grade {
    /// `thick film, ±1 %, ±100 ppm/K`, with the order code before it when there are several
    pub fn describe(&self) -> String {
        let mut words = Vec::new();
        if let Some((t, _)) = &self.technology {
            words.push(t.describe().to_owned());
        }
        if let Some((pct, _)) = &self.tolerance {
            words.push(format!("±{pct} %"));
        }
        if let Some((ppm, source)) = &self.tcr {
            let about = if source.is_estimate() { "about " } else { "" };
            words.push(format!("{about}±{ppm} ppm/K"));
        }
        let text = words.join(", ");
        match &self.mpn {
            Some(mpn) => format!("{mpn}: {text}"),
            None => text,
        }
    }
}

/// The grade of each order code of a resistor, in field order. A thick film part whose temperature coefficient no
/// source states gets `thick_film_tcr`, when one is given; empty for a part that is no passive.
pub(super) fn grades(cx: &Ctx, part: PartId, thick_film_tcr: Option<&Sourced>) -> Vec<Grade> {
    let Some(passive) = cx.passive_tech().get(part) else {
        return Vec::new();
    };
    let nominal = cx.values().get(part).value;
    let percent = |s: &Stated| {
        let pct = s.value().band()?.percent(nominal)?;
        Some((pct, s.fact.source.clone()))
    };
    let ppm = |s: &Stated| {
        let band = s.value().band()?;
        Some((band.widest(), s.fact.source.clone()))
    };
    let number = |s: &Stated| Some((s.value().number()?, s.fact.source.clone()));
    let tolerances = passive.each(PassiveParam::Tolerance);
    let coefficients = passive.each(PassiveParam::Tcr);
    let lives = passive.each(PassiveParam::Stability);
    passive
        .each(PassiveParam::Technology)
        .into_iter()
        .enumerate()
        .map(|(i, made_of)| {
            let technology = made_of.and_then(|s| Some((s.technology()?, s.fact.source.clone())));
            let assumed = thick_film_tcr
                .filter(|_| matches!(technology, Some((Technology::ThickFilm, _))))
                .cloned();
            Grade {
                mpn: (passive.mpns.len() > 1)
                    .then(|| cx.view().field(part, passive.mpns.get(i)?))
                    .flatten()
                    .map(str::to_owned),
                technology,
                tolerance: tolerances.get(i).copied().flatten().and_then(percent),
                tcr: coefficients
                    .get(i)
                    .copied()
                    .flatten()
                    .and_then(ppm)
                    .or(assumed),
                life: lives.get(i).copied().flatten().and_then(number),
            }
        })
        .collect()
}

/// The grade with the widest tolerance; `None` when one order code states none
pub(super) fn widest(grades: Vec<Grade>) -> Option<(Grade, f64)> {
    grades
        .into_iter()
        .map(|g| {
            let pct = g.tolerance.as_ref()?.0;
            Some((g, pct))
        })
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

/// What the resistors of a circuit may add to the error of the part they serve
pub(super) struct Budget {
    /// The part's own error, a fraction
    pub own: f64,
    /// The share of it the resistors may add, a fraction
    pub allowed: f64,
    /// What has that error (`reference voltage`)
    pub what: &'static str,
    source: Provenance,
}

impl Budget {
    /// The part's own error for a finding's facts
    pub fn fact(&self) -> (String, String, Provenance) {
        (
            format!("error of the {}", self.what),
            format!("±{} %", percent(self.own)),
            self.source.clone(),
        )
    }
}

/// The budget of a network from the data of the part it serves: a regulator's feedback voltage, or the current a pin
/// drives into the resistor that sets it. `None` for a part whose own error no data states.
pub(super) fn budget(cx: &Ctx, network: &Network, share: f64) -> Option<Budget> {
    let data = &cx.part_data().get(network.reader)?.data;
    let (figure, what): (&Figure, _) = match network.role {
        Purpose::Feedback => (data.figures.get("vfb")?, "feedback voltage"),
        Purpose::Setting => {
            let current = data
                .pins
                .iter()
                .filter(|p| {
                    named_pins(cx.view(), network.reader, &p.names)
                        .iter()
                        .any(|pin| network.pins.contains(pin))
                })
                .find_map(|p| p.source_current.as_ref())?;
            (current, "set current")
        }
        Purpose::Reference | Purpose::AdcInput | Purpose::Shunt | Purpose::Gain => return None,
    };
    let own = drift::own_error(figure)?;
    Some(Budget {
        own,
        allowed: own * share,
        what,
        source: datasheet(figure),
    })
}

/// Whether the datasheet of the served part asks for a kind of resistor at the network's pins
pub(super) fn grade_required(cx: &Ctx, network: &Network) -> bool {
    cx.part_data().get(network.reader).is_some_and(|entry| {
        entry.data.required.iter().any(|r| {
            r.kind == RequiredKind::Resistor
                && !r.select.is_empty()
                && named_pins(cx.view(), network.reader, &r.pins)
                    .iter()
                    .any(|pin| network.pins.contains(pin))
        })
    })
}

/// The ambient temperatures of the board, °C: the project's, else `swing` to both sides of room temperature
pub(super) fn ambient(cx: &Ctx, meta: &CheckMeta, swing: &str) -> ((f64, f64), Provenance) {
    if let Some(range) = cx.config().intent.ambient {
        let source = Provenance::ProjectFile {
            file: cx.config().file.clone().unwrap_or_default(),
            key: "intent.ambient".to_owned(),
        };
        return (range, source);
    }
    let kelvin = cx.param(meta, swing);
    (
        (drift::ROOM - kelvin, drift::ROOM + kelvin),
        crate::losses::assumed(cx, meta, swing),
    )
}

/// A fraction in percent, to two digits (`0.38`)
pub(super) fn percent(fraction: f64) -> String {
    let rounded: f64 = format!("{:.1e}", fraction * 100.0).parse().unwrap_or(0.0);
    rounded.to_string()
}

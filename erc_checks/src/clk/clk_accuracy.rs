//! How far off a crystal or oscillator may be, and how accurate a clock the parts it feeds ask for. What `CLK-19`,
//! `ETH-9` and `RF-6` share: a crystal is held to the tightest demand it misses and reported once, by the check that
//! demand belongs to.

use super::clk_1::{can_pin, is_clock_input, usb_pin};
use super::clk_19;
use super::clk_parts::{Crystal, Stated, crystals, frequency, texts};
use crate::eth::eth_9;
use crate::meta::CheckMeta;
use crate::mux::mux_pins::reached;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Mode;
use erc_analysis::graph::net_pins;
use erc_analysis::interface::is_mdio;
use erc_analysis::pins::PinUse;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

/// Parts per million in one
const PPM: f64 = 1e6;

/// The lowest frequency of a main clock, Hz: below it is a 32 kHz crystal, which no interface runs from
const MAIN_CLOCK_MIN: f64 = 1e6;

/// Most parts between an oscillator and the pin it feeds: series resistors, a coupling capacitor
const CLOCK_PARTS_MAX: usize = 3;

/// The largest error that is a crystal's or resonator's, ppm: a larger number is not a frequency tolerance
const ERROR_MAX: f64 = 1e4;

/// A fraction of the limit that is rounding, not an error above it
const ROUNDING: f64 = 1e-6;

/// Fields that state each part of the error, lower case, letters only
const TOLERANCE_FIELDS: &[&str] = &["tolerance", "ftolerance", "ftol", "frequencytolerance"];
const STABILITY_FIELDS: &[&str] = &["stability", "fstability", "frequencystability"];
const AGEING_FIELDS: &[&str] = &["ageing", "aging"];

/// The parts a clock feeds, with their pins on it
type Loads = BTreeMap<PartId, Vec<PinId>>;

/// The check a demand belongs to
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Owner {
    /// An Ethernet PHY or switch: `ETH-9`
    Phy,
    /// A radio: `RF-6`
    Radio,
    /// Any other: `CLK-19`
    Other,
}

/// How accurate a clock a part asks for
struct Demand {
    owner: Owner,
    part: PartId,
    /// `Ethernet PHY U1`, `USB of U2`
    what: String,
    ppm: f64,
    /// The limit is for the crystal at 25 °C alone, not with drift and ageing
    at_25: bool,
    source: Provenance,
}

/// How far off a crystal or an oscillator may be, as far as it states it, each part in ppm
struct Accuracy {
    tolerance: Option<Stated>,
    stability: Option<Stated>,
    ageing: Option<Stated>,
    /// An oscillator's figures overlap: its stability usually includes the rest
    oscillator: bool,
}

impl Accuracy {
    fn of(cx: &Ctx, part: PartId) -> Accuracy {
        let stated =
            |names, figure| field_ppm(cx, part, names).or_else(|| data_ppm(cx, part, figure));
        let mut accuracy = Accuracy {
            tolerance: stated(TOLERANCE_FIELDS, "frequency_tolerance"),
            stability: stated(STABILITY_FIELDS, "frequency_stability"),
            ageing: stated(AGEING_FIELDS, "frequency_ageing"),
            oscillator: cx.classes().get(part) == PartClass::Oscillator,
        };
        if accuracy.tolerance.is_none() && accuracy.stability.is_none() {
            let text = texts(cx, part)
                .into_iter()
                .map(|(text, source)| (errors(&text), source))
                .find(|(errors, _)| !errors.is_empty());
            if let Some((errors, source)) = text
                && errors.len() <= 2
            {
                let mut each = errors.into_iter().map(|value| Stated {
                    value,
                    source: source.clone(),
                });
                accuracy.tolerance = each.next();
                accuracy.stability = each.next();
            }
        }
        accuracy
    }

    /// The stated parts of the error that count against a limit, with what each is
    fn counted(&self, at_25: bool) -> Vec<(&'static str, &Stated)> {
        let all = [
            ("at 25 °C", &self.tolerance),
            ("over temperature", &self.stability),
            ("ageing", &self.ageing),
        ];
        let stated = all
            .into_iter()
            .filter_map(|(what, stated)| Some((what, stated.as_ref()?)));
        if self.oscillator {
            stated
                .filter(|(what, _)| *what != "ageing")
                .max_by(|a, b| a.1.value.total_cmp(&b.1.value))
                .into_iter()
                .map(|(_, stated)| ("stated", stated))
                .collect()
        } else {
            stated
                .filter(|(what, _)| !at_25 || *what == "at 25 °C")
                .collect()
        }
    }
}

/// The findings of the check that owns `owner`'s demands: the crystals and oscillators whose tightest missed demand
/// is one of them
pub(crate) fn inaccurate(cx: &Ctx, meta: &'static CheckMeta, owner: Owner) -> Vec<Finding> {
    let mut clocks: Vec<(PartId, Loads)> = crystals(cx)
        .iter()
        .map(|crystal| (crystal.part, clocked(cx, crystal)))
        .collect();
    clocks.extend(
        cx.view()
            .fitted_components()
            .filter(|part| cx.classes().get(*part) == PartClass::Oscillator)
            .map(|part| (part, driven(cx, part))),
    );
    clocks
        .iter()
        .filter_map(|(clock, loads)| judge(cx, meta, owner, *clock, loads))
        .collect()
}

fn judge(
    cx: &Ctx,
    meta: &'static CheckMeta,
    owner: Owner,
    clock: PartId,
    loads: &Loads,
) -> Option<Finding> {
    if frequency(cx, clock).is_some_and(|f| f.value < MAIN_CLOCK_MIN) {
        return None;
    }
    let accuracy = Accuracy::of(cx, clock);
    let error = |demand: &Demand| -> f64 {
        accuracy
            .counted(demand.at_25)
            .iter()
            .map(|(_, stated)| stated.value)
            .sum()
    };
    let demand = loads
        .keys()
        .flat_map(|part| demands(cx, *part))
        .filter(|demand| error(demand) > demand.ppm * (1.0 + ROUNDING))
        .min_by(|a, b| a.ppm.total_cmp(&b.ppm))
        .filter(|demand| demand.owner == owner)?;
    let off = error(&demand);
    let counted = accuracy.counted(demand.at_25);
    let name = &cx.board().part(clock).designator;
    let kind = if accuracy.oscillator {
        "oscillator"
    } else {
        "crystal"
    };
    let parts = match &counted[..] {
        [_] if accuracy.oscillator => String::new(),
        [(what, _)] => format!(" {what}"),
        all => {
            let each: Vec<String> = all
                .iter()
                .map(|(what, stated)| format!("{} {what}", shown(stated.value)))
                .collect();
            format!(" ({})", each.join(", "))
        }
    };
    let pins: &[PinId] = loads.get(&demand.part).map_or(&[], Vec::as_slice);
    let mut finding = cx
        .finding(meta)
        .parts([clock, demand.part])
        .related_pins(pins.iter().copied())
        .message(format!(
            "{kind} {name} may be off by {}{parts}, but {} at {} allows {}{}",
            shown(off),
            demand.what,
            pin_list(cx, pins),
            shown(demand.ppm),
            if demand.at_25 {
                " at 25 °C"
            } else {
                " in total"
            }
        ))
        .fact(
            format!("clock error allowed by {}", demand.what),
            shown(demand.ppm),
            demand.source.clone(),
        )
        .input("error", off)
        .input("limit", demand.ppm);
    for (what, stated) in counted {
        finding = finding.fact(
            format!("{name} error, {what}"),
            shown(stated.value),
            stated.source.clone(),
        );
    }
    let fix = match owner {
        Owner::Phy => {
            "a crystal or oscillator whose tolerance, drift and ageing add up to no more than the limit"
        }
        Owner::Radio => "a tighter crystal, or a TCXO where the radio takes one",
        Owner::Other => "a quartz crystal or oscillator inside the limit in place of this one",
    };
    Some(finding.fix(fix).build())
}

/// `±50 ppm`
fn shown(ppm: f64) -> String {
    format!("±{} ppm", (ppm * 100.0).round() / 100.0)
}

/// The parts whose oscillator a crystal belongs to, with their pins on it: those on both of its nets, and those with
/// a crystal pin on one (a series resistor or coil takes the other away)
pub(super) fn clocked(cx: &Ctx, crystal: &Crystal) -> Loads {
    let b = cx.board();
    let mut on: Loads = BTreeMap::new();
    for pin in crystal.nets.iter().flat_map(|net| net_pins(b, *net)) {
        let part = b.pin(pin).part;
        if cx.fitted(part) && is_load(cx, part) {
            on.entry(part).or_default().push(pin);
        }
    }
    on.retain(|_, pins| {
        let nets: BTreeSet<Option<NetId>> = pins.iter().map(|p| b.pin(*p).net).collect();
        nets.len() == 2
            || pins.iter().any(|p| {
                matches!(
                    cx.pins().what(*p),
                    Some(PinUse::CrystalIn | PinUse::CrystalOut)
                )
            })
    });
    on
}

/// The parts whose clock inputs an oscillator drives, with those pins
fn driven(cx: &Ctx, oscillator: PartId) -> Loads {
    let b = cx.board();
    let mut out: Loads = BTreeMap::new();
    for pin in clock_inputs(cx, oscillator) {
        out.entry(b.pin(pin).part).or_default().push(pin);
    }
    out
}

/// The clock inputs of other parts that an oscillator's output reaches directly or through series parts
pub(super) fn clock_inputs(cx: &Ctx, oscillator: PartId) -> BTreeSet<PinId> {
    let b = cx.board();
    b.part(oscillator)
        .pins
        .iter()
        .filter(|pin| cx.pins().what(**pin) == Some(PinUse::ClockOut))
        .filter_map(|pin| b.pin(*pin).net)
        .flat_map(|net| reached(cx, net, Mode::Ac, CLOCK_PARTS_MAX))
        .flat_map(|net| net_pins(b, net))
        .filter(|pin| {
            let part = b.pin(*pin).part;
            cx.fitted(part)
                && is_load(cx, part)
                && (is_clock_input(cx, *pin) || cx.pins().what(*pin) == Some(PinUse::ClockIn))
        })
        .collect()
}

/// Whether a part can run from a crystal or an oscillator: an IC that is none itself
fn is_load(cx: &Ctx, part: PartId) -> bool {
    let class = cx.classes().get(part);
    class.is_ic() && class != PartClass::Oscillator
}

/// What a part asks of its clock: the limits of its datasheet, that of Ethernet for a PHY without one, and those of
/// the USB and CAN an MCU uses
fn demands(cx: &Ctx, part: PartId) -> Vec<Demand> {
    let b = cx.board();
    let name = &b.part(part).designator;
    let programmable = cx.classes().get(part).is_programmable();
    let mut pin_names = b.part(part).pins.iter().map(|p| b.pin(*p).name.as_str());
    let (owner, what) = if !programmable && pin_names.clone().any(is_mdio) {
        (Owner::Phy, format!("Ethernet PHY {name}"))
    } else if pin_names.any(is_antenna) {
        (Owner::Radio, format!("radio {name}"))
    } else {
        (Owner::Other, name.clone())
    };
    let mut out = Vec::new();
    for (figure, at_25) in [("clock_error_max", false), ("clock_tolerance_max", true)] {
        if let Some(stated) = data_ppm(cx, part, figure) {
            out.push(Demand {
                owner,
                part,
                what: what.clone(),
                ppm: stated.value,
                at_25,
                source: stated.source,
            });
        }
    }
    let setting = |owner, what: String, meta, param| Demand {
        owner,
        part,
        what,
        ppm: cx.param(meta, param) * PPM,
        at_25: false,
        source: cx.param_source(meta, param),
    };
    if owner == Owner::Phy && out.is_empty() {
        out.push(setting(Owner::Phy, what, &eth_9::META, eth_9::LIMIT));
    }
    if programmable {
        for (interface, used, param) in [
            ("USB", usb_pin(cx, part), clk_19::USB),
            ("CAN", can_pin(cx, part), clk_19::CAN),
        ] {
            if used.is_some() {
                out.push(setting(
                    Owner::Other,
                    format!("{interface} of {name}"),
                    &clk_19::META,
                    param,
                ));
            }
        }
    }
    out
}

/// Whether a pin name is a radio's antenna port: `ANT`, `ANT1`, `LNA_IN`, `RFIO`, `RFI_P`
fn is_antenna(name: &str) -> bool {
    name.split('/').any(|function| {
        let letters = letters(function);
        letters == "rf"
            || ["ant", "lnain", "rfio", "rfin", "rfout", "rfip", "rfop"]
                .iter()
                .any(|start| letters.starts_with(start))
    })
}

/// The letters of a name, lower case
fn letters(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphabetic)
        .collect::<String>()
        .to_ascii_lowercase()
}

/// The text of the first field of a part whose name is one of `names`, and where it is from
pub(super) fn stated_field(cx: &Ctx, part: PartId, names: &[&str]) -> Option<(String, Provenance)> {
    let fields = &cx.board().part(part).fields;
    fields
        .iter()
        .filter(|f| names.contains(&letters(&f.name).as_str()))
        .find_map(|f| cx.view().field_fact(part, &f.name))
        .map(|fact| (fact.value.clone(), fact.source.clone()))
}

/// The error a field of the part states, ppm
fn field_ppm(cx: &Ctx, part: PartId, names: &[&str]) -> Option<Stated> {
    let (text, source) = stated_field(cx, part, names)?;
    match errors(&text)[..] {
        [value] => Some(Stated { value, source }),
        _ => None,
    }
}

/// The highest value of a figure of the part, and its entry
pub(super) fn data_max(cx: &Ctx, part: PartId, figure: &str) -> Option<Stated> {
    let entry = cx.part_data().get(part)?;
    Some(Stated {
        value: entry.data.figures.get(figure)?.max?,
        source: Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        },
    })
}

/// A figure given as a fraction, in ppm
fn data_ppm(cx: &Ctx, part: PartId, figure: &str) -> Option<Stated> {
    data_max(cx, part, figure).map(|stated| Stated {
        value: stated.value * PPM,
        ..stated
    })
}

/// The frequency errors a text states, in ppm and in its order: `±30ppm`, `0.5 %`. A rate (`ppm/°C`, `ppm/year`) is
/// none.
fn errors(text: &str) -> Vec<f64> {
    let text = text.to_lowercase();
    let mut found: Vec<(usize, f64)> = Vec::new();
    for (unit, scale) in [("ppm", 1.0), ("%", 1e4)] {
        for (at, _) in text.match_indices(unit) {
            let after = &text[at + unit.len()..];
            let rate = after.trim_start();
            if after.starts_with(char::is_alphanumeric)
                || rate.starts_with('/')
                || rate.starts_with("per ")
            {
                continue;
            }
            let before = text[..at].trim_end();
            let head = before.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
            if let Ok(number) = before[head.len()..].parse::<f64>()
                && number > 0.0
                && number * scale <= ERROR_MAX
            {
                found.push((at, number * scale));
            }
        }
    }
    found.sort_by_key(|(at, _)| *at);
    found.into_iter().map(|(_, value)| value).collect()
}

#[cfg(test)]
mod tests {
    use super::{errors, is_antenna};

    #[test]
    fn errors_in_a_text() {
        assert_eq!(errors("25MHz ±30ppm ±50 ppm 18pF"), [30.0, 50.0]);
        assert_eq!(errors("Osc 50MHz 50ppm 3.2x2.5mm"), [50.0]);
        assert_eq!(errors("Ceramic resonator 8MHz 0.5%"), [5000.0]);
        assert_eq!(errors("±20ppm, ageing ±3 ppm/year"), [20.0]);
        assert_eq!(errors("duty cycle 45/55 %"), Vec::<f64>::new());
        assert_eq!(errors("25MHz 18pF"), Vec::<f64>::new());
    }

    #[test]
    fn antenna_pins() {
        for name in ["ANT", "ANT1", "LNA_IN", "RF", "RFI_P", "RFIO"] {
            assert!(is_antenna(name), "{name}");
        }
        for name in ["RFU", "RFB", "PA1", "REFCLK"] {
            assert!(!is_antenna(name), "{name}");
        }
    }
}

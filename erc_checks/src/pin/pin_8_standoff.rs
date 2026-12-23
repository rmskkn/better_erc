//! What `PIN-8` and `SHORT-10` share: the voltage a TVS or zener stays off at, read from its MPN or value, how it
//! sits between a rail and a ground, the voltage range of that rail, and the finding on one that conducts there.
//! `PIN-8` takes the TVSs on a power input ([`inputs`]), `SHORT-10` the TVSs on every other rail and all zeners.

use super::{Way, ports, power_path};
use crate::component::SAME_REL;
use crate::meta::{CheckMeta, Param, Severity};
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::class::{ConnectorKind, DiodeKind};
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

/// The minimum breakdown voltage of a TVS numbered by its standoff voltage
pub(crate) const BREAKDOWN_RATIO: Param = Param {
    name: "breakdown_ratio",
    default: 1.11,
    unit: "",
    doc: "the minimum breakdown voltage of a TVS over its standoff voltage, for an MPN that gives only the standoff",
    choices: &[],
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ClampKind {
    Tvs,
    Zener,
}

/// What a TVS or zener part number says
#[derive(Clone, Copy, Debug, PartialEq)]
struct Decoded {
    kind: ClampKind,
    /// The standoff voltage of a TVS, the nominal voltage of a zener
    volts: f64,
    /// The minimum breakdown voltage, where the number gives it
    breakdown_min: Option<f64>,
    rule: &'static str,
}

/// The voltage a part stays off at and where it is known from
pub(crate) struct Rating {
    pub kind: ClampKind,
    /// The MPN or value it is read from
    pub text: String,
    /// The standoff voltage of a TVS, the nominal voltage of a zener
    pub volts: f64,
    /// The minimum breakdown voltage, where the MPN gives it
    pub breakdown_min: Option<f64>,
    pub source: Provenance,
}

/// TVS series whose number is the standoff voltage (`SMAJ12A`: 12 V), each with the data sheet that says so
const BY_STANDOFF: &[&str] = &[
    "SMAJ",    // Vishay SMAJ5.0A thru SMAJ188CA
    "SMBJ",    // Vishay SMBJ5.0A thru SMBJ188A
    "SMCJ",    // Vishay SMCJ5.0A thru SMCJ188CA
    "SMDJ",    // Littelfuse SMDJ Series
    "SMF",     // Vishay SMF5V0A to SMF58A, onsemi SMF5.0AT1/D
    "SMF4L",   // Littelfuse SZSMF4L Series
    "SM5S",    // Vishay SM5S10A thru SM5S36A
    "SM6S",    // Vishay SM6S10A thru SM6S36A
    "SM8S",    // Vishay SM8S10A thru SM8S43A
    "3.0SMCJ", // Littelfuse 3.0SMCJ Series
    "5.0SMDJ", // Littelfuse 5.0SMDJ Series
    "1SMA",    // onsemi 1SMA5.0AT3/D
    "1SMB",    // onsemi 1SMB5.0AT3/D
    "1SMC",    // onsemi 1SMC5.0AT3/D
];

/// TVS series whose number is the nominal breakdown voltage (`P6KE24A`: 24 V, standoff 20.5 V)
const BY_BREAKDOWN: &[&str] = &[
    "P4KE",   // Vishay P4KE6.8A thru P4KE540A
    "P6KE",   // Vishay P6KE6.8A thru P6KE540A
    "1.5KE",  // Vishay 1.5KE6.8A thru 1.5KE540A
    "P4SMA",  // Vishay P4SMA Series
    "P6SMB",  // Vishay P6SMB Series, Littelfuse P6SMB Series
    "1.5SMC", // Vishay 1.5SMC Series
    "SM6T",   // ST DS0684
    "SM15T",  // ST DS0683
    "TPSMC",  // Littelfuse TPSMC Series
];

/// TVS series whose standoff voltage is written with a `V`, and the types of each that a data sheet was read for
const BY_STANDOFF_V: &[(&str, &[&str])] = &[
    ("PTVS", &["S1UR"]), // Nexperia PTVSxS1UR series
    // Nexperia PESDxS1UB series; PESD5V0S1BA; PESD3V3L1BA-Q to PESD24VL1BA; PESD3V3S2UT to PESD24VS2UT
    ("PESD", &["S1UB", "S1BA", "L1BA", "S2UT"]),
];

/// The minimum breakdown voltage of the 5 V type of every series in [`BY_STANDOFF`] that has one, of `PTVS5V0` and of
/// `PESD5V0S1UB`: well above the usual ratio
const BREAKDOWN_MIN_5V: f64 = 6.4;

/// The minimum breakdown voltage of the 3.3 V types of `PTVS` and `PESD`
const BREAKDOWN_MIN_3V3: f64 = 5.2;

/// Zener series whose voltage follows the series name, with a `V` (`MM3Z5V1`)
const ZENER_V: &[&str] = &[
    "MM3Z", // onsemi MM3Z2V4T1/D
    "MM5Z", // onsemi MM5Z2V4T1/D
    "MMSZ", // onsemi MMSZ2V4T1/D
];

/// Zener series whose voltage follows a tolerance letter (`BZX84C5V6`)
const ZENER_BZ: &[&str] = &[
    "BZX84",  // Nexperia BZX84 series, onsemi BZX84C2V4LT1/D
    "BZX384", // Nexperia BZX384 series
    "BZB84",  // Nexperia BZB84 series
    "BZT52",  // Nexperia BZT52H series, DC Components BZT52C2V4 thru BZT52C51
    "BZV55",  // Nexperia BZV55 series
];

/// The voltages of `1N4728A` to `1N4761A`, in order (Vishay 1N4728A to 1N4761A)
const ZENER_1N47: &[f64] = &[
    3.3, 3.6, 3.9, 4.3, 4.7, 5.1, 5.6, 6.2, 6.8, 7.5, 8.2, 9.1, 10.0, 11.0, 12.0, 13.0, 15.0, 16.0,
    18.0, 20.0, 22.0, 24.0, 27.0, 30.0, 33.0, 36.0, 39.0, 43.0, 47.0, 51.0, 56.0, 62.0, 68.0, 75.0,
];

/// The first number of [`ZENER_1N47`]
const ZENER_1N47_FIRST: usize = 4728;

/// The highest voltage read from a series number: `1SMB5913` counts a type, not volts
const SERIES_VOLTS_MAX: f64 = 600.0;

/// The number at the start of `s` (`5.0`, `5V0`, `12V`, `24`), whether a `V` marks it as volts, and what follows
fn volts_at(s: &str) -> Option<(f64, bool, &str)> {
    let digits = |t: &str| t.bytes().take_while(u8::is_ascii_digit).count();
    let whole = digits(s);
    if whole == 0 {
        return None;
    }
    let (int, rest) = s.split_at(whole);
    let marked = rest.starts_with('V');
    let (frac, rest) = match rest.strip_prefix(['V', '.']) {
        Some(after) if digits(after) > 0 => after.split_at(digits(after)),
        Some(after) if marked => ("0", after),
        _ => ("0", rest),
    };
    let volts: f64 = format!("{int}.{frac}").parse().ok()?;
    (volts > 0.0 && volts <= SERIES_VOLTS_MAX).then_some((volts, marked, rest))
}

/// Whether `rest` ends a TVS number: `A` or `CA`, then nothing, a separator, a reel code or Vishay's code of an
/// automotive type (`SMBJ24AHE3_B/H`, `SMBJ24CAHM3_B/I`). The data sheets list no type without the `A`.
fn ends_tvs(rest: &str) -> bool {
    let Some(rest) = rest.strip_prefix("CA").or_else(|| rest.strip_prefix('A')) else {
        return false;
    };
    rest.chars()
        .next()
        .is_none_or(|c| !c.is_ascii_alphanumeric())
        || rest == "T1G"
        || rest == "T3G"
        || rest.starts_with("HE3")
        || rest.starts_with("HM3")
}

/// The voltage of a [`ZENER_BZ`] number: after its tolerance letter A, B or C, which follows the series digits or a
/// dash (`BZX84C5V6`, `BZT52H-B12`)
fn bz_volts(t: &str) -> Option<f64> {
    let b = t.as_bytes();
    (1..b.len())
        .filter(|i| matches!(b[*i], b'A'..=b'C'))
        .filter(|i| b[*i - 1] == b'-' || b[*i - 1].is_ascii_digit())
        .find_map(|i| volts_at(t.get(i + 1..)?))
        .map(|(v, _, _)| v)
}

/// The ratings a TVS or zener part number gives; `None` for a number of no series read here
fn decode(text: &str) -> Option<Decoded> {
    let t = text.trim().to_ascii_uppercase();
    let after = |series: &[&str]| {
        series
            .iter()
            .filter_map(|p| volts_at(t.strip_prefix(p)?))
            .collect::<Vec<_>>()
    };
    let tvs = |volts, breakdown_min, rule| Decoded {
        kind: ClampKind::Tvs,
        volts,
        breakdown_min,
        rule,
    };
    let zener = |volts| Decoded {
        kind: ClampKind::Zener,
        volts,
        breakdown_min: None,
        rule: "the zener voltage in the part number",
    };
    let standoff = "the standoff voltage in the part number";
    for (v, _, rest) in after(BY_STANDOFF) {
        if ends_tvs(rest) {
            let min = (v == 5.0).then_some(BREAKDOWN_MIN_5V);
            return Some(tvs(v, min, standoff));
        }
    }
    // A `-VR` type is numbered by standoff voltage in the TPSMB-VR data sheet: `TPSMC36CA-VR` is left out
    if t.starts_with("TPSMC") && t.contains('-') {
        return None;
    }
    for (v, _, rest) in after(BY_BREAKDOWN) {
        if ends_tvs(rest) {
            let min = 0.95 * v;
            return Some(tvs(
                0.9 * min,
                Some(min),
                "0.9 × the minimum breakdown voltage, from the nominal one in the part number",
            ));
        }
    }
    for (series, types) in BY_STANDOFF_V {
        let Some((v, true, rest)) = t.strip_prefix(series).and_then(volts_at) else {
            continue;
        };
        if types.iter().any(|x| rest.starts_with(x)) {
            let min = if v == 3.3 {
                Some(BREAKDOWN_MIN_3V3)
            } else if v == 5.0 && (*series == "PTVS" || rest.starts_with("S1UB")) {
                Some(BREAKDOWN_MIN_5V)
            } else {
                None
            };
            return Some(tvs(v, min, standoff));
        }
    }
    for (v, marked, _) in after(ZENER_V) {
        if marked {
            return Some(zener(v));
        }
    }
    if let Some(n) = t.strip_prefix("1N").and_then(|r| r.get(..4)) {
        let i = n.parse::<usize>().ok()?.checked_sub(ZENER_1N47_FIRST)?;
        return ZENER_1N47.get(i).copied().map(zener);
    }
    if ZENER_BZ.iter().any(|p| t.starts_with(p)) {
        return bz_volts(&t).map(zener);
    }
    None
}

/// The rating of a TVS or zener: the lowest its MPNs give, else its Value read as a part number, else as a voltage
/// (`5V6`)
pub(crate) fn rating(cx: &Ctx, p: PartId) -> Option<Rating> {
    let drawn = match cx.classes().get(p) {
        PartClass::Diode { kind: None } => None,
        PartClass::Diode {
            kind: Some(DiodeKind::Tvs { .. }),
        } => Some(ClampKind::Tvs),
        PartClass::Diode {
            kind: Some(DiodeKind::Zener),
        } => Some(ClampKind::Zener),
        _ => return None,
    };
    let of = |text: &str| {
        let d = decode(text)?;
        Some(Rating {
            kind: d.kind,
            text: text.to_owned(),
            volts: d.volts,
            breakdown_min: d.breakdown_min,
            source: Provenance::Derived {
                rule: format!("{text}: {}", d.rule),
            },
        })
    };
    let value = cx.values().get(p);
    erc_parts::mpn::mpns(cx.view(), p)
        .into_iter()
        .filter_map(|(_, mpn)| of(mpn))
        .min_by(|a, b| a.volts.total_cmp(&b.volts))
        .or_else(|| of(&value.text))
        .or_else(|| {
            let volts = value
                .value
                .filter(|v| *v > 0.0 && value.unit == Some(Unit::Volt))?;
            Some(Rating {
                kind: drawn?,
                text: value.text.clone(),
                volts,
                breakdown_min: None,
                source: value.source.clone()?,
            })
        })
}

/// Which way round a part sits between a rail and a ground
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Polarity {
    CathodeOnRail,
    AnodeOnRail,
    /// Bidirectional, or its pins do not say
    Either,
}

/// A part between a rail and a ground
pub(crate) struct Placed {
    pub rail: NetId,
    pub ground: NetId,
    polarity: Polarity,
}

impl Placed {
    /// The highest voltage across the part in its blocking direction, over the rail's range
    pub fn highest(&self, r: &RailRange) -> f64 {
        match self.polarity {
            Polarity::CathodeOnRail => r.max,
            Polarity::AnodeOnRail => -r.min,
            Polarity::Either => r.peak(),
        }
    }
}

/// The rail and ground a part sits between; `None` when its pins are on anything else
pub(crate) fn placed(cx: &Ctx, p: PartId) -> Option<Placed> {
    let b = cx.board();
    let power = cx.power();
    let pins = &b.part(p).pins;
    let nets: BTreeSet<NetId> = pins.iter().filter_map(|pin| b.pin(*pin).net).collect();
    let mut nets = nets.into_iter();
    let (Some(x), Some(y), None) = (nets.next(), nets.next(), nets.next()) else {
        return None;
    };
    let (rail, ground) = if power.is_rail(x) && power.is_ground(y) {
        (x, y)
    } else if power.is_rail(y) && power.is_ground(x) {
        (y, x)
    } else {
        return None;
    };
    let end = |names: &[&str]| {
        pins.iter()
            .map(|pin| b.pin(*pin))
            .find(|pin| names.contains(&pin.name.to_uppercase().as_str()))
            .and_then(|pin| pin.net)
    };
    let polarity = match (end(&["K", "CATHODE"]), end(&["A", "ANODE"])) {
        (Some(k), Some(a)) if k == rail && a == ground => Polarity::CathodeOnRail,
        (Some(k), Some(a)) if k == ground && a == rail => Polarity::AnodeOnRail,
        _ => Polarity::Either,
    };
    Some(Placed {
        rail,
        ground,
        polarity,
    })
}

/// The voltages a rail is at in normal operation
pub(crate) struct RailRange {
    pub min: f64,
    pub max: f64,
    pub source: Provenance,
}

impl RailRange {
    /// The largest magnitude
    pub fn peak(&self) -> f64 {
        self.min.abs().max(self.max.abs())
    }

    /// Whether the project file states it
    pub fn stated(&self) -> bool {
        matches!(self.source, Provenance::ProjectFile { .. })
    }
}

/// The range the project states for a rail, else its one voltage
pub(crate) fn rail_range(cx: &Ctx, net: NetId) -> Option<RailRange> {
    let rail = cx.power().rails.get(&net)?;
    if let Some(r) = &rail.range {
        return Some(RailRange {
            min: r.value.0,
            max: r.value.1,
            source: r.source.clone(),
        });
    }
    let v = rail.voltage.resolve()?;
    Some(RailRange {
        min: v.value,
        max: v.value,
        source: v.source.clone(),
    })
}

/// The nets power comes in on, with what passes it on (fuse, ferrite, diode, FET), and whether a USB connector is
/// among the inputs of each
pub(crate) fn inputs(cx: &Ctx) -> BTreeMap<NetId, bool> {
    let mut out = BTreeMap::new();
    for (port, way) in ports(cx) {
        if way != Way::In {
            continue;
        }
        let usb = matches!(
            cx.classes().get(port.part),
            PartClass::Connector {
                kind: Some(
                    ConnectorKind::UsbA
                        | ConnectorKind::UsbB
                        | ConnectorKind::UsbMicro
                        | ConnectorKind::UsbC
                )
            }
        );
        for net in cx.feeds().reach([port.net], &power_path).into_keys() {
            *out.entry(net).or_insert(false) |= usb;
        }
    }
    out
}

/// The finding on a part that sees more than it stays off at, `None` when it holds. Above the breakdown voltage it
/// has the catalogue's severity; a TVS between its standoff and its minimum breakdown voltage only leaks and is a
/// warning.
pub(crate) fn judge(
    cx: &Ctx,
    meta: &'static CheckMeta,
    p: PartId,
    rating: &Rating,
    placed: &Placed,
    range: &RailRange,
    fix: &str,
) -> Option<Finding> {
    let highest = placed.highest(range);
    if highest <= rating.volts * (1.0 + SAME_REL) {
        return None;
    }
    let b = cx.board();
    let reference = &b.part(p).designator;
    let (rail, ground) = (&b.net(placed.rail).name, &b.net(placed.ground).name);
    let volts = |v: f64| format_si(v, Unit::Volt);
    let head = format!(
        "{reference} ({}) sees up to {} from {rail} to {ground}",
        rating.text,
        volts(highest)
    );
    let named = match rating.kind {
        ClampKind::Tvs => "standoff voltage",
        ClampKind::Zener => "zener voltage",
    };
    let f = cx
        .finding(meta)
        .part(p)
        .net(placed.rail)
        .related_nets([placed.ground])
        .fact(named, volts(rating.volts), rating.source.clone())
        .fact("highest voltage", volts(highest), range.source.clone())
        .input(format!("{reference}.{named}"), rating.volts)
        .input(
            format!("net {rail}"),
            format!("{}..{}", range.min, range.max),
        )
        .fix(fix);
    if rating.kind == ClampKind::Zener {
        return Some(
            f.message(format!(
                "{head}, above its zener voltage of {}: it conducts in normal operation",
                volts(rating.volts)
            ))
            .build(),
        );
    }
    let (breakdown, source) = match rating.breakdown_min {
        Some(v) => (v, rating.source.clone()),
        None => (
            rating.volts * cx.param(meta, BREAKDOWN_RATIO.name),
            cx.param_source(meta, BREAKDOWN_RATIO.name),
        ),
    };
    let f = f
        .fact("minimum breakdown voltage", volts(breakdown), source)
        .input(format!("{reference}.breakdown voltage"), breakdown);
    Some(if highest > breakdown {
        f.message(format!(
            "{head}, above its standoff voltage of {} and its minimum breakdown voltage of {}: it conducts in normal operation",
            volts(rating.volts),
            volts(breakdown)
        ))
        .build()
    } else {
        f.message(format!(
            "{head}, above its standoff voltage of {}: its leakage is not guaranteed there (it may break down from {})",
            volts(rating.volts),
            volts(breakdown)
        ))
        .severity(Severity::Warning)
        .build()
    })
}

#[cfg(test)]
mod tests {
    use super::{ClampKind, decode};

    fn volts(text: &str, kind: ClampKind) -> Option<f64> {
        decode(text).filter(|d| d.kind == kind).map(|d| d.volts)
    }

    #[test]
    fn tvs_numbers() {
        for (text, want) in [
            ("SMAJ5.0A", 5.0),
            ("SMF5V0A", 5.0),
            ("smbj24ca-13-f", 24.0),
            ("SMF4L15A", 15.0),
            ("5.0SMDJ58A", 58.0),
            ("SMF12AT1G", 12.0),
            ("1SMB24AT3G", 24.0),
            ("PTVS12VS1UR", 12.0),
            ("PESD5V0S1BA", 5.0),
            ("SMBJ24AHE3_B/H", 24.0),
            ("SMBJ24CAHM3_B/I", 24.0),
            ("PESD5V2S2UT", 5.2),
        ] {
            assert_eq!(volts(text, ClampKind::Tvs), Some(want), "{text}");
        }
        let d = decode("P6KE24A").unwrap();
        assert!((d.volts - 20.52).abs() < 1e-9, "{d:?}");
        assert!((d.breakdown_min.unwrap() - 22.8).abs() < 1e-9, "{d:?}");
        for (text, want) in [
            ("SMAJ5.0A", Some(6.4)),
            ("SMAJ12A", None),
            ("PTVS5V0S1UR", Some(6.4)),
            ("PTVS3V3S1UR", Some(5.2)),
            ("PESD3V3S2UT", Some(5.2)),
            ("PESD5V0S1BA", None),
            ("PESD5V0S1UB", Some(6.4)),
        ] {
            assert_eq!(decode(text).unwrap().breakdown_min, want, "{text}");
        }
    }

    #[test]
    fn zener_numbers() {
        for (text, want) in [
            ("BZX84C5V6", 5.6),
            ("BZX84-C12", 12.0),
            ("BZT52C5V1-HE3_A3-08", 5.1),
            ("BZB84-C5V6", 5.6),
            ("MM3Z12VT1G", 12.0),
            ("1N4728A", 3.3),
            ("1N4733A", 5.1),
            ("1N4761A", 75.0),
        ] {
            assert_eq!(volts(text, ClampKind::Zener), Some(want), "{text}");
        }
    }

    #[test]
    fn other_numbers_say_nothing() {
        for text in [
            "",
            "D_TVS",
            "1N4148W",
            "1N5819",
            "1N47",
            "PESD1CAN",
            "PESD5V0X1BL",
            "PTVS12VP1UP",
            "SMAJ12",
            "SMF05C",
            "P6SMBJ18A",
            "TPSMB24A",
            "TPSMC36CA-VR",
            "BZG03C15",
            "1N4762A",
            "1SMB5913BT3G",
            "MMSZ5231B",
            "SMAJ",
            "BZX84",
            "B5819W",
        ] {
            assert_eq!(decode(text), None, "{text}");
        }
    }
}

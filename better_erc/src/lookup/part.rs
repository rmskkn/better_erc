//! The report of one part: its fields and each pin with its net and the net's other ends.

use super::{
    FindingLine, Group, LookupError, LookupOptions, NetPower, Opened, SCHEMA_VERSION, Target,
    resolve, unit_letter,
};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_analysis::supply::part_rails;
use erc_checks::Ctx;
use erc_model::{PartId, PinId, natural_cmp};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// One part as a person asks about it
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartReport {
    /// [`SCHEMA_VERSION`]
    pub schema: u32,
    pub board: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    pub reference: String,
    /// The value as written
    pub value: String,
    /// The class with its kind, `MCU`, `ferrite bead`
    pub class: String,
    /// The library symbol, `Device:R`
    pub symbol: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Each MPN field with its value, `Mpn1` = `CR0402-FX-1002GLF`
    pub mpns: Vec<(String, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footprint: Option<String>,
    /// The sheets its units are drawn on
    pub sheets: Vec<String>,
    pub dnp: bool,
    /// The rails it is supplied from
    pub rails: Vec<String>,
    /// The pattern the pins were picked by (`--pins`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    /// Its pins, by number in natural order
    pub pins: Vec<PartPin>,
    /// The findings that name the part or one of its pins; `None` when the checks did not run
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub findings: Option<Vec<FindingLine>>,
}

/// A pin of a part, with where its net goes
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartPin {
    pub pin: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt: Option<String>,
    pub etype: Option<String>,
    /// What the pin is for, as the checks read it from the part data and its name (`supply`, `chip_select`);
    /// `None` when nothing says, or the part is not fitted
    #[serde(default, rename = "use", skip_serializing_if = "Option::is_none")]
    pub pin_use: Option<String>,
    /// Whether a use with a level is active low (`enable`, `reset`, `chip_select`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_low: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The net's full name; `None` for a pin on no net
    pub net: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<NetPower>,
    /// A no-connect flag sits on it
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_connect: bool,
    /// The other component pins on a signal net by [`Group`]: `U2101.12` for an IC, connector or other part,
    /// `R303` for a passive or test point, each once. A rail or ground lists none: `berc net` lists them.
    pub others: Vec<String>,
}

/// The report of the part `reference` names in the design at `path`, only its pins that match the pattern `pins`
/// when given: a glob with `*` and `?`, else a pin number or a part of a name
pub fn part(
    path: &Path,
    reference: &str,
    pins: Option<&str>,
    opts: &LookupOptions,
) -> Result<PartReport, LookupError> {
    let opened = Opened::open(path)?;
    let Target::Part { board, part } = resolve::part(opened.design(), reference)? else {
        unreachable!("resolve::part gives only parts")
    };
    let cx = opened.ctx(board, opts)?;
    let mut report = of(&cx, part, pins);
    let designator = report.reference.clone();
    let pin_prefix = format!("{designator}.");
    report.findings = opened.findings(opts, &report.board, &|s| {
        (s.kind == "part" && s.name == designator)
            || (s.kind == "pin" && s.name.starts_with(&pin_prefix))
    })?;
    Ok(report)
}

/// The report of a part of the board `cx` reads, without findings
pub fn of(cx: &Ctx, part: PartId, pattern: Option<&str>) -> PartReport {
    let b = cx.board();
    let view = cx.view();
    let p = b.part(part);
    let mut sheets: Vec<String> = p.units.iter().map(|u| b.sheet_path(u.sheet)).collect();
    if sheets.is_empty() {
        sheets.push(b.sheet_path(p.sheet));
    }
    sheets.sort_by(|x, y| natural_cmp(x, y));
    sheets.dedup();
    let mut rails: Vec<String> = part_rails(view, cx.power(), part)
        .into_iter()
        .map(|n| b.net(n).name.clone())
        .collect();
    rails.sort_by(|x, y| natural_cmp(x, y));
    let mut pins: Vec<PartPin> = p
        .pins
        .iter()
        .map(|pin| part_pin(cx, *pin))
        .filter(|pin| pattern.is_none_or(|pat| pin_matches(pin, pat)))
        .collect();
    pins.sort_by(|x, y| natural_cmp(&x.pin, &y.pin).then_with(|| x.unit.cmp(&y.unit)));
    let description = view
        .field(part, "Description")
        .filter(|d| !d.is_empty())
        .map(str::to_owned);
    PartReport {
        schema: SCHEMA_VERSION,
        board: b.name.clone(),
        variant: view.variant_name().map(str::to_owned),
        reference: p.designator.clone(),
        value: view.value_text(part).unwrap_or_default().to_owned(),
        class: cx.classes().get(part).describe(),
        symbol: p.lib_id.clone(),
        description,
        mpns: erc_parts::mpn::mpns(view, part)
            .into_iter()
            .map(|(f, v)| (f.to_owned(), v.to_owned()))
            .collect(),
        footprint: view
            .field(part, "Footprint")
            .filter(|f| !f.is_empty())
            .map(str::to_owned),
        sheets,
        dnp: !view.fitted(part),
        rails,
        pattern: pattern.map(str::to_owned),
        pins,
        findings: None,
    }
}

fn part_pin(cx: &Ctx, pin: PinId) -> PartPin {
    let b = cx.board();
    let p = b.pin(pin);
    let power = p.net.map(|n| NetPower::of(cx, n));
    let mut others = Vec::new();
    if let Some(net) = p.net.filter(|_| !power.is_some_and(NetPower::is_power)) {
        let mut ends: Vec<PinId> = net_pins(b, net)
            .filter(|o| b.pin(*o).part != p.part)
            .collect();
        let group = |p: &PinId| Group::of(cx.classes().get(b.pin(*p).part));
        ends.sort_by(|x, y| {
            group(x)
                .cmp(&group(y))
                .then_with(|| natural_cmp(&b.pin_name(*x), &b.pin_name(*y)))
        });
        for o in ends {
            let part = b.pin(o).part;
            let short = match Group::of(cx.classes().get(part)) {
                Group::Passive | Group::TestPoint => b.part(part).designator.clone(),
                Group::Ic | Group::Other | Group::Connector => b.pin_name(o),
            };
            if !others.contains(&short) {
                others.push(short);
            }
        }
    }
    let (pin_use, active_low) = cx.pins().what(pin).map(use_name).unzip();
    PartPin {
        pin: p.number.clone(),
        name: p.name.clone(),
        alt: p.alt.clone(),
        etype: p.etype.get().map(|t| t.name().to_owned()),
        pin_use,
        active_low: active_low.flatten(),
        unit: unit_letter(b, p.part, p.unit),
        net: p.net.map(|n| b.net(n).name.clone()),
        power,
        no_connect: p.no_connect,
        others,
    }
}

/// A pin use as the reports name it, the name of its variant in snake case (`chip_select`), and its active level
/// where it has one
fn use_name(pin_use: PinUse) -> (String, Option<bool>) {
    let (name, active_low) = match serde_json::to_value(pin_use) {
        Ok(serde_json::Value::String(name)) => (name, None),
        Ok(serde_json::Value::Object(variant)) => {
            let (name, fields) = variant
                .into_iter()
                .next()
                .expect("a variant with fields serialises as one entry");
            let active_low = fields
                .get("active_low")
                .and_then(serde_json::Value::as_bool);
            (name, active_low)
        }
        _ => unreachable!("an enum serialises as its variant's name or as one entry"),
    };
    let mut snake = String::with_capacity(name.len() + 4);
    for c in name.chars() {
        if c.is_ascii_uppercase() && !snake.is_empty() {
            snake.push('_');
        }
        snake.push(c.to_ascii_lowercase());
    }
    (snake, active_low)
}

/// Whether a pin matches a `--pins` pattern: with `*` or `?`, a glob on its number, name, alternate or net (whole
/// or its last part); without, its number exactly or a part of its name, alternate or net. Case is ignored.
fn pin_matches(pin: &PartPin, pattern: &str) -> bool {
    let pattern = pattern.to_lowercase();
    let net = pin.net.as_deref().unwrap_or_default();
    let leaf = net.rsplit('/').next().unwrap_or(net);
    let texts = [
        pin.name.as_str(),
        pin.alt.as_deref().unwrap_or_default(),
        net,
        leaf,
    ];
    if pattern.contains(['*', '?']) {
        std::iter::once(pin.pin.as_str())
            .chain(texts)
            .any(|t| !t.is_empty() && glob(&pattern, &t.to_lowercase()))
    } else {
        pin.pin.to_lowercase() == pattern
            || texts
                .iter()
                .any(|t| !t.is_empty() && t.to_lowercase().contains(&pattern))
    }
}

/// Whether `text` matches a glob of `*` (any run) and `?` (one character)
fn glob(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some((pi, ti));
            pi += 1;
        } else if let Some((sp, st)) = star {
            pi = sp + 1;
            ti = st + 1;
            star = Some((sp, st + 1));
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|c| *c == '*')
}

#[cfg(test)]
mod tests {
    use super::{PinUse, glob, use_name};

    #[test]
    fn uses_in_snake_case() {
        assert_eq!(use_name(PinUse::Supply), ("supply".to_owned(), None));
        assert_eq!(
            use_name(PinUse::PowerOutput),
            ("power_output".to_owned(), None)
        );
        assert_eq!(
            use_name(PinUse::ChipSelect { active_low: true }),
            ("chip_select".to_owned(), Some(true))
        );
    }

    #[test]
    fn globs() {
        assert!(glob("pa*", "pa10"));
        assert!(glob("*vbus*", "/mcu/usb_vbus_s"));
        assert!(glob("p?2", "pd2"));
        assert!(!glob("p?2", "pd12"));
        assert!(glob("*", ""));
        assert!(!glob("a*b", "acd"));
    }
}

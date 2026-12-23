//! `CONN-15` Debug header pinout against the standard it claims

use super::{connectors, contacts};
use crate::internals::{Spec, builtin, named};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::access::series_neighbours;
use erc_analysis::connector::is_tag_connect;
use erc_analysis::graph::net_pins;
use erc_analysis::pin_name::{PinFunction, functions};
use erc_model::system::primary_name;
use erc_model::{NetId, NetKind, PartId, PinId, PinRole, Provenance, RoleKind, natural_cmp};

pub struct Conn15;

static META: CheckMeta = CheckMeta {
    id: "CONN-15",
    category: "CONN",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &["LIB-2"],
    params: &[],
};

/// A standard debug connector; its pins are those of the built-in internals `entry`
struct Standard {
    entry: &'static str,
    name: &'static str,
}

static CORTEX_10: Standard = Standard {
    entry: "swd-10",
    name: "ARM Cortex Debug 10-pin",
};

/// The first ten pins are the 10-pin connector's, the rest are trace and are not judged
static CORTEX_20: Standard = Standard {
    entry: "swd-10",
    name: "ARM Cortex Debug+ETM 20-pin",
};

static JTAG_20: Standard = Standard {
    entry: "jtag-20",
    name: "ARM JTAG 20-pin",
};

static TC2030: Standard = Standard {
    entry: "tc2030",
    name: "Tag-Connect TC2030 (SWD)",
};

/// The standards an `Internals` name can claim
static BY_ENTRY: [&Standard; 3] = [&CORTEX_10, &JTAG_20, &TC2030];

/// Words of KiCad's debug connector symbols (`Connector:Conn_ARM_JTAG_SWD_10`)
static BY_SYMBOL: [(&str, &Standard); 3] = [
    ("ARM_JTAG_SWD_10", &CORTEX_10),
    ("ARM_JTAG_SWD_20", &JTAG_20),
    ("ARM_SWD_TagConnect_TC2030", &TC2030),
];

/// Rows, columns and pitch in a footprint name, lower case (`PinHeader_2x05_P1.27mm_Vertical`)
static BY_FOOTPRINT: [(&str, &Standard); 3] = [
    ("2x05_p1.27mm", &CORTEX_10),
    ("2x10_p1.27mm", &CORTEX_20),
    ("2x10_p2.54mm", &JTAG_20),
];

/// A debug line, SWD and JTAG names of one pin taken as one
#[derive(Clone, Copy, PartialEq, Eq)]
enum Line {
    /// SWDIO, TMS
    Data,
    /// SWCLK, TCK
    Clock,
    /// SWO, TDO
    Out,
    Tdi,
    Reset,
    Trst,
}

/// What a header pin's net carries
#[derive(Clone, Copy, PartialEq, Eq)]
enum Carries {
    Supply,
    Ground,
    Line(Line),
    /// A net with a name of its own that states no debug line
    Other,
    Unknown,
}

/// What the standard has on a pin
#[derive(Clone, Copy, PartialEq, Eq)]
enum Expected {
    Supply,
    Ground,
    /// GNDDetect: grounded or open on the target
    GroundDetect,
    Line(Line),
}

/// The debug line a net or pin name states (`JTAG_TMS`, `PA13/SWDIO`, `SWCLK2`)
fn line_of(name: &str) -> Option<Line> {
    let up = name.to_uppercase();
    if up.contains("TRST") {
        return Some(Line::Trst);
    }
    if up.contains("SRST") {
        return Some(Line::Reset);
    }
    if up.contains("SWDCLK") {
        return Some(Line::Clock);
    }
    let read = |text: &str| {
        functions(text).iter().find_map(|f| {
            Some(match f.function {
                PinFunction::Swdio | PinFunction::Tms => Line::Data,
                PinFunction::Swclk | PinFunction::Tck => Line::Clock,
                PinFunction::Swo | PinFunction::Tdo => Line::Out,
                PinFunction::Tdi => Line::Tdi,
                PinFunction::Reset => Line::Reset,
                _ => return None,
            })
        })
    };
    read(&up).or_else(|| read(up.trim_end_matches(|c: char| c.is_ascii_digit())))
}

/// The debug line on a net: by its name or the name of a net one series part away, else by the MCU pin on them. A
/// net named otherwise (`LED1` on `PB3/JTDO`) is a debug line only on the MCU's SWDIO or SWCLK pin.
fn net_line(cx: &Ctx, net: NetId) -> Option<Line> {
    let b = cx.board();
    let mut nets = vec![net];
    nets.extend(
        series_neighbours(cx.view(), cx.classes(), cx.power(), net)
            .into_iter()
            .map(|(_, far)| far),
    );
    let by_name = nets
        .iter()
        .map(|n| b.net(*n))
        .filter(|n| n.kind == NetKind::Named)
        .find_map(|n| line_of(primary_name(&n.name).rsplit('/').next()?));
    if by_name.is_some() {
        return by_name;
    }
    let named = b.net(net).kind == NetKind::Named;
    nets.iter()
        .flat_map(|n| net_pins(b, *n))
        .map(|p| b.pin(p))
        .filter(|p| cx.classes().get(p.part).is_programmable())
        .find_map(|p| line_of(&p.name))
        .filter(|l| !named || matches!(l, Line::Data | Line::Clock))
}

fn carries(cx: &Ctx, net: NetId) -> Carries {
    let power = cx.power();
    if power.is_ground(net) {
        Carries::Ground
    } else if power.is_rail(net) {
        Carries::Supply
    } else if let Some(line) = net_line(cx, net) {
        Carries::Line(line)
    } else if cx.board().net(net).kind == NetKind::Named && !is_unjudged(&cx.board().net(net).name)
    {
        Carries::Other
    } else {
        Carries::Unknown
    }
}

/// Whether a net is named as a line of a debug connector that the standard's check does not judge: those no target
/// needs, and a VTref that is on no rail
fn is_unjudged(net: &str) -> bool {
    let name = primary_name(net).rsplit('/').next().unwrap_or("");
    ["RTCK", "DBGRQ", "DBGACK", "VTREF"].contains(&name.to_uppercase().as_str())
}

/// What the target must have on a pin, `None` for a pin that is not judged (the key, RTCK, DBGRQ)
fn expected(role: &PinRole) -> Option<Expected> {
    match role.kind {
        RoleKind::Ground => Some(Expected::Ground),
        RoleKind::NotConnected => None,
        _ => match role.signal.to_uppercase().as_str() {
            "VTREF" | "VCC" => Some(Expected::Supply),
            "GNDDETECT" => Some(Expected::GroundDetect),
            signal => line_of(signal).map(Expected::Line),
        },
    }
}

/// Whether what a pin carries cannot be what the standard has there. A missing line is `DBG-1`'s and `DBG-17`'s, a
/// VTref that is not on a rail `DBG-19`'s.
fn clashes(expected: Expected, carries: Carries) -> bool {
    match (expected, carries) {
        (Expected::Supply, Carries::Ground | Carries::Line(_))
        | (Expected::Ground, Carries::Supply | Carries::Line(_) | Carries::Other)
        | (Expected::GroundDetect, Carries::Supply)
        | (Expected::Line(_), Carries::Supply | Carries::Ground) => true,
        (Expected::Line(want), Carries::Line(have)) => want != have,
        _ => false,
    }
}

/// The standard a connector claims, and what says so
struct Claim {
    standard: &'static Standard,
    by: String,
}

/// The debug standard a connector claims: by its `Internals`, its symbol, or a footprint of the standard's size that
/// carries SWDIO/TMS and SWCLK/TCK and nothing but debug lines and power. A connector whose internals or pin roles
/// say another pinout claims none.
fn claimed(cx: &Ctx, part: PartId) -> Option<Claim> {
    let b = cx.board();
    let p = b.part(part);
    let host = cx.board_id.index() == 0;
    if host
        && cx
            .config()
            .parts
            .get(&p.designator)
            .is_some_and(|s| !s.pins.is_empty())
    {
        return None;
    }
    if let Some((text, origin)) = named(p, cx.config(), host) {
        let spec = Spec::parse(&text)?;
        let standard = BY_ENTRY.iter().copied().find(|s| s.entry == spec.name)?;
        return Some(Claim {
            standard,
            by: origin,
        });
    }
    let symbol = p.lib_id.rsplit(':').next().unwrap_or("");
    if let Some(&(_, standard)) = BY_SYMBOL.iter().find(|(word, _)| symbol.contains(word)) {
        return Some(Claim {
            standard,
            by: format!("symbol {symbol}"),
        });
    }
    let footprint = cx.view().field(part, "Footprint")?;
    let name = footprint.to_lowercase();
    let standard = if name.contains("tc2030") {
        &TC2030
    } else if is_tag_connect(footprint) {
        return None;
    } else {
        BY_FOOTPRINT
            .iter()
            .find(|(size, _)| name.contains(size))
            .map(|(_, standard)| *standard)?
    };
    let carried: Vec<Carries> = contacts(cx, part)
        .into_iter()
        .map(|(_, net)| carries(cx, net))
        .collect();
    let debug = carried.contains(&Carries::Line(Line::Data))
        && carried.contains(&Carries::Line(Line::Clock))
        && !carried.contains(&Carries::Other);
    debug.then(|| Claim {
        standard,
        by: format!("footprint {footprint}"),
    })
}

/// Whether a connector is wired as the debug standard it claims, as far as its key goes: a supply on the position the
/// standard leaves without a pin (5 V on pin 7 of the 10-pin connector) is the designer's own pinout
pub(super) fn is_standard(cx: &Ctx, part: PartId) -> bool {
    let Some(pinout) = claimed(cx, part).and_then(|c| builtin::get(c.standard.entry)) else {
        return false;
    };
    !contacts(cx, part).into_iter().any(|(pin, net)| {
        cx.power().is_rail(net)
            && pinout
                .pins
                .get(&cx.board().pin(pin).number)
                .is_some_and(|p| p.role.signal == "KEY")
    })
}

impl Check for Conn15 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted connector that claims a debug standard: a pin whose net is a supply, a ground or another debug
    /// line than the standard has there
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for part in connectors(cx) {
            let Some(claim) = claimed(cx, part) else {
                continue;
            };
            let Some(pinout) = builtin::get(claim.standard.entry) else {
                continue;
            };
            let mut wrong: Vec<(PinId, NetId, &str)> = contacts(cx, part)
                .into_iter()
                .filter_map(|(pin, net)| {
                    let role = &pinout.pins.get(&b.pin(pin).number)?.role;
                    clashes(expected(role)?, carries(cx, net)).then_some((
                        pin,
                        net,
                        role.signal.as_str(),
                    ))
                })
                .collect();
            if wrong.is_empty() {
                continue;
            }
            wrong.sort_by(|x, y| natural_cmp(&b.pin(x.0).number, &b.pin(y.0).number));
            let list: Vec<String> = wrong
                .iter()
                .map(|(pin, net, signal)| {
                    format!(
                        "pin {} is {}, not {signal}",
                        b.pin(*pin).number,
                        b.net(*net).name
                    )
                })
                .collect();
            out.push(
                cx.finding(&META)
                    .part(part)
                    .related_pins(wrong.iter().map(|(pin, _, _)| *pin))
                    .related_nets(wrong.iter().map(|(_, net, _)| *net))
                    .message(format!(
                        "debug header {} looks like the {} connector but is wired differently: {}; a standard probe cable connects the wrong lines",
                        b.part(part).designator,
                        claim.standard.name,
                        list.join(", ")
                    ))
                    .fact(
                        "standard",
                        claim.standard.name,
                        Provenance::Derived { rule: claim.by },
                    )
                    .fix("the standard pinout; for a custom one, a connector no standard probe cable fits, and its pin roles under [parts.REF.pins] in the project file")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Conn15));

#[cfg(test)]
mod tests {
    use super::{Line, line_of};

    #[test]
    fn debug_pinouts() {
        // J10 is the standard 20-pin connector with RTCK, DBGRQ and the 5 V supply of pin 19 wired; J11 has the same
        // nets with the data and clock lines swapped
        let found = crate::testing::fingerprints(&super::Conn15, "conn-15_debug_pinouts");
        assert_eq!(
            found,
            [
                "CONN-15:part J11",
                "CONN-15:part J2",
                "CONN-15:part J3",
                "CONN-15:part J4",
                "CONN-15:part J8",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn lines_by_name() {
        for (name, line) in [
            ("SWDIO/TMS", Some(Line::Data)),
            ("SWCLK2", Some(Line::Clock)),
            ("SWDCLK/TCK", Some(Line::Clock)),
            ("TDO/SWO", Some(Line::Out)),
            ("NC/TDI", Some(Line::Tdi)),
            ("nSRST", Some(Line::Reset)),
            ("nRESET", Some(Line::Reset)),
            ("PB4/NJTRST", Some(Line::Trst)),
            ("RTCK", None),
            ("DBGRQ", None),
            ("LED1", None),
        ] {
            assert!(line_of(name) == line, "{name}");
        }
    }
}

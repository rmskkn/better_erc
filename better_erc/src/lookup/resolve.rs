//! A name as a person types it, matched to a net or a part: exact first, then by case, then by a part of the name.
//! The first of these steps that matches anything decides; more than one match there is an error that lists them.

use super::LookupError;
use erc_model::{Board, BoardId, Design, NetId, PartId, PinId, natural_cmp};

/// What a name stands for
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// A net, and the pin it was named by (`U301.55`)
    Net {
        board: BoardId,
        net: NetId,
        pin: Option<PinId>,
    },
    Part {
        board: BoardId,
        part: PartId,
    },
}

/// The last part of a net's full name: `USB_VBUS_S` of `/MCU/USB_VBUS_S`
fn leaf(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

/// How closely a name matches a query, best first; `None`: not at all
fn net_rank(b: &Board, net: NetId, query: &str) -> Option<u8> {
    let n = b.net(net);
    let labels = || n.labels.iter().map(|l| b.label(*l).text.as_str());
    let lower = query.to_lowercase();
    if n.name == query {
        Some(0)
    } else if leaf(&n.name) == query || labels().any(|t| t == query) {
        Some(1)
    } else if leaf(&n.name).to_lowercase() == lower
        || n.name.to_lowercase() == lower
        || labels().any(|t| t.to_lowercase() == lower)
    {
        Some(2)
    } else if n.name.to_lowercase().contains(&lower)
        || labels().any(|t| t.to_lowercase().contains(&lower))
    {
        Some(3)
    } else {
        None
    }
}

/// The net a name stands for on any board of the design: a full net name, a label, the last part of a net's name,
/// or `REF.PIN` (pin number or name); by case and by a part of the name when nothing matches exactly
pub(super) fn net(design: &Design, query: &str) -> Result<Target, LookupError> {
    if let Some(found) = pin(design, query)? {
        return Ok(found);
    }
    let mut ranked: Vec<(u8, BoardId, NetId)> = Vec::new();
    for (bi, b) in design.boards.iter().enumerate() {
        for ni in 0..b.nets.len() {
            let net = NetId::from_index(ni);
            if let Some(r) = net_rank(b, net, query) {
                ranked.push((r, BoardId::from_index(bi), net));
            }
        }
    }
    let Some(best) = ranked.iter().map(|r| r.0).min() else {
        return Err(LookupError::NotFound {
            what: "net",
            query: query.to_owned(),
        });
    };
    let found: Vec<(BoardId, NetId)> = ranked
        .into_iter()
        .filter(|r| r.0 == best)
        .map(|r| (r.1, r.2))
        .collect();
    match found.as_slice() {
        [(board, net)] => Ok(Target::Net {
            board: *board,
            net: *net,
            pin: None,
        }),
        _ => {
            let several = design.boards.len() > 1;
            let mut candidates: Vec<String> = found
                .iter()
                .map(|(bi, n)| {
                    let b = &design.boards[bi.index()];
                    let pins = erc_analysis::graph::net_degree(b, *n);
                    let on = if several {
                        format!(" on {}", b.name)
                    } else {
                        String::new()
                    };
                    format!("{}{on} ({pins} pins)", b.net(*n).name)
                })
                .collect();
            candidates.sort_by(|a, b| natural_cmp(a, b));
            Err(LookupError::Ambiguous {
                query: query.to_owned(),
                candidates,
            })
        }
    }
}

/// `REF.PIN` as a pin's net: `None` when the part before the last `.` is no part's reference, so the whole is
/// tried as a net name
fn pin(design: &Design, query: &str) -> Result<Option<Target>, LookupError> {
    let Some((reference, number)) = query.rsplit_once('.') else {
        return Ok(None);
    };
    let Ok(Target::Part { board, part }) = self::part(design, reference) else {
        return Ok(None);
    };
    let b = &design.boards[board.index()];
    let pins = &b.part(part).pins;
    let by = |f: &dyn Fn(&erc_model::PinInst) -> bool| pins.iter().copied().find(|p| f(b.pin(*p)));
    let lower = number.to_lowercase();
    let found = by(&|p| p.number == number)
        .or_else(|| by(&|p| p.name == number))
        .or_else(|| by(&|p| p.name.to_lowercase() == lower))
        .or_else(|| by(&|p| p.alt.as_ref().is_some_and(|a| a.to_lowercase() == lower)));
    let designator = &b.part(part).designator;
    let Some(pin) = found else {
        let mut all: Vec<String> = pins.iter().map(|p| b.pin(*p).number.clone()).collect();
        all.sort_by(|a, b| natural_cmp(a, b));
        all.dedup();
        return Err(LookupError::NoPin {
            part: designator.clone(),
            pin: number.to_owned(),
            pins: all,
        });
    };
    let Some(net) = b.pin(pin).net else {
        return Err(LookupError::Unconnected {
            pin: b.pin_name(pin),
        });
    };
    Ok(Some(Target::Net {
        board,
        net,
        pin: Some(pin),
    }))
}

/// The part a reference names on any board of the design: exactly, else by case; several are an error, and none
/// lists the references that start with it
pub(super) fn part(design: &Design, query: &str) -> Result<Target, LookupError> {
    let find = |same: &dyn Fn(&str) -> bool| -> Vec<(BoardId, PartId)> {
        design
            .boards
            .iter()
            .enumerate()
            .flat_map(|(bi, b)| {
                b.parts
                    .iter()
                    .enumerate()
                    .filter(move |(pi, p)| {
                        same(&p.designator) && b.is_component(PartId::from_index(*pi))
                    })
                    .map(move |(pi, _)| (BoardId::from_index(bi), PartId::from_index(pi)))
            })
            .collect()
    };
    let mut found = find(&|d| d == query);
    if found.is_empty() {
        found = find(&|d| d.eq_ignore_ascii_case(query));
    }
    match found.as_slice() {
        [(board, part)] => Ok(Target::Part {
            board: *board,
            part: *part,
        }),
        [] => {
            let lower = query.to_lowercase();
            let mut near: Vec<String> = find(&|d| d.to_lowercase().starts_with(&lower))
                .iter()
                .map(|(bi, p)| design.boards[bi.index()].part(*p).designator.clone())
                .collect();
            near.sort_by(|a, b| natural_cmp(a, b));
            if near.is_empty() {
                Err(LookupError::NotFound {
                    what: "part",
                    query: query.to_owned(),
                })
            } else {
                Err(LookupError::Ambiguous {
                    query: query.to_owned(),
                    candidates: near,
                })
            }
        }
        several => Err(LookupError::Ambiguous {
            query: query.to_owned(),
            candidates: several
                .iter()
                .map(|(bi, p)| {
                    let b = &design.boards[bi.index()];
                    format!("{} on {}", b.part(*p).designator, b.name)
                })
                .collect(),
        }),
    }
}

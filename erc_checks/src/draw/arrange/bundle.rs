//! Pass 2: nets that travel together, as buses. Nets that share a name stem or prefix and reach a common pair of
//! blocks are one bus with taps (`SPI_SCK` and `SPI_MOSI` to two sheets, `SPI_MISO` to one of them); the nets left
//! that reach the same set of blocks are a bus by that alone.

use super::{Bundle, Settings, SheetNet};
use std::collections::{BTreeMap, BTreeSet};

/// The sheet's ports as one place of a bundle: a bus to the ports runs to the sheet's edge
const PORTS: usize = usize::MAX;

pub(super) fn bundles(nets: &[SheetNet], s: &Settings) -> Vec<Bundle> {
    let places = |n: &SheetNet| -> BTreeSet<usize> {
        let ports = (n.ports > 0).then_some(PORTS);
        n.blocks.iter().copied().chain(ports).collect()
    };
    let mut left: BTreeSet<usize> = (0..nets.len())
        .filter(|i| nets[*i].joins > 0 && !nets[*i].terminals.is_empty())
        .collect();
    let mut out = Vec::new();
    let mut by_key: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for i in &left {
        if let Some(k) = key(&nets[*i].name) {
            by_key.entry(k).or_default().push(*i);
        }
    }
    for members in by_key.into_values() {
        let mut pool = members;
        while pool.len() >= s.bus_members {
            let Some(taken) = best_pair(&pool, |i| places(&nets[i])) else {
                break;
            };
            if taken.len() < s.bus_members {
                break;
            }
            pool.retain(|i| !taken.contains(i));
            for i in &taken {
                left.remove(i);
            }
            out.push(bundle(nets, taken, &places));
        }
    }
    let mut by_places: BTreeMap<BTreeSet<usize>, Vec<usize>> = BTreeMap::new();
    for i in left {
        by_places.entry(places(&nets[i])).or_default().push(i);
    }
    for members in by_places.into_values() {
        if members.len() >= s.bus_members {
            out.push(bundle(nets, members, &places));
        }
    }
    out.sort_by(|a, b| erc_model::natural_cmp(&a.name, &b.name));
    out
}

/// The members of `pool` that reach the pair of places most of them reach; the lowest pair on a tie
fn best_pair(pool: &[usize], places: impl Fn(usize) -> BTreeSet<usize>) -> Option<Vec<usize>> {
    let mut count: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for i in pool {
        let p: Vec<usize> = places(*i).into_iter().collect();
        for (k, a) in p.iter().enumerate() {
            for b in &p[k + 1..] {
                count.entry((*a, *b)).or_default().push(*i);
            }
        }
    }
    let most = count.values().map(Vec::len).max()?;
    count.into_values().find(|m| m.len() == most)
}

fn bundle(
    nets: &[SheetNet],
    mut members: Vec<usize>,
    places: &impl Fn(&SheetNet) -> BTreeSet<usize>,
) -> Bundle {
    members.sort_by(|a, b| erc_model::natural_cmp(&nets[*a].name, &nets[*b].name));
    let common = members
        .iter()
        .map(|i| places(&nets[*i]))
        .reduce(|a, b| a.intersection(&b).copied().collect())
        .unwrap_or_default();
    let names: Vec<&str> = members.iter().map(|i| nets[*i].name.as_str()).collect();
    Bundle {
        name: bus_name(&names),
        on_bus: members.iter().all(|i| nets[*i].on_bus),
        ports: common.contains(&PORTS),
        blocks: common.into_iter().filter(|p| *p != PORTS).collect(),
        nets: members,
    }
}

/// What a net's name groups by: the part before its first `_` (`SPI` of `SPI_SCK`), else its stem without the
/// index (`XS` of `XS0`); `None` for a name with neither
fn key(name: &str) -> Option<String> {
    let plain = plain(name);
    if let Some((head, _)) = plain.split_once('_')
        && !head.is_empty()
    {
        return Some(head.to_owned());
    }
    let (stem, index) = split_index(&plain);
    (index.is_some() && !stem.is_empty()).then(|| stem.to_owned())
}

/// A name without KiCad's text markup: `~{XE0}` is `XE0`
fn plain(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        if matches!(c, '~' | '_' | '^') && chars.peek() == Some(&'{') {
            chars.next();
            continue;
        }
        if c == '}' {
            continue;
        }
        out.push(c);
    }
    out
}

/// A name's stem and its trailing index: `XS3` is `XS` and 3
fn split_index(name: &str) -> (&str, Option<u32>) {
    let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let index = name[stem.len()..].parse().ok();
    (stem, index)
}

/// The bus that carries these nets, as KiCad names it: a vector `XS[0..3]` for one run of indices, else a group
/// `{SPI_MISO SPI_MOSI SPI_SCK}` with runs of indices as vectors in it
pub(super) fn bus_name(names: &[&str]) -> String {
    let mut runs: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    let mut words: Vec<String> = Vec::new();
    for n in names {
        match split_index(n) {
            (stem, Some(i)) if !stem.is_empty() && !n.contains('{') => {
                runs.entry(stem).or_default().push(i);
            }
            _ => words.push((*n).to_owned()),
        }
    }
    for (stem, mut idx) in runs {
        idx.sort_unstable();
        idx.dedup();
        let mut start = 0;
        for k in 1..=idx.len() {
            if k < idx.len() && idx[k] == idx[k - 1] + 1 {
                continue;
            }
            let (a, b) = (idx[start], idx[k - 1]);
            words.push(if a == b {
                format!("{stem}{a}")
            } else {
                format!("{stem}[{a}..{b}]")
            });
            start = k;
        }
    }
    // A run sorts by its first member: `B_A[2..3]` before `B_A5`
    let first = |w: &str| match w.split_once('[') {
        Some((stem, rest)) if rest.contains("..") => {
            format!("{stem}{}", rest.split("..").next().unwrap_or(""))
        }
        _ => w.to_owned(),
    };
    words.sort_by(|a, b| erc_model::natural_cmp(&first(a), &first(b)));
    match words.as_slice() {
        [one] if one.contains('[') => one.clone(),
        _ => format!("{{{}}}", words.join(" ")),
    }
}

/// The nets a bus label or a bus sheet pin carries: `D[0..7]` is `D0` to `D7`, `{SDA SCL}` and `I2C{SDA SCL}` are
/// `SDA` and `SCL` (and `I2C.SDA`, `I2C.SCL`); empty for a net's own name
pub(super) fn members(label: &str) -> Vec<String> {
    if let Some(open) = group_open(label) {
        let Some(body) = label[open + 1..].strip_suffix('}') else {
            return Vec::new();
        };
        let prefix = &label[..open];
        let mut out = Vec::new();
        for m in body.split_whitespace() {
            let inner = members(m);
            let names = if inner.is_empty() {
                vec![m.to_owned()]
            } else {
                inner
            };
            for n in names {
                if !prefix.is_empty() {
                    out.push(format!("{prefix}.{n}"));
                }
                out.push(n);
            }
        }
        return out;
    }
    let Some((stem, rest)) = label.split_once('[') else {
        return Vec::new();
    };
    let Some(range) = rest.strip_suffix(']') else {
        return Vec::new();
    };
    let Some((a, b)) = range.split_once("..") else {
        return Vec::new();
    };
    let (Ok(a), Ok(b)) = (a.trim().parse::<u32>(), b.trim().parse::<u32>()) else {
        return Vec::new();
    };
    const SPAN_MAX: u32 = 1024;
    let (lo, hi) = (a.min(b), a.max(b));
    if hi - lo > SPAN_MAX {
        return Vec::new();
    }
    (lo..=hi).map(|i| format!("{stem}{i}")).collect()
}

/// Where a group bus's `{` is: one not after `~`, `_` or `^`, which open text markup
fn group_open(label: &str) -> Option<usize> {
    let bytes = label.as_bytes();
    (0..bytes.len())
        .find(|i| bytes[*i] == b'{' && (*i == 0 || !matches!(bytes[*i - 1], b'~' | b'_' | b'^')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(bus_name(&["XS0", "XS1", "XS2", "XS3"]), "XS[0..3]");
        assert_eq!(
            bus_name(&["SPI_SCK", "SPI_MOSI", "SPI_MISO"]),
            "{SPI_MISO SPI_MOSI SPI_SCK}"
        );
        assert_eq!(
            bus_name(&["B_A2", "B_A3", "B_A5", "B_B2"]),
            "{B_A[2..3] B_A5 B_B2}"
        );
        assert_eq!(
            bus_name(&["INT_SCL", "INT_SDA", "~{INA_ALERT}"]),
            "{INT_SCL INT_SDA ~{INA_ALERT}}"
        );
    }

    #[test]
    fn keys() {
        assert_eq!(key("SPI_SCK").as_deref(), Some("SPI"));
        assert_eq!(key("XS3").as_deref(), Some("XS"));
        assert_eq!(key("~{XE0}").as_deref(), Some("XE"));
        assert_eq!(key("RESET"), None);
    }

    #[test]
    fn bus_members() {
        assert_eq!(members("D[0..2]"), ["D0", "D1", "D2"]);
        assert_eq!(members("{SDA SCL}"), ["SDA", "SCL"]);
        assert_eq!(members("I2C{SDA}"), ["I2C.SDA", "SDA"]);
        assert!(members("~{RESET}").is_empty());
        assert!(members("XS0").is_empty());
    }
}

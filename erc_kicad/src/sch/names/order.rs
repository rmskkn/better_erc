//! The order KiCad creates subgraphs in, which decides the order names propagate in

use super::super::Inst;
use super::super::connect::{Item, Subgraph};
use super::super::parse::{SchFile, SchLabelKind};
use std::collections::HashMap;

/// A subgraph's place in KiCad's order: its file's rank, its first item (type, index, pin), its instance's rank
type OrderKey = (usize, (usize, usize, usize), usize);

/// The order KiCad creates subgraphs in: by the first item, sheet files in the order of their first instance in
/// the sheet list (sorted by page number), items by type and then by their place in the file; the instances of
/// one file in sheet list order
pub(super) fn kicad_order(files: &[SchFile], insts: &[Inst], sgs: &[Subgraph]) -> Vec<usize> {
    let sheets = sheet_order(insts);
    let mut rank = vec![0; insts.len()];
    for (r, &i) in sheets.iter().enumerate() {
        rank[i] = r;
    }
    let mut file_rank: HashMap<usize, usize> = HashMap::new();
    for &i in &sheets {
        let n = file_rank.len();
        file_rank.entry(insts[i].file).or_insert(n);
    }
    let item_key = |inst: usize, it: &Item| -> (usize, usize, usize) {
        let f = &files[insts[inst].file];
        match *it {
            Item::Junction(i) => (0, i, 0),
            Item::NoConnect(i) => (1, i, 0),
            Item::Entry(i) => (2, i, 0),
            Item::Wire(i) => (3, i, 0),
            Item::Bus(i) => (3, f.wires.len() + i, 0),
            Item::Label(l) => {
                let k = match f.labels[l].kind {
                    SchLabelKind::Local => 4,
                    SchLabelKind::Global => 5,
                    SchLabelKind::Hierarchical => 6,
                    SchLabelKind::Directive => 7,
                };
                (k, l, 0)
            }
            Item::Pin(s, p) => (8, s, p),
            Item::SheetPin(s, p) => (9, s, p),
        }
    };
    let mut keyed: Vec<(OrderKey, usize)> = sgs
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let first = s
                .items
                .iter()
                .map(|it| item_key(s.inst, it))
                .min()
                .unwrap_or((usize::MAX, 0, 0));
            ((file_rank[&insts[s.inst].file], first, rank[s.inst]), i)
        })
        .collect();
    keyed.sort();
    keyed.into_iter().map(|(_, i)| i).collect()
}

/// The sheet instances in KiCad's sheet list order: depth first, then sorted by page number
fn sheet_order(insts: &[Inst]) -> Vec<usize> {
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); insts.len()];
    for (i, inst) in insts.iter().enumerate() {
        if let Some(p) = inst.parent {
            children[p].push(i);
        }
    }
    let mut dfs = Vec::new();
    let mut stack = vec![0];
    while let Some(i) = stack.pop() {
        dfs.push(i);
        stack.extend(children[i].iter().rev());
    }
    let page = |i: usize| -> String {
        if i == 0 {
            insts[0].page.clone().unwrap_or_else(|| "1".to_owned())
        } else {
            insts[i].page.clone().unwrap_or_default()
        }
    };
    let mut order: Vec<(usize, usize)> = dfs.iter().enumerate().map(|(v, &i)| (v, i)).collect();
    order.sort_by(|a, b| compare_pages(&page(a.1), &page(b.1)).then(a.0.cmp(&b.0)));
    order.into_iter().map(|(_, i)| i).collect()
}

/// `SCH_SHEET::ComparePageNum`: numbers first and by value, then the rest in natural order
fn compare_pages(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    if a == b {
        return Ordering::Equal;
    }
    match (a.parse::<i64>(), b.parse::<i64>()) {
        (Ok(x), Ok(y)) => x.cmp(&y),
        (Ok(_), Err(_)) => Ordering::Less,
        (Err(_), Ok(_)) => Ordering::Greater,
        (Err(_), Err(_)) => natural(a, b),
    }
}

/// Natural order: runs of digits compare by value, the rest by character, ignoring case
fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let mut n = String::new();
                while let Some(c) = x.peek().copied().filter(char::is_ascii_digit) {
                    n.push(c);
                    x.next();
                }
                let mut m = String::new();
                while let Some(d) = y.peek().copied().filter(char::is_ascii_digit) {
                    m.push(d);
                    y.next();
                }
                let o = n
                    .trim_start_matches('0')
                    .len()
                    .cmp(&m.trim_start_matches('0').len())
                    .then_with(|| n.trim_start_matches('0').cmp(m.trim_start_matches('0')));
                if o.is_ne() {
                    return o;
                }
            }
            (Some(c), Some(d)) => {
                let o = c.to_ascii_uppercase().cmp(&d.to_ascii_uppercase());
                if o.is_ne() {
                    return o;
                }
                x.next();
                y.next();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_numbers() {
        use std::cmp::Ordering::*;
        assert_eq!(compare_pages("2", "10"), Less);
        assert_eq!(compare_pages("10", "A"), Less);
        assert_eq!(compare_pages("A2", "A10"), Less);
        assert_eq!(compare_pages("b", "A"), Greater);
    }
}

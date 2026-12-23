//! The question of the Boards view: the boards in scope, the links between them, and what each pair of pins carries.

use super::link::internals_of;
use crate::session::Query;
use better_erc::analysis::graph::net_degree;
use better_erc::checks::internals::Spec;
use better_erc::lookup::NetPower;
use better_erc::model::{BoardId, PartId, Subject, natural_cmp};
use better_erc::workspace::query::{
    LinkEnd, LinkOrientation, LinkPin, LinkRow, LinkTable, NetRow, Selected, Supply,
};
use better_erc::workspace::{Item, ItemRef, Selection, Snapshot, query::Named};
use std::collections::{BTreeMap, HashMap};

/// The boards in scope with the links between them
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BoardsQuery;

/// The answer to [`BoardsQuery`]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Boards {
    /// Those in scope, and those at the far end of a link; each project's own first
    pub boards: Vec<BoardBox>,
    pub links: Vec<Link>,
}

/// A board of the diagram
#[derive(Clone, Debug, PartialEq)]
pub struct BoardBox {
    pub board: Named,
    pub parts: usize,
    /// Whether one of its rails has its supply in the chosen power state; `None` for a board without rails
    pub power: Option<Supply>,
    /// The connectors that name one of a linked board (`J2 (sensor:J9)`) and have no link
    pub not_linked: Vec<String>,
}

/// Two connectors plugged into each other, or all the needles of one board on another
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub host: End,
    pub far: End,
    /// How the pins pair, in words
    pub pairing: String,
    /// Whether the far end is a USB-C plug that goes in either way up
    pub is_usb_c: bool,
    /// The ways the two can be plugged, the first as drawn; never empty
    pub ways: Vec<Way>,
}

/// One end of a link
#[derive(Clone, Debug, PartialEq)]
pub struct End {
    pub board: ItemRef,
    /// The board's name
    pub board_name: String,
    /// The connector's designator, or what stands for many of them (`12 needles`)
    pub port: String,
    /// The connector, or the needles
    pub parts: Vec<ItemRef>,
    pub value: Option<String>,
}

/// One way to plug the two ends together
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    /// `plug flipped`; `None` for a link that fits one way only
    pub name: Option<String>,
    /// The pins that clash, the others that meet, then those that meet none
    pub rows: Vec<PinRow>,
    /// How many of the rows clash
    pub clashes: usize,
}

/// A pin with the one it meets; one of the two is there
#[derive(Clone, Debug, PartialEq)]
pub struct PinRow {
    pub host: Option<Pin>,
    pub far: Option<Pin>,
    pub verdict: Verdict,
}

/// Whether two pins may meet
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// What they carry goes together
    Fits,
    /// It cannot both be right, and why
    Clash(String),
    /// berc cannot tell, and why
    Unknown(String),
    /// A pin that meets none
    Alone,
}

/// A connector pin on its own board
#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    /// `J1.3`, `mezz/J1.3` on a linked board
    pub pin: Named,
    /// The contact (`A5`)
    pub number: String,
    /// The pin's name; `None` where the symbol only numbers it
    pub function: Option<String>,
    pub net: Option<Net>,
    pub carries: Carries,
}

/// The net of a pin
#[derive(Clone, Debug, PartialEq)]
pub struct Net {
    pub net: Named,
    /// The same net on every board it runs over
    pub members: Vec<ItemRef>,
    /// Whether it has its supply in the chosen power state
    pub supply: Option<Supply>,
}

/// What a pin carries on its own board
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Carries {
    Power(NetPower),
    /// Nothing else is on its net
    Nothing,
    /// Its net only passes between connectors: what it carries comes from elsewhere
    Unknown,
}

impl Query for BoardsQuery {
    type Answer = Boards;

    fn run(&self, on: &Selection) -> Boards {
        let nets = on.nets();
        let reader = Reader {
            on,
            nets: nets
                .iter()
                .flat_map(|row| row.members.iter().map(move |m| (m, row)))
                .collect(),
        };
        let links = bundled(on.links())
            .into_iter()
            .map(|tables| reader.link(&tables))
            .collect::<Vec<_>>();
        Boards {
            boards: reader.boards(&links, &nets),
            links,
        }
    }
}

/// The links as the diagram draws them. A needle pairs one pin, so a fixture has a link for each of its needles:
/// those between the same two boards are one.
fn bundled(tables: Vec<LinkTable>) -> Vec<Vec<LinkTable>> {
    let mut out: Vec<Vec<LinkTable>> = Vec::new();
    let mut needles: BTreeMap<(ItemRef, ItemRef), usize> = BTreeMap::new();
    for table in tables {
        let is_needle =
            table.map == "table" && table.orientations.iter().all(|o| o.rows.len() == 1);
        let ends = (
            board_of(&table.host.part.item),
            board_of(&table.far.part.item),
        );
        match needles.get(&ends) {
            Some(at) if is_needle => out[*at].push(table),
            _ => {
                if is_needle {
                    needles.insert(ends, out.len());
                }
                out.push(vec![table]);
            }
        }
    }
    out
}

/// The connectors of a project's first board, where its links start, that name a linked board and have no link
fn not_linked(snapshot: &Snapshot) -> Vec<String> {
    let config = snapshot.project_file.as_ref().map(|f| &f.config);
    let (Some(board), Some(config)) = (snapshot.design.boards.first(), config) else {
        return Vec::new();
    };
    let is_linked = |part: PartId| {
        let mut links = snapshot.design.links.iter();
        links.any(|l| l.a == (BoardId::from_index(0), part))
    };
    let mut out = Vec::new();
    for (at, part) in board.parts.iter().enumerate() {
        let Some(text) = internals_of(part, Some(config)) else {
            continue;
        };
        let names_board = Spec::parse(text).is_some_and(|s| config.linked.contains_key(&s.name));
        if names_board && !is_linked(PartId::from_index(at)) {
            out.push(format!("{} ({text})", part.designator));
        }
    }
    out
}

fn board_of(item: &ItemRef) -> ItemRef {
    ItemRef {
        item: Item::Board,
        ..item.clone()
    }
}

/// Turns the workspace's rows into those of the view
struct Reader<'a> {
    on: &'a Selection,
    /// The row of each net by its item on each board
    nets: HashMap<&'a ItemRef, &'a NetRow>,
}

impl Reader<'_> {
    /// The boards of `links` and those in scope
    fn boards(&self, links: &[Link], nets: &[NetRow]) -> Vec<BoardBox> {
        let mut out = Vec::new();
        for selected in &self.on.projects {
            let design = &selected.snapshot.design;
            for (index, board) in design.boards.iter().enumerate() {
                let id = BoardId::from_index(index);
                let Some(item) = selected.snapshot.item(Subject::Board(id)) else {
                    continue;
                };
                let is_linked = |l: &Link| l.host.board == item || l.far.board == item;
                if !selected.boards.contains(&id) && !links.iter().any(is_linked) {
                    continue;
                }
                let parts = board
                    .parts
                    .iter()
                    .filter(|p| !p.designator.starts_with('#'));
                out.push(BoardBox {
                    not_linked: match index {
                        0 => not_linked(&selected.snapshot),
                        _ => Vec::new(),
                    },
                    power: power(&item, nets),
                    board: Named {
                        item,
                        name: board.name.clone(),
                    },
                    parts: parts.count(),
                });
            }
        }
        out
    }

    fn link(&self, tables: &[LinkTable]) -> Link {
        let [table] = tables else {
            return self.needles(tables);
        };
        Link {
            host: end(&table.host),
            far: end(&table.far),
            pairing: pairing(table),
            is_usb_c: table.map == "usb-c",
            ways: table
                .orientations
                .iter()
                .map(|o| self.way(table, o))
                .collect(),
        }
    }

    /// Many needles as one link; only the pads they land on show, a board has many others
    fn needles(&self, tables: &[LinkTable]) -> Link {
        let bundle = |of: fn(&LinkTable) -> &LinkEnd, what: &str| {
            let mut parts: Vec<ItemRef> = tables.iter().map(|t| of(t).part.item.clone()).collect();
            parts.sort();
            parts.dedup();
            End {
                port: format!("{} {what}", tables.len()),
                parts,
                value: None,
                ..end(of(&tables[0]))
            }
        };
        let rows: Vec<PinRow> = tables
            .iter()
            .flat_map(|t| t.orientations[0].rows.iter().map(move |r| self.row(t, r)))
            .collect();
        Link {
            host: bundle(|t| &t.host, "needles"),
            far: bundle(|t| &t.far, "pads"),
            pairing: "Each needle meets the pad it lands on".to_owned(),
            is_usb_c: false,
            ways: vec![Way {
                name: None,
                clashes: clashes(&rows),
                rows,
            }],
        }
    }

    fn way(&self, table: &LinkTable, orientation: &LinkOrientation) -> Way {
        let mut rows: Vec<PinRow> = orientation
            .rows
            .iter()
            .map(|r| self.row(table, r))
            .collect();
        let host = board_of(&table.host.part.item);
        let mut alone: Vec<PinRow> = orientation
            .unpaired
            .iter()
            .map(|pin| {
                let is_host = board_of(&pin.pin) == host;
                let end = if is_host { &table.host } else { &table.far };
                let pin = Some(self.pin(end, pin));
                let (host, far) = if is_host { (pin, None) } else { (None, pin) };
                PinRow {
                    host,
                    far,
                    verdict: Verdict::Alone,
                }
            })
            .collect();
        alone.sort_by(|a, b| {
            let key = |r: &PinRow| r.host.as_ref().or(r.far.as_ref()).map(|p| p.number.clone());
            let of = (a.host.is_none()).cmp(&b.host.is_none());
            of.then_with(|| natural_cmp(&key(a).unwrap_or_default(), &key(b).unwrap_or_default()))
        });
        // In a long connector the clashes would be out of sight
        rows.sort_by_key(|r| !matches!(r.verdict, Verdict::Clash(_)));
        rows.extend(alone);
        Way {
            name: orientation.name.clone(),
            clashes: clashes(&rows),
            rows,
        }
    }

    fn row(&self, table: &LinkTable, row: &LinkRow) -> PinRow {
        let host = self.pin(&table.host, &row.host);
        let far = self.pin(&table.far, &row.far);
        PinRow {
            verdict: verdict(row.clash, &host, &far),
            host: Some(host),
            far: Some(far),
        }
    }

    fn pin(&self, end: &LinkEnd, pin: &LinkPin) -> Pin {
        let generic = format!("Pin_{}", pin.number);
        Pin {
            pin: Named {
                item: pin.pin.clone(),
                name: format!("{}.{}", self.designator(end), pin.number),
            },
            number: pin.number.clone(),
            function: pin
                .function
                .clone()
                .filter(|f| *f != generic && *f != pin.number),
            net: pin.net.as_ref().map(|net| {
                let row = self.nets.get(&net.item);
                Net {
                    net: net.clone(),
                    members: row.map_or_else(Vec::new, |r| r.members.clone()),
                    supply: row.and_then(|r| r.supply.clone()),
                }
            }),
            carries: match pin.carries {
                Some(power) => Carries::Power(power),
                None if self.is_alone_on_its_net(pin) => Carries::Nothing,
                None => Carries::Unknown,
            },
        }
    }

    /// The part's designator, a linked board's with the board
    fn designator(&self, end: &LinkEnd) -> String {
        let item = &end.part.item;
        let is_own = self.selected(item).is_none_or(|s| {
            let board = s.snapshot.board_of(item);
            board.is_none_or(|b| b.index() < s.snapshot.own_boards)
        });
        match is_own {
            true => end.part.name.clone(),
            false => format!("{}/{}", end.board, end.part.name),
        }
    }

    fn is_alone_on_its_net(&self, pin: &LinkPin) -> bool {
        let Some(selected) = self.selected(&pin.pin) else {
            return false;
        };
        let Some(Subject::Pin(board, id)) = selected.snapshot.resolve(&pin.pin) else {
            return false;
        };
        let board = selected.snapshot.design.board(board);
        let pin = board.pin(id);
        pin.no_connect || pin.net.is_none_or(|net| net_degree(board, net) < 2)
    }

    fn selected(&self, item: &ItemRef) -> Option<&Selected> {
        let mut projects = self.on.projects.iter();
        projects.find(|s| s.snapshot.project == item.project)
    }
}

/// The board's power from its rails: on when one is on, else unknown when one is, else off
fn power(board: &ItemRef, nets: &[NetRow]) -> Option<Supply> {
    let is_on_board = |row: &&NetRow| {
        let is_rail = matches!(row.power, NetPower::Rail { .. });
        is_rail && row.members.iter().any(|m| board_of(m) == *board)
    };
    let supplies = nets.iter().filter(is_on_board);
    supplies
        .filter_map(|row| row.supply.clone())
        .min_by_key(|s| match s {
            Supply::On => 0,
            Supply::Unknown { .. } => 1,
            Supply::Off { .. } => 2,
        })
}

fn end(end: &LinkEnd) -> End {
    End {
        board: board_of(&end.part.item),
        board_name: end.board.clone(),
        port: end.part.name.clone(),
        parts: vec![end.part.item.clone()],
        value: end.value.clone(),
    }
}

fn pairing(table: &LinkTable) -> String {
    match table.map.as_str() {
        "by-number" => "Pin 1 meets pin 1, 2 meets 2",
        "reversed" => "The pin order is reversed: pin 1 meets the last pin",
        "table" => "The project file names the pins that meet",
        "usb-c" => "A USB-C plug goes in either way up",
        "unkeyed" => "Without a key, it goes on either way round",
        other => other,
    }
    .to_owned()
}

fn clashes(rows: &[PinRow]) -> usize {
    let is_clash = |r: &&PinRow| matches!(r.verdict, Verdict::Clash(_));
    rows.iter().filter(is_clash).count()
}

fn verdict(is_clash: bool, host: &Pin, far: &Pin) -> Verdict {
    if is_clash {
        return Verdict::Clash(format!("{} meets {}", carried(host), carried(far)));
    }
    if [host, far].iter().any(|p| p.carries == Carries::Nothing) {
        return Verdict::Fits;
    }
    if let Some(pin) = [host, far]
        .into_iter()
        .find(|p| p.carries == Carries::Unknown)
    {
        return Verdict::Unknown(format!(
            "{} only joins connectors, so what it carries is not known",
            net_name(pin)
        ));
    }
    let is_rail = |p: &Pin| matches!(p.carries, Carries::Power(NetPower::Rail { .. }));
    let no_volts = |p: &&Pin| p.carries == Carries::Power(NetPower::Rail { volts: None });
    match [host, far].into_iter().find(no_volts) {
        Some(pin) if is_rail(host) && is_rail(far) => {
            Verdict::Unknown(format!("The voltage of {} is not known", net_name(pin)))
        }
        _ => Verdict::Fits,
    }
}

/// What a pin of a clash carries, in words: `+5V (5 V)`
fn carried(pin: &Pin) -> String {
    let what = match pin.carries {
        Carries::Power(NetPower::Rail { volts: Some(v) }) => format!("{v} V"),
        Carries::Power(NetPower::Rail { volts: None }) => "a supply".to_owned(),
        Carries::Power(NetPower::Ground) => "ground".to_owned(),
        Carries::Power(NetPower::Signal) => "a signal".to_owned(),
        Carries::Nothing | Carries::Unknown => "nothing known".to_owned(),
    };
    format!("{} ({what})", net_name(pin))
}

fn net_name(pin: &Pin) -> &str {
    pin.net.as_ref().map_or("no net", |n| n.net.name.as_str())
}

impl Link {
    /// Whether `items` hold one of its connectors or a pin of them
    pub fn has(&self, item: &ItemRef) -> bool {
        let part = match &item.item {
            Item::Pin { part, .. } => ItemRef {
                item: Item::Part(part.clone()),
                ..item.clone()
            },
            _ => item.clone(),
        };
        self.parts().any(|p| *p == part)
    }

    /// The connectors at both ends
    pub fn parts(&self) -> impl Iterator<Item = &ItemRef> {
        self.host.parts.iter().chain(&self.far.parts)
    }

    /// The most clashes of a way to plug it
    pub fn clashes_max(&self) -> usize {
        self.ways.iter().map(|w| w.clashes).max().unwrap_or(0)
    }
}

impl Boards {
    /// The links of `board` with the boards at both ends
    pub fn around(&self, board: &ItemRef) -> Boards {
        let is_of = |l: &&Link| l.host.board == *board || l.far.board == *board;
        let links: Vec<Link> = self.links.iter().filter(is_of).cloned().collect();
        let ends = |b: &&BoardBox| {
            let item = &b.board.item;
            item == board
                || links
                    .iter()
                    .any(|l| [&l.host.board, &l.far.board].contains(&item))
        };
        Boards {
            boards: self.boards.iter().filter(ends).cloned().collect(),
            links,
        }
    }

    /// The link to show before the person picks one: the first that clashes, else the first
    pub fn first(&self) -> Option<&Link> {
        let clash = self.links.iter().find(|l| l.clashes_max() > 0);
        clash.or(self.links.first())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(net: &str, carries: Carries) -> Pin {
        let item: ItemRef = "p:b/J1.1".parse().unwrap();
        Pin {
            pin: Named {
                item: item.clone(),
                name: "J1.1".to_owned(),
            },
            number: "1".to_owned(),
            function: None,
            net: Some(Net {
                net: Named {
                    item,
                    name: net.to_owned(),
                },
                members: Vec::new(),
                supply: None,
            }),
            carries,
        }
    }

    fn rail(volts: Option<f64>) -> Carries {
        Carries::Power(NetPower::Rail { volts })
    }

    #[test]
    fn a_clash_names_both_nets_with_what_they_carry() {
        let supply = pin("+3V3", rail(Some(3.3)));
        let ground = pin("GND", Carries::Power(NetPower::Ground));
        let clash = verdict(true, &supply, &ground);
        assert_eq!(
            clash,
            Verdict::Clash("+3V3 (3.3 V) meets GND (ground)".to_owned())
        );
    }

    #[test]
    fn what_is_not_known_is_no_fit() {
        let supply = pin("+3V3", rail(Some(3.3)));
        let no_volts = pin("VIN", rail(None));
        let passes = pin("/THRU", Carries::Unknown);
        let nothing = pin("NC", Carries::Nothing);
        for other in [&no_volts, &passes] {
            assert!(matches!(
                verdict(false, &supply, other),
                Verdict::Unknown(_)
            ));
        }
        assert_eq!(verdict(false, &supply, &nothing), Verdict::Fits);
        assert_eq!(verdict(false, &nothing, &passes), Verdict::Fits);
    }
}

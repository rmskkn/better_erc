//! The links view: which pin of one board meets which pin of the other.

use super::{Named, Selected, Selection, stated};
use crate::lookup::NetPower;
use crate::workspace::ItemRef;
use erc_analysis::graph::net_degree;
use erc_model::{BoardId, BoardLink, LinkMap, PinId, Subject, natural_cmp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Rails whose voltages differ by more than this share of the higher one are different supplies, as CONN-13 has it
const VOLTAGE_TOLERANCE: f64 = 0.05;

/// Two connectors plugged into each other
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkTable {
    /// The connector on the project's board
    pub host: LinkEnd,
    /// The connector on the board linked to it
    pub far: LinkEnd,
    /// How the pins pair (`by-number`, `reversed`, `table`, `usb-c`, `unkeyed`)
    pub map: String,
    /// What states the link (`project`)
    pub from: String,
    /// The ways the two can be plugged, the first as drawn; one but for a mate family
    pub orientations: Vec<LinkOrientation>,
}

/// One connector of a link
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkEnd {
    pub board: String,
    pub part: Named,
    pub value: Option<String>,
}

/// The pins that meet in one way to plug
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkOrientation {
    /// `plug flipped`; `None` for a link that fits one way only
    pub name: Option<String>,
    /// By the host's pin number in natural order
    pub rows: Vec<LinkRow>,
    /// Pins of either side that meet none
    pub unpaired: Vec<LinkPin>,
}

/// Two pins that meet
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkRow {
    pub host: LinkPin,
    pub far: LinkPin,
    /// Whether what they carry cannot both be right: a supply on ground, on a signal or on another voltage
    pub clash: bool,
}

/// A connector pin and what it carries on its own board
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkPin {
    pub pin: ItemRef,
    pub number: String,
    /// The pin's name (`VBUS`)
    pub function: Option<String>,
    /// The net on its own board
    pub net: Option<Named>,
    /// What it carries; `None`: nothing else is on its net, or only other connectors
    pub carries: Option<NetPower>,
}

impl Selection {
    /// The links with a selected board at either end, in the order of the host's connectors
    pub fn links(&self) -> Vec<LinkTable> {
        let mut tables = Vec::new();
        for selected in &self.projects {
            let links = selected.snapshot.design.links.iter();
            let on = |link: &&BoardLink| {
                [link.a.0, link.b.0]
                    .iter()
                    .any(|b| selected.boards.contains(b))
            };
            tables.extend(links.filter(on).map(|link| selected.link(link)));
        }
        tables.sort_by(|a, b| {
            let project = |t: &LinkTable| t.host.part.item.project.clone();
            project(a)
                .cmp(&project(b))
                .then_with(|| natural_cmp(&a.host.part.name, &b.host.part.name))
        });
        tables
    }
}

impl Selected {
    fn named(&self, subject: Subject, name: &str) -> Named {
        Named {
            item: self
                .snapshot
                .item(subject)
                .expect("the subject is of the snapshot's design"),
            name: name.to_owned(),
        }
    }

    fn link(&self, link: &BoardLink) -> LinkTable {
        let design = &self.snapshot.design;
        let end = |(board, part): (BoardId, erc_model::PartId)| {
            let b = design.board(board);
            let of = b.part(part);
            LinkEnd {
                board: b.name.clone(),
                part: self.named(Subject::Part(board, part), &of.designator),
                value: of.field("Value").and_then(stated),
            }
        };
        LinkTable {
            host: end(link.a),
            far: end(link.b),
            map: match link.map {
                LinkMap::ByNumber => "by-number",
                LinkMap::Reversed => "reversed",
                LinkMap::Table(_) => "table",
                LinkMap::Mate(mate) => mate.name(),
            }
            .to_owned(),
            from: link.source.kind().to_owned(),
            orientations: (0..link.orientations())
                .map(|i| self.orientation(link, i))
                .collect(),
        }
    }

    fn orientation(&self, link: &BoardLink, orientation: usize) -> LinkOrientation {
        let design = &self.snapshot.design;
        let ((host, _), (far, _)) = (link.a, link.b);
        let pairs = link.pairs_in(design, orientation);
        let paired: BTreeSet<(BoardId, PinId)> = pairs
            .iter()
            .flat_map(|(a, b)| [(host, *a), (far, *b)])
            .collect();
        let mut rows: Vec<LinkRow> = pairs
            .into_iter()
            .map(|(a, b)| {
                let (host, far) = (self.link_pin(host, a), self.link_pin(far, b));
                LinkRow {
                    clash: clashes(host.carries, far.carries),
                    host,
                    far,
                }
            })
            .collect();
        rows.sort_by(|a, b| natural_cmp(&a.host.number, &b.host.number));
        let ends = [link.a, link.b].into_iter();
        let pins = ends.flat_map(|(b, part)| {
            let pins = design.board(b).part(part).pins.iter();
            pins.map(move |p| (b, *p))
        });
        LinkOrientation {
            name: link.orientation_name(orientation).map(str::to_owned),
            rows,
            unpaired: pins
                .filter(|pin| !paired.contains(pin))
                .map(|(b, p)| self.link_pin(b, p))
                .collect(),
        }
    }

    fn link_pin(&self, board: BoardId, id: PinId) -> LinkPin {
        let b = self.snapshot.design.board(board);
        let pin = b.pin(id);
        LinkPin {
            pin: self.named(Subject::Pin(board, id), "").item,
            number: pin.number.clone(),
            function: stated(&pin.name),
            net: pin
                .net
                .map(|n| self.named(Subject::Net(board, n), &b.net(n).name)),
            carries: self.carries(board, id),
        }
    }

    /// What a pin carries on its board alone. A net that only passes between connectors carries what its far ends do.
    fn carries(&self, board: BoardId, id: PinId) -> Option<NetPower> {
        let b = self.snapshot.design.board(board);
        let alone = self.snapshot.alone.get(board.index())?;
        let pin = b.pin(id);
        let net = pin
            .net
            .filter(|n| !pin.no_connect && net_degree(b, *n) >= 2)?;
        if alone.power.is_ground(net) {
            return Some(NetPower::Ground);
        }
        if alone.power.is_rail(net) {
            let volts = alone.power.volts(net);
            return Some(NetPower::Rail { volts });
        }
        let mut parts = b.net(net).pins.iter().map(|p| b.pin(*p).part);
        let ends = parts.any(|p| b.is_component(p) && !alone.classes.get(p).is_connector());
        ends.then_some(NetPower::Signal)
    }
}

/// Whether two pins that meet carry what cannot both be right. A signal on ground can: a strap or a detect pin.
fn clashes(a: Option<NetPower>, b: Option<NetPower>) -> bool {
    let (Some(a), Some(b)) = (a, b) else {
        return false;
    };
    match (a, b) {
        (NetPower::Rail { volts: Some(a) }, NetPower::Rail { volts: Some(b) }) => {
            (a - b).abs() > VOLTAGE_TOLERANCE * a.abs().max(b.abs())
        }
        (NetPower::Rail { .. }, NetPower::Rail { .. }) => false,
        (NetPower::Rail { .. }, _) | (_, NetPower::Rail { .. }) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_clashes() {
        let rail = |volts| Some(NetPower::Rail { volts });
        let ground = Some(NetPower::Ground);
        let signal = Some(NetPower::Signal);
        let cases = [
            (rail(Some(3.3)), ground, true),
            (rail(None), signal, true),
            (rail(Some(3.3)), rail(Some(5.0)), true),
            (rail(Some(3.3)), rail(Some(3.2)), false),
            (rail(Some(3.3)), rail(None), false),
            (ground, signal, false),
            (rail(Some(3.3)), None, false),
        ];
        for (a, b, clash) in cases {
            assert_eq!(clashes(a, b), clash, "{a:?} {b:?}");
            assert_eq!(clashes(b, a), clash, "{b:?} {a:?}");
        }
    }
}

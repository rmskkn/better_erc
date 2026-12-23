//! The nets view.

use super::{Named, On, Selection, Supply, stated};
use crate::lookup::NetPower;
use crate::workspace::ItemRef;
use erc_analysis::graph::net_pins;
use erc_model::{EcadPinType, NetId, NetKind, PinId, Subject, natural_cmp};
use serde::{Deserialize, Serialize};

/// A net, over every board it runs on
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NetRow {
    /// The member that names it, with the whole name
    pub net: Named,
    /// The nets of single boards it joins, that one first; one for a net that stays on its board
    pub members: Vec<ItemRef>,
    pub kind: NetKind,
    /// The net class in the board tool
    pub class: Option<String>,
    pub power: NetPower,
    /// What states its voltage (`sch`: its name; `project`, `derived`)
    pub volts_from: Option<String>,
    /// Whether it has its supply in the chosen power state; `None` for ground and for a signal no power reaches
    pub supply: Option<Supply>,
    /// How many component pins are on it
    pub pins: usize,
}

/// A net with its pins
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NetDetail {
    pub row: NetRow,
    /// By part and number in natural order
    pub pins: Vec<NetPin>,
}

/// A pin on a net
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NetPin {
    /// `U1.3`
    pub pin: Named,
    /// The pin's own name (`SDA`)
    pub function: Option<String>,
    pub etype: Option<EcadPinType>,
    /// The part's class (`MCU`)
    pub class: Option<String>,
    /// The part's value
    pub value: Option<String>,
    pub fitted: bool,
}

impl Selection {
    /// The nets on the selected boards, by name in natural order
    pub fn nets(&self) -> Vec<NetRow> {
        let mut rows: Vec<NetRow> = Vec::new();
        for on in self.projects.iter().flat_map(|s| s.circuits()) {
            let nets = (0..on.circuit.on().nets.len()).map(NetId::from_index);
            rows.extend(nets.filter(|n| on.selects_net(*n)).map(|n| on.net_row(n)));
        }
        rows.sort_by(|a, b| {
            natural_cmp(&a.net.name, &b.net.name).then_with(|| a.net.item.cmp(&b.net.item))
        });
        rows
    }

    /// The net `item` is a member of, with its pins; `None` when `item` is no net on a selected board
    pub fn net(&self, item: &ItemRef) -> Option<NetDetail> {
        let (selected, Subject::Net(board, net)) = self.find(item)? else {
            return None;
        };
        let on = selected.on(selected.snapshot.circuit(board)?);
        let net = on.circuit.net(board, net)?;
        let mut pins: Vec<NetPin> = net_pins(on.circuit.on(), net)
            .map(|p| on.net_pin(p))
            .collect();
        pins.sort_by(|a, b| {
            natural_cmp(&a.pin.name, &b.pin.name).then_with(|| a.pin.item.cmp(&b.pin.item))
        });
        Some(NetDetail {
            row: on.net_row(net),
            pins,
        })
    }
}

impl On<'_> {
    fn net_row(&self, id: NetId) -> NetRow {
        let board = self.circuit.on();
        let net = board.net(id);
        let analyses = &self.circuit.analyses;
        let voltage = analyses.power_tree.voltage(id).map(|f| &f.source);
        let snapshot = &self.selected.snapshot;
        NetRow {
            net: self.net(id),
            members: self
                .circuit
                .members(id)
                .iter()
                .filter_map(|(b, n)| snapshot.item(Subject::Net(*b, *n)))
                .collect(),
            kind: net.kind,
            class: net.class.get().cloned(),
            power: self.power(id),
            volts_from: voltage.map(|source| source.kind().to_owned()),
            supply: self.supply(id),
            pins: net_pins(board, id).count(),
        }
    }

    /// What a net is to the supply, with the voltage the power tree gives it
    pub(super) fn power(&self, net: NetId) -> NetPower {
        let analyses = &self.circuit.analyses;
        if analyses.power.is_ground(net) {
            NetPower::Ground
        } else if analyses.power.is_rail(net) {
            NetPower::Rail {
                volts: analyses.power_tree.volts(net),
            }
        } else {
            NetPower::Signal
        }
    }

    fn net_pin(&self, id: PinId) -> NetPin {
        let pin = self.circuit.on().pin(id);
        let view = self.circuit.view();
        NetPin {
            pin: self.pin(id),
            function: stated(&pin.name),
            etype: pin.etype.get().copied(),
            class: self.class(pin.part),
            value: view.value_text(pin.part).and_then(stated),
            fitted: view.fitted(pin.part),
        }
    }
}

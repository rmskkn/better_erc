//! The panel of the Buses page (VIEW-48): the I2C buses by name, and the other interfaces by kind.

use super::interfaces::InterfaceRow;
use super::query::{Bus, Buses, BusesQuery};
use crate::draw::{Filtered, Group, GroupCount, content};
use crate::session::{GroupFilter, Query, Request, Session};
use crate::views::findings::panel::{told_apart, with_current};
use better_erc::analysis::buses::InterfaceKind;
use better_erc::model::natural_cmp;
use better_erc::workspace::Selection;
use better_erc::workspace::query::Named;
use egui::Ui;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ve_theme::UiExt;
use ve_theme::icons::ph;

/// What the groups are called in the texts of the empty and loading states
const WHAT: &str = "buses";

/// What the page shows
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BusesFilter {
    /// An I2C bus with what is on it, by its SCL net and the bus's name
    Bus(Named),
    /// The interfaces of a kind
    Interface(InterfaceKind),
}

impl GroupFilter for BusesFilter {
    fn label(&self) -> String {
        match self {
            BusesFilter::Bus(bus) => bus.name.clone(),
            BusesFilter::Interface(kind) => kind.name().to_owned(),
        }
    }
}

impl BusesFilter {
    /// Whether the page shows `bus`
    pub(super) fn shows_bus(&self, bus: &Bus) -> bool {
        match self {
            BusesFilter::Bus(wanted) => bus.row.scl.item == wanted.item,
            BusesFilter::Interface(_) => false,
        }
    }

    /// Whether the page shows the interface `row`
    pub(super) fn shows_interface(&self, row: &InterfaceRow) -> bool {
        matches!(self, BusesFilter::Interface(kind) if *kind == row.kind)
    }
}

/// What each group has
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct GroupsQuery;

/// The groups of a scope
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Groups {
    /// By name, each with how many parts are on it
    buses: Vec<(Named, usize)>,
    /// Only kinds with an interface
    interfaces: BTreeMap<InterfaceKind, usize>,
}

impl Query for GroupsQuery {
    type Answer = Groups;

    fn run(&self, on: &Selection) -> Groups {
        Groups::of(&BusesQuery.run(on))
    }
}

impl Groups {
    fn of(buses: &Buses) -> Groups {
        let mut interfaces: BTreeMap<InterfaceKind, usize> = BTreeMap::new();
        for row in &buses.interfaces {
            *interfaces.entry(row.kind).or_default() += 1;
        }
        let all = || buses.trees.iter().flat_map(|t| &t.buses);
        let items = all().map(|b| (b.row.scl.item.clone(), b.row.name.clone()));
        let named = told_apart(items.collect());
        let mut buses: Vec<(Named, usize)> = named
            .into_iter()
            .zip(all().map(|b| b.parts.len()))
            .collect();
        buses.sort_by(|(a, _), (b, _)| natural_cmp(&a.name, &b.name));
        Groups { buses, interfaces }
    }

    /// The kinds with an interface, and the one the page is filtered by also when its last one is gone
    fn interfaces(&self, current: Option<&BusesFilter>) -> BTreeMap<InterfaceKind, usize> {
        let mut interfaces = self.interfaces.clone();
        if let Some(BusesFilter::Interface(kind)) = current {
            interfaces.entry(*kind).or_default();
        }
        interfaces
    }
}

/// Draws the page's panel
pub(crate) fn panel(ui: &mut Ui, session: &Session, out: &mut Vec<Request>) {
    let scope = session.focus().scope;
    let projects = session.workspace().projects();
    let filter = session.filters(&scope).buses;
    let page = Filtered {
        scope: &scope,
        current: filter.as_ref(),
    };
    let groups = session.ask(&scope, &GroupsQuery);
    content(
        ui,
        (&projects, &scope),
        (WHAT, &groups),
        out,
        |ui, groups, out| show(ui, page, groups, out),
    );
}

fn show(ui: &mut Ui, page: Filtered<'_, BusesFilter>, groups: &Groups, out: &mut Vec<Request>) {
    ui.muted_label("I2C buses")
        .on_hover_text("The number is that of the parts on the bus, without its pull-ups");
    let current = match page.current {
        Some(BusesFilter::Bus(bus)) => Some(bus),
        _ => None,
    };
    let buses = with_current(&groups.buses, current);
    if buses.is_empty() {
        ui.muted_label("No I2C bus");
    }
    for (bus, parts) in buses {
        let group = Group {
            icon: ph::SHARE_NETWORK.into(),
            filter: BusesFilter::Bus(bus),
            count: GroupCount::Inside(parts),
            help: "The I2C bus with what is on it; the number is that of its parts, without its pull-ups",
        };
        page.row(ui, group, out);
    }
    let gap = ui.tokens().space.m;
    ui.add_space(gap);
    ui.muted_label("Other interfaces");
    let interfaces = groups.interfaces(page.current);
    if interfaces.is_empty() {
        ui.muted_label("No other interface");
    }
    for (kind, count) in interfaces {
        let group = Group {
            icon: ph::FLOW_ARROW.into(),
            filter: BusesFilter::Interface(kind),
            count: GroupCount::Known(count),
            help: "The interfaces of this kind, as the names of nets and pins tell them",
        };
        page.row(ui, group, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::findings::panel::answer;

    fn groups(design: &str) -> Groups {
        answer(design, &GroupsQuery)
    }

    #[test]
    fn each_bus_counts_its_parts() {
        let groups = groups("i2c-15_switch_channels");
        assert_eq!(groups.buses.len(), 17);
        let first = groups.buses.iter().take(4);
        let first: Vec<(&str, usize)> = first.map(|(b, n)| (b.name.as_str(), *n)).collect();
        // The multiplexer and the controller, then the multiplexer and a monitor on each channel
        let expected = [
            ("/I2C_A", 2),
            ("/I2C_A0", 2),
            ("/I2C_A1", 2),
            ("/I2C_A2", 2),
        ];
        assert_eq!(first, expected);
        assert!(groups.interfaces.is_empty());
    }

    #[test]
    fn interfaces_count_by_kind() {
        let groups = groups("lvl-11_loaded_shifters");
        let expected = [
            (InterfaceKind::Spi, 1),
            (InterfaceKind::Uart, 4),
            (InterfaceKind::Debug, 2),
        ];
        assert_eq!(groups.interfaces, BTreeMap::from(expected));
        let can = BusesFilter::Interface(InterfaceKind::Can);
        let shown = groups.interfaces(Some(&can));
        assert_eq!(
            shown.get(&InterfaceKind::Can),
            Some(&0),
            "the filter's own stays"
        );
    }
}

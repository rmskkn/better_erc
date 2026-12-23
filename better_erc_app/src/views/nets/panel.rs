//! The panel of the Nets page (VIEW-5): the rails, the one-pin nets, the unnamed ones, and the nets by class.

use crate::draw::{Filtered, Group, GroupCount, content};
use crate::session::{GroupFilter, Query, Request, Session};
use better_erc::lookup::NetPower;
use better_erc::model::{NetKind, natural_cmp};
use better_erc::workspace::Selection;
use better_erc::workspace::query::NetRow;
use egui::Ui;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ve_theme::UiExt;
use ve_theme::icons::ph;

/// What the groups are called in the texts of the empty and loading states
const WHAT: &str = "nets";

/// Which nets the page shows
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NetsFilter {
    /// By the net class of the board tool
    Class(String),
    /// Nets the design states no class for: a netlist may not tell
    NoClass,
    /// Rails and grounds
    Rails,
    /// Nets with one pin, over every board they run over
    OnePin,
    /// Nets no label and no power symbol names
    Unnamed,
}

impl GroupFilter for NetsFilter {
    fn label(&self) -> String {
        match self {
            NetsFilter::Class(class) => format!("Class {class}"),
            NetsFilter::NoClass => "No class stated".to_owned(),
            NetsFilter::Rails => "Rails and grounds".to_owned(),
            NetsFilter::OnePin => "One pin".to_owned(),
            NetsFilter::Unnamed => "Unnamed".to_owned(),
        }
    }
}

impl NetsFilter {
    /// Whether the page shows `net`
    pub(super) fn shows(&self, net: &NetRow) -> bool {
        match self {
            NetsFilter::Class(class) => net.class.as_ref() == Some(class),
            NetsFilter::NoClass => net.class.is_none(),
            NetsFilter::Rails => !matches!(net.power, NetPower::Signal),
            NetsFilter::OnePin => net.pins == 1,
            NetsFilter::Unnamed => matches!(net.kind, NetKind::Auto | NetKind::Unconnected),
        }
    }
}

/// How many nets each group has
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct GroupsQuery;

/// The groups of a scope
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Groups {
    rails: usize,
    one_pin: usize,
    unnamed: usize,
    /// Only classes a net has, by name in natural order
    classes: Vec<(String, usize)>,
    no_class: usize,
}

impl Query for GroupsQuery {
    type Answer = Groups;

    fn run(&self, on: &Selection) -> Groups {
        Groups::of(&on.nets())
    }
}

impl Groups {
    fn of(nets: &[NetRow]) -> Groups {
        let mut classes: BTreeMap<&String, usize> = BTreeMap::new();
        for class in nets.iter().filter_map(|n| n.class.as_ref()) {
            *classes.entry(class).or_default() += 1;
        }
        let classes = classes.into_iter().map(|(c, count)| (c.clone(), count));
        let mut classes: Vec<(String, usize)> = classes.collect();
        classes.sort_by(|a, b| natural_cmp(&a.0, &b.0));
        let count = |filter: NetsFilter| nets.iter().filter(|n| filter.shows(n)).count();
        Groups {
            rails: count(NetsFilter::Rails),
            one_pin: count(NetsFilter::OnePin),
            unnamed: count(NetsFilter::Unnamed),
            classes,
            no_class: count(NetsFilter::NoClass),
        }
    }

    /// The groups by class, and the one the page is filtered by also when its last net is gone
    fn by_class(&self, current: Option<&NetsFilter>) -> Vec<(NetsFilter, usize)> {
        let classes = self.classes.iter();
        let mut groups: Vec<(NetsFilter, usize)> = classes
            .map(|(class, count)| (NetsFilter::Class(class.clone()), *count))
            .collect();
        if self.no_class > 0 {
            groups.push((NetsFilter::NoClass, self.no_class));
        }
        if let Some(filter) = current
            && matches!(filter, NetsFilter::Class(_) | NetsFilter::NoClass)
            && groups.iter().all(|(f, _)| f != filter)
        {
            groups.push((filter.clone(), 0));
        }
        groups
    }
}

/// Draws the page's panel
pub(crate) fn panel(ui: &mut Ui, session: &Session, out: &mut Vec<Request>) {
    let scope = session.focus().scope;
    let projects = session.workspace().projects();
    let filter = session.filters(&scope).nets;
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

fn show(ui: &mut Ui, page: Filtered<'_, NetsFilter>, groups: &Groups, out: &mut Vec<Request>) {
    let kinds = [
        (
            NetsFilter::Rails,
            ph::LIGHTNING,
            groups.rails,
            "The supply rails and the grounds",
        ),
        (
            NetsFilter::OnePin,
            ph::PLUG,
            groups.one_pin,
            "The nets with one component pin over all linked boards: pins left open, and nets that go nowhere",
        ),
        (
            NetsFilter::Unnamed,
            ph::QUESTION,
            groups.unnamed,
            "The nets no label and no power symbol names, unconnected pins among them",
        ),
    ];
    for (filter, icon, count, help) in kinds {
        let group = Group {
            icon: icon.into(),
            filter,
            count: GroupCount::Known(count),
            help,
        };
        page.row(ui, group, out);
    }
    let gap = ui.tokens().space.m;
    ui.add_space(gap);
    ui.muted_label("By class");
    let classes = groups.by_class(page.current);
    if classes.is_empty() {
        ui.muted_label("The boards in scope have no nets.");
    }
    for (filter, count) in classes {
        let help = match &filter {
            NetsFilter::NoClass => {
                "The nets the design states no net class for. A netlist may not tell the classes."
            }
            _ => "The nets of this net class in the board tool",
        };
        let group = Group {
            icon: ph::TAG.into(),
            filter,
            count: GroupCount::Known(count),
            help,
        };
        page.row(ui, group, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use better_erc::workspace::{OpenSpec, Scope, Workspace, WorkspaceOptions};
    use std::path::Path;
    use std::time::Duration;

    const PATIENCE: Duration = Duration::from_secs(60);

    /// The nets of a test schematic
    fn nets(design: &str) -> Vec<NetRow> {
        let (workspace, _events) = Workspace::new(WorkspaceOptions {
            watch: false,
            ..WorkspaceOptions::default()
        });
        let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
        workspace.open(OpenSpec::new(
            sources.join(design).with_extension("kicad_sch"),
        ));
        assert!(workspace.wait_idle(PATIENCE));
        workspace.select(&Scope::Workspace).nets()
    }

    #[test]
    fn the_groups_count_the_nets_of_the_schematic() {
        // +3V3, +5V and GND; +5V has the pin U1.1 alone; the divider of R5 and R6 and the feedback net have no name
        let counted = Groups {
            rails: 3,
            one_pin: 1,
            unnamed: 2,
            classes: vec![("Default".to_owned(), 5)],
            no_class: 0,
        };
        assert_eq!(Groups::of(&nets("wire-11_unnamed_nets")), counted);
        // +3V3, +3V3_SENS, +5V_USB and GND; seven pins of U2 are left open
        let counted = Groups {
            rails: 4,
            one_pin: 7,
            unnamed: 7,
            classes: vec![("Default".to_owned(), 16)],
            no_class: 0,
        };
        assert_eq!(Groups::of(&nets("i2c-11_device_off_on_live_bus")), counted);
    }

    #[test]
    fn a_design_without_nets_has_empty_groups() {
        let groups = Groups::of(&[]);
        assert_eq!(groups, Groups::default());
        assert!(groups.by_class(None).is_empty());
    }

    #[test]
    fn classes_are_in_natural_order_and_a_net_without_one_is_counted_apart() {
        let mut nets = nets("wire-11_unnamed_nets");
        let classes = [Some("Pair10"), Some("Pair2"), None, Some("Pair10"), None];
        assert_eq!(nets.len(), classes.len());
        for (net, class) in nets.iter_mut().zip(classes) {
            net.class = class.map(str::to_owned);
        }
        let class = |name: &str| NetsFilter::Class(name.to_owned());
        let groups = Groups::of(&nets);
        let mut listed = vec![
            (class("Pair2"), 1),
            (class("Pair10"), 2),
            (NetsFilter::NoClass, 2),
        ];
        assert_eq!(groups.by_class(None), listed);
        assert_eq!(groups.by_class(Some(&class("Pair2"))), listed);
        assert_eq!(groups.by_class(Some(&NetsFilter::OnePin)), listed);
        // The filter's class stays when its last net is gone, so that a click can clear it
        listed.push((class("Gone"), 0));
        assert_eq!(groups.by_class(Some(&class("Gone"))), listed);
    }
}

//! The pages of the left panel: one per view, each with tiles of its own, so a person can put other views beside it.

use crate::session::{Query, Session};
use crate::summary::{count, counts_in_words, worst};
use crate::views::{
    BoardsView, BusesView, CalcView, FindingsView, McuView, NetsView, PartsView, PowerView,
    TraceView,
};
use better_erc::workspace::query::FindingCounts;
use better_erc::workspace::{FindingFilter, GroupBy, Selection};
use egui::Ui;
use ve_app::Layout;
use ve_app::ShellOptions;
use ve_app::prelude::Widget;
use ve_app::ve_shell::Tab;
use ve_basics::actions::Action;
use ve_theme::icons::ph;
use ve_theme::{EmptyAction, EmptyState};

/// The title of the left panel
pub(crate) const TITLE: &str = "Pages";

const SHOW: &str = "show";

/// A page of the left panel
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Findings,
    Parts,
    Nets,
    Power,
    Boards,
    Buses,
    Trace,
    Mcu,
    Calc,
}

/// What the app shows of a page
struct About {
    /// The page's id in the saved layout
    key: &'static str,
    title: &'static str,
    icon: &'static str,
    /// What the page answers
    summary: &'static str,
    action: &'static str,
    keys: &'static [&'static str],
}

impl Page {
    /// Every page in the panel's order; the first shows in a fresh layout
    pub const ALL: [Page; 9] = [
        Page::Findings,
        Page::Parts,
        Page::Nets,
        Page::Power,
        Page::Boards,
        Page::Buses,
        Page::Trace,
        Page::Mcu,
        Page::Calc,
    ];

    const fn about(self) -> About {
        match self {
            Page::Findings => About {
                key: "findings",
                title: "Findings",
                icon: ph::LIST_CHECKS,
                summary: "What the checks found, with the fix",
                action: "page.findings",
                keys: &["Ctrl+1"],
            },
            Page::Parts => About {
                key: "parts",
                title: "Parts",
                icon: ph::PUZZLE_PIECE,
                summary: "Every part with its value, order code, footprint and supply",
                action: "page.parts",
                keys: &["Ctrl+2"],
            },
            Page::Nets => About {
                key: "nets",
                title: "Nets",
                icon: ph::GRAPH,
                summary: "Every net with its voltage, supply and class",
                action: "page.nets",
                keys: &["Ctrl+3"],
            },
            Page::Power => About {
                key: "power",
                title: "Power",
                icon: ph::LIGHTNING,
                summary: "Sources, converters, rails and loads, and what a power state switches off",
                action: "page.power",
                keys: &["Ctrl+4"],
            },
            Page::Boards => About {
                key: "boards",
                title: "Boards",
                icon: ph::PLUGS_CONNECTED,
                summary: "The linked boards and the pins that meet at each connector",
                action: "page.boards",
                keys: &["Ctrl+5"],
            },
            Page::Buses => About {
                key: "buses",
                title: "Buses",
                icon: ph::SHARE_NETWORK,
                summary: "I2C buses with their addresses and pull-ups, and the other interfaces",
                action: "page.buses",
                keys: &["Ctrl+6"],
            },
            Page::Trace => About {
                key: "trace",
                title: "Trace",
                icon: ph::PATH,
                summary: "The selected net or pin, followed through parts and boards to its ends",
                action: "page.trace",
                keys: &["Ctrl+7"],
            },
            Page::Mcu => About {
                key: "mcu",
                title: "MCU pins",
                icon: ph::CPU,
                summary: "Every controller pin with its function, reset state, pulls and conflicts",
                action: "page.mcu",
                keys: &["Ctrl+8"],
            },
            Page::Calc => About {
                key: "calc",
                title: "Calculations",
                icon: ph::CALCULATOR,
                summary: "What the circuits do in figures: divider voltages and more, with tolerances",
                action: "page.calc",
                keys: &["Ctrl+9"],
            },
        }
    }

    /// The page's id
    pub const fn key(self) -> &'static str {
        self.about().key
    }

    /// The page's name in the panel and the View menu
    pub const fn title(self) -> &'static str {
        self.about().title
    }

    /// The page the action `id` shows
    pub(crate) fn of_action(id: &str) -> Option<Page> {
        Page::ALL.into_iter().find(|p| p.about().action == id)
    }

    /// The view the page is for
    pub(crate) fn view(self) -> Box<dyn Widget> {
        match self {
            Page::Findings => Box::<FindingsView>::default(),
            Page::Parts => Box::<PartsView>::default(),
            Page::Nets => Box::<NetsView>::default(),
            Page::Power => Box::<PowerView>::default(),
            Page::Boards => Box::<BoardsView>::default(),
            Page::Buses => Box::<BusesView>::default(),
            Page::Trace => Box::<TraceView>::default(),
            Page::Mcu => Box::<McuView>::default(),
            Page::Calc => Box::<CalcView>::default(),
        }
    }
}

/// The View menu's actions that show the pages
pub(crate) fn actions() -> impl Iterator<Item = Action> {
    Page::ALL.into_iter().zip(1..).map(|(page, order)| {
        let about = page.about();
        Action::new(about.action, about.title)
            .group("View")
            .order(order)
            .keys(about.keys)
            .help(about.summary)
    })
}

/// A fresh layout: each page with its view
pub(crate) fn layouts(options: ShellOptions) -> ShellOptions {
    Page::ALL.into_iter().fold(options, |options, page| {
        options.page_layout(page.key(), move || Layout::tabs_of(vec![page.view()]))
    })
}

/// The findings of the shared scope, counted
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct CountsQuery;

impl Query for CountsQuery {
    type Answer = Option<FindingCounts>;

    /// `None` when no project of the scope could be checked
    fn run(&self, on: &Selection) -> Option<FindingCounts> {
        if !on.projects.iter().any(|p| p.snapshot.run.is_ok()) {
            return None;
        }
        let groups = on.findings(&FindingFilter::default(), GroupBy::Check);
        Some(count(groups.iter().flat_map(|g| &g.findings)))
    }
}

/// The pages as places of the shell; one whose views are all closed draws [`empty`]
pub(crate) fn places(session: &Session, is_empty: impl Fn(&str) -> bool) -> Vec<Tab> {
    let counts = session.ask(&session.focus().scope, &CountsQuery);
    let counts = counts.value.as_deref().copied().flatten();
    let place = |page: Page| {
        let about = page.about();
        let tab = Tab::new(about.key, about.icon, about.title);
        let tab =
            match counts {
                Some(counts) if page == Page::Findings => tab
                    .light(worst(&counts))
                    .summary(format!("{}: {}", about.summary, counts_in_words(&counts))),
                _ => tab.summary(about.summary),
            };
        if is_empty(about.key) { tab } else { tab.body() }
    };
    Page::ALL.into_iter().map(place).collect()
}

/// Draws the page `key` when all its views are closed; whether the person wants its view back
pub(crate) fn empty(ui: &mut Ui, key: &str) -> Option<Page> {
    let page = Page::ALL.into_iter().find(|p| p.key() == key)?;
    let show = format!("Show {}", page.title());
    let shown = EmptyState::new("Every view of this page is closed")
        .text(page.about().summary)
        .action(EmptyAction::new(SHOW, show, "Opens the page's view again"))
        .show(ui);
    shown.clicked.map(|_| page)
}

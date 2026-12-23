//! The pages of the left panel: one per view, each with tiles of its own, so a person can put other views beside it.

use crate::session::{Query, Request, Session};
use crate::summary::{count, counts_in_words, worst};
use crate::views::{
    BoardsView, BusesView, CalcView, CompareView, FindingsView, McuView, NetsView, PartsView,
    PowerView, ReviewView, TraceView,
};
use crate::views::{boards, buses, compare, findings, mcu, nets, parts, power, review};
use better_erc::workspace::query::FindingCounts;
use better_erc::workspace::{FindingFilter, GroupBy, Selection};
use egui::Ui;
use ve_app::Layout;
use ve_app::ShellOptions;
use ve_app::prelude::Widget;
use ve_app::ve_shell::Tab;
use ve_basics::actions::Action;
use ve_theme::icons::ph;
use ve_theme::menu::LinkButton;
use ve_theme::{EmptyAction, EmptyState, UiExt};

/// The title of the left panel
pub(crate) const TITLE: &str = "Pages";

const SHOW: &str = "show";

/// The id of the View menu's action that shows the panels of the pages or the list of their names
pub(crate) const PANEL: &str = "page.panel";

/// The action's place in the View menu: after the pages, before the shell's own panels
const PANEL_ORDER: i32 = 19;

/// Draws the panel of a page: what it asks for goes into the requests
type DrawPanel = fn(&mut Ui, &Session, &mut Vec<Request>);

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
    Compare,
    Review,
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
    pub const ALL: [Page; 11] = [
        Page::Findings,
        Page::Parts,
        Page::Nets,
        Page::Power,
        Page::Boards,
        Page::Buses,
        Page::Trace,
        Page::Mcu,
        Page::Calc,
        Page::Compare,
        Page::Review,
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
            Page::Compare => About {
                key: "compare",
                title: "Compare",
                icon: ph::GIT_DIFF,
                summary: "The nets, parts and BOM lines that changed since another revision",
                action: "page.compare",
                keys: &[],
            },
            Page::Review => About {
                key: "review",
                title: "Review",
                icon: ph::SEAL_CHECK,
                summary: "Each net and part to approve, reject or comment",
                action: "page.review",
                keys: &[],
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
            Page::Compare => Box::<CompareView>::default(),
            Page::Review => Box::<ReviewView>::default(),
        }
    }

    /// What draws the page's own left panel; `None` for a page without one, which shows the list of the pages
    fn panel(self) -> Option<DrawPanel> {
        match self {
            Page::Findings => Some(findings::panel::panel),
            Page::Parts => Some(parts::panel::panel),
            Page::Nets => Some(nets::panel::panel),
            Page::Power => Some(power::panel::panel),
            Page::Boards => Some(boards::panel::panel),
            Page::Buses => Some(buses::panel::panel),
            Page::Mcu => Some(mcu::panel::panel),
            Page::Compare => Some(compare::panel::panel),
            Page::Review => Some(review::panel::panel),
            Page::Calc | Page::Trace => None,
        }
    }

    /// The page with this id
    fn of_key(key: &str) -> Option<Page> {
        Page::ALL.into_iter().find(|p| p.key() == key)
    }
}

/// The View menu's actions that show the pages, and the one that shows their panels
pub(crate) fn actions() -> impl Iterator<Item = Action> {
    let panel = Action::new(PANEL, "Page panel")
        .group("View")
        .order(PANEL_ORDER)
        .toggle()
        .keys(&["Ctrl+B"])
        .help("Show the groups of the page in the left panel; off, the names of the pages");
    let pages = Page::ALL.into_iter().zip(1..).map(|(page, order)| {
        let about = page.about();
        Action::new(about.action, about.title)
            .group("View")
            .order(order)
            .keys(about.keys)
            .help(about.summary)
    });
    pages.chain([panel])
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

/// The pages as places of the shell while the page `front` shows; one whose views are all closed draws [`empty`].
///
/// With a panel to show the shell draws the pages as a rail of icons beside it, else as a list with their names.
pub(crate) fn places(session: &Session, front: &str, is_empty: impl Fn(&str) -> bool) -> Vec<Tab> {
    let has_panel = Page::of_key(front).is_some_and(|p| p.panel().is_some());
    let shows_panel = has_panel && session.shows_page_panel();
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
        let tab = match page.panel() {
            Some(_) if shows_panel => tab.panel(about.title),
            _ => tab,
        };
        if is_empty(about.key) { tab } else { tab.body() }
    };
    Page::ALL.into_iter().map(place).collect()
}

/// Draws the left panel of the page `key`, under a button that brings the names of the pages
pub(crate) fn panel(ui: &mut Ui, session: &Session, key: &str, out: &mut Vec<Request>) {
    let Some(draw) = Page::of_key(key).and_then(Page::panel) else {
        return;
    };
    let names = ui.add(LinkButton::new("Page names")).on_hover_text(
        "Show the pages with their names in place of this panel. Ctrl+B or View > Page panel brings it back.",
    );
    if names.clicked() {
        out.push(Request::ShowPagePanel(false));
    }
    let gap = ui.tokens().space.s;
    ui.add_space(gap);
    // The page itself says what opens a project
    if session.workspace().projects().is_empty() {
        ui.muted_label("The page's groups show here once a project is open");
        return;
    }
    ui.push_id(key, |ui| draw(ui, session, out));
}

/// Draws the page `key` when all its views are closed; whether the person wants its view back
pub(crate) fn empty(ui: &mut Ui, key: &str) -> Option<Page> {
    let page = Page::of_key(key)?;
    let show = format!("Show {}", page.title());
    let shown = EmptyState::new("Every view of this page is closed")
        .text(page.about().summary)
        .action(EmptyAction::new(SHOW, show, "Opens the page's view again"))
        .show(ui);
    shown.clicked.map(|_| page)
}

//! Every icon on the pages comes from the icon font: the text fonts have logos at the same code points.
//! Tests of the pages look at what only shows after a click.

use crate::support::{app, options, schematic, wrong_icons};
use better_erc_app::views::{
    BoardsView, BusesView, CompareView, FindingsView, NetsView, PartsView, PowerView, ReviewView,
};
use ve_app::Layout;

const DESIGN: &str = "i2c-11_device_off_on_live_bus";

type MakeLayout = fn() -> Layout;

#[test]
fn icons_come_from_the_icon_font() {
    let views: [(&str, MakeLayout); 8] = [
        ("findings", || {
            Layout::tabs_of(vec![Box::<FindingsView>::default()])
        }),
        ("parts", || {
            Layout::tabs_of(vec![Box::<PartsView>::default()])
        }),
        ("nets", || Layout::tabs_of(vec![Box::<NetsView>::default()])),
        ("power", || {
            Layout::tabs_of(vec![Box::<PowerView>::default()])
        }),
        ("boards", || {
            Layout::tabs_of(vec![Box::<BoardsView>::default()])
        }),
        ("buses", || {
            Layout::tabs_of(vec![Box::<BusesView>::default()])
        }),
        ("compare", || {
            Layout::tabs_of(vec![Box::<CompareView>::default()])
        }),
        ("review", || {
            Layout::tabs_of(vec![Box::<ReviewView>::default()])
        }),
    ];
    let mut wrong = Vec::new();
    for (name, view) in views {
        let mut h = app(options(vec![schematic(DESIGN)], view));
        wrong.extend(
            wrong_icons(&mut h)
                .into_iter()
                .map(|w| format!("{name}: {w}")),
        );
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

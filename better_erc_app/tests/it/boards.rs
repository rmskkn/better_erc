//! The Boards view on test schematics with linked boards.

use crate::support::{app, options, schematic, settle};
use better_erc_app::BetterErcApp;
use better_erc_app::views::BoardsView;
use egui::{Event, Modifiers, PointerButton, Pos2, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_app::Layout;

/// A header drawn mirrored and one without a key
const TWO_LINKS: &str = "conn-13_mirrored_mezzanine";
const USB_C: &str = "conn-13_usb_c_flipped";

fn boards_view() -> Layout {
    Layout::tabs_of(vec![Box::<BoardsView>::default()])
}

/// The view on a test schematic that has a directory of its own
fn boards(design: &str) -> Harness<'static, BetterErcApp> {
    let path = schematic(&format!("{design}/{design}"));
    app(options(vec![path], boards_view))
}

fn click(h: &mut Harness<'static, BetterErcApp>, at: Pos2) {
    h.event(Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run_steps(1);
    }
    settle(h);
}

/// Clicks down the left side of the board `far`, where the edges end, until `title` heads the pins
fn open_link(h: &mut Harness<'static, BetterErcApp>, far: &str, title: &str) {
    let node = h.get_by_label(far).rect();
    for step in 0..40 {
        if h.query_by_label(title).is_some() {
            return;
        }
        click(h, pos2(node.left() - 6.0, node.top() + 3.0 * step as f32));
    }
    panic!("no edge at the left of {far} opens {title}");
}

fn selected(h: &Harness<'static, BetterErcApp>) -> Vec<String> {
    let focus = h.state().session().focus();
    focus.selection.iter().map(|i| i.to_string()).collect()
}

#[test]
fn linked_boards_show_with_the_pins_that_clash() {
    let mut h = boards(TWO_LINKS);
    h.get_by_label("3 boards, 2 links");
    h.snapshot("boards");
}

#[test]
fn a_flipped_usb_c_plug_shows_which_net_lands_where() {
    let mut h = boards(USB_C);
    h.get_by_label("no clash");
    h.get_by_label_contains("plug flipped").click();
    settle(&mut h);
    assert!(h.query_by_label("no clash").is_none());
    h.snapshot("boards_plug_flipped");
}

#[test]
fn a_click_on_a_link_opens_its_pins_and_selects_its_connectors() {
    let mut h = boards(TWO_LINKS);
    open_link(&mut h, "fan", &format!("{TWO_LINKS} J2 – fan P1"));
    let selected = selected(&h);
    assert_eq!(selected.len(), 2, "{selected:?}");
    assert!(
        selected.iter().any(|s| s.ends_with(":fan/P1")),
        "{selected:?}"
    );
}

#[test]
fn a_click_on_a_board_selects_it() {
    let mut h = boards(TWO_LINKS);
    h.get_by_label("fan").click();
    settle(&mut h);
    assert_eq!(selected(&h), [format!("{TWO_LINKS}:fan")]);
}

#[test]
fn a_click_on_a_net_of_the_other_board_selects_it_on_both() {
    let mut h = boards("i2c-1_pull_ups_on_linked_board");
    h.get_all_by_label("+3V3").last().unwrap().click();
    settle(&mut h);
    let selected = selected(&h);
    assert_eq!(selected.len(), 2, "{selected:?}");
}

#[test]
fn needles_are_one_link() {
    let mut h = boards("test-8_pogo_needles");
    h.get_by_label("2 boards, 1 link");
    h.snapshot("boards_needles");
}

#[test]
fn a_project_without_links_says_how_to_link() {
    let mut h = app(options(
        vec![schematic("i2c-11_device_off_on_live_bus")],
        boards_view,
    ));
    h.get_by_label("No linked boards");
    h.snapshot("boards_no_links");
}

#[test]
fn nothing_open_says_so() {
    let h = app(options(Vec::new(), boards_view));
    h.get_by_label("No project is open");
}

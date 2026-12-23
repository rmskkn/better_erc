//! The Boards view on test schematics with linked boards.

use crate::support::{app, copy, options, schematic, settle, settle_until};
use better_erc_app::BetterErcApp;
use better_erc_app::views::BoardsView;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::path::{Path, PathBuf};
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

/// A host with a free connector, J2, beside the one its sensor board is plugged into
const ONE_FREE: &str = "i2c-1_pull_ups_on_linked_board";
const LINK: &str = "Link boards";

/// The Boards page with its panel; the last of `paths` is in front
fn page(paths: Vec<PathBuf>) -> Harness<'static, BetterErcApp> {
    let mut options = options(paths, boards_view);
    options.shell = options.shell.slot_panels(true, false);
    let mut h = app(options);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num5);
    settle(&mut h);
    h
}

fn in_dir(design: &str) -> PathBuf {
    schematic(&format!("{design}/{design}"))
}

/// Points at the panel's row of a board: of all that has its name, the one furthest left
fn row(h: &Harness<'static, BetterErcApp>, board: &str) -> Pos2 {
    let named = h.get_all_by_label(board).map(|n| n.rect());
    let row = named.min_by(|a, b| a.left().total_cmp(&b.left()));
    row.unwrap().center()
}

/// Puts the pointer on a row, for what its hover says
fn point_at(h: &mut Harness<'static, BetterErcApp>, board: &str) {
    let at = row(h, board);
    h.event(Event::PointerMoved(at));
    h.run();
}

fn filtered(h: &Harness<'static, BetterErcApp>) -> Option<String> {
    let session = h.state().session();
    let filter = session.filters(&session.focus().scope).boards;
    filter.map(|f| f.0.name)
}

/// Whether the form's button is off, with the pointer on it for the reason
fn is_link_off(h: &mut Harness<'static, BetterErcApp>) -> bool {
    let button = h.get_by_label(LINK);
    let is_off = button.accesskit_node().is_disabled();
    button.hover();
    h.run();
    is_off
}

#[test]
fn the_panel_lists_the_boards_with_their_links() {
    let mut h = page(vec![in_dir(TWO_LINKS)]);
    h.snapshot("boards_panel");
    // The header J1 meets the mezzanine, J2 the fan
    for (board, links) in [
        (TWO_LINKS, "J1 to P1 of mezz\nJ2 to P1 of fan"),
        ("fan", "P1 to J2 of conn-13_mirrored_mezzanine"),
        ("mezz", "P1 to J1 of conn-13_mirrored_mezzanine"),
    ] {
        point_at(&mut h, board);
        h.get_by_label(links);
    }
}

#[test]
fn a_click_on_a_board_of_the_panel_shows_its_links() {
    let mut h = page(vec![in_dir(TWO_LINKS)]);
    let at = row(&h, "fan");
    click(&mut h, at);
    assert_eq!(filtered(&h).as_deref(), Some("fan"));
    h.get_by_label("2 boards, 1 link");
    let at = row(&h, "fan");
    click(&mut h, at);
    assert_eq!(filtered(&h), None);
    h.get_by_label("3 boards, 2 links");
}

#[test]
fn a_board_without_links_still_takes_a_click() {
    let name = "i2c-11_device_off_on_live_bus";
    let mut h = page(vec![schematic(name)]);
    point_at(&mut h, name);
    h.get_by_label("No other board is linked to it");
    let at = row(&h, name);
    click(&mut h, at);
    assert_eq!(filtered(&h).as_deref(), Some(name));
}

#[test]
fn a_link_that_could_not_be_made_leaves_the_number_unknown() {
    let project_file = "[internals.sensor]\nschematic = \"boards/sensor.kicad_sch\"\n\n\
                        [parts.J2]\ninternals = \"sensor:J9\"\n";
    let name = format!("{ONE_FREE}/{ONE_FREE}");
    let mut h = page(vec![copy(&name, "boards-no-header", project_file)]);
    point_at(&mut h, ONE_FREE);
    h.get_by_label_contains("How many is not known: J2 (sensor:J9)");
}

#[test]
fn the_panel_without_a_project_says_so() {
    let h = page(Vec::new());
    assert!(h.query_all_by_label("No project is open").count() > 0);
    assert!(h.query_by_label(LINK).is_none());
}

/// A copy of the host in front of the fan board, both in directories of their own; and the host's project file
fn two_projects(scratch: &str) -> (Harness<'static, BetterErcApp>, PathBuf) {
    let fan = format!("{TWO_LINKS}/boards/fan");
    let fan = copy(&fan, &format!("{scratch}-fan"), "");
    let host = copy(&format!("{ONE_FREE}/{ONE_FREE}"), scratch, "");
    let file = host.with_extension("berc.toml");
    (page(vec![fan, host]), file)
}

fn read(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap()
}

#[test]
fn a_connector_is_linked_to_one_of_another_open_project() {
    let (mut h, file) = two_projects("boards-link");
    h.get_by_label("2 boards, 1 link");
    // The only other project, and the only free connector on either side
    h.get_by_value("fan");
    h.snapshot("boards_panel_link");
    let before = read(&file);
    h.get_by_label(LINK).click();
    settle_until(&mut h, "the link", |h| {
        h.query_by_label("3 boards, 2 links").is_some()
    });
    let after = read(&file);
    let added = after.strip_prefix(&before).expect("the rest stays").trim();
    assert_eq!(
        added,
        "[internals.fan]\nschematic = \"../boards-link-fan/fan.kicad_sch\"\n\n\
         [parts.J2]\ninternals = \"fan:P1\""
    );
    // Both ends are taken now
    assert!(is_link_off(&mut h));
    h.get_by_label_contains(&format!("No connector of {ONE_FREE} is free"));
}

#[test]
fn a_link_into_a_file_that_changed_is_refused_with_the_reason() {
    let (mut h, file) = two_projects("boards-link-changed");
    std::fs::write(&file, "# new\n").unwrap();
    h.get_by_label(LINK).click();
    settle_until(&mut h, "the message", |h| {
        h.query_by_label_contains("changed since it was read")
            .is_some()
    });
    assert_eq!(read(&file), "# new\n");
}

#[test]
fn a_link_needs_a_second_open_project() {
    let mut h = page(vec![in_dir(ONE_FREE)]);
    assert!(is_link_off(&mut h));
    h.get_by_label_contains("Open the other design too");
}

#[test]
fn a_connector_that_is_plugged_in_is_not_offered_again() {
    let sensor = schematic(&format!("{ONE_FREE}/boards/sensor"));
    let mut h = page(vec![sensor, in_dir(ONE_FREE)]);
    // Its only connector is where the host's J1 goes
    assert!(is_link_off(&mut h));
    h.get_by_label_contains("No connector of sensor is free");
}

#[test]
fn a_board_that_the_project_file_names_another_way_is_not_linked_twice() {
    let host = format!("{ONE_FREE}/{ONE_FREE}");
    // A path of its own form, a key the form would not choose, and a part that names no connector
    for (at, (key, path, internals)) in [
        ("schematic", "../DIR/./fan.kicad_sch", "fan:P1"),
        ("project", "../DIR", "fan:P1"),
        ("project", "../DIR/", "fan"),
    ]
    .into_iter()
    .enumerate()
    {
        let scratch = format!("boards-named-{at}");
        let fan = copy(
            &format!("{TWO_LINKS}/boards/fan"),
            &format!("{scratch}-fan"),
            "",
        );
        std::fs::write(fan.with_extension("kicad_pro"), "{}").unwrap();
        // Of the directory's boards only the fan is a project
        let path = path.replace("DIR", &format!("{scratch}-fan"));
        let text = format!(
            "[internals.fan]\n{key} = \"{path}\"\n\n[parts.J1]\ninternals = \"{internals}\"\n"
        );
        let host = copy(&host, &scratch, &text);
        let mut h = page(vec![fan.with_extension("kicad_pro"), host]);
        assert!(is_link_off(&mut h), "{key} {path}");
        // J2 of the host is free
        h.get_by_label_contains("No connector of fan is free");
    }
}

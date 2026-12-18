//! The SpaceMouse in the review driven as a person would, through a fake spacenavd on a socket of the test's own
//! (never the host's spacenavd or settings file): the puck pans the page and moves the footprint at the same
//! screen speed at every zoom and zooms about the pointer, a tap and a held button's ring do the canvas' actions,
//! every slot names its action and key, and the calibrate step stops both while it measures.
//!
//! Time is the harness's own (0.05 s a frame). The client reads the socket on its own thread, so before a frame
//! the test waits until the client holds what was sent (its axes, its held buttons): the frame then sees all of
//! it at once, whatever the host's load.

#![cfg(unix)]

use super::super::tests::{datasheet, footprint};
use super::*;
use egui::{pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::time::{Duration, Instant};
use ve_spacemouse::{FakeSpacenavd, Mapping, SpaceMouse};

const GUARD: Duration = Duration::from_secs(10);
const DT: f32 = 0.05;

/// A folder and a socket path of this test's own
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("berc-fp-puck-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A review tab whose SpaceMouse is the fake on `socket`, the fake connected
fn harness(socket: &Path, fake: &FakeSpacenavd) -> Harness<'static, FootprintReview> {
    let settings = FootprintReviewSettings {
        font_dirs: Vec::new(),
        library_search: Vec::new(),
        library_name: Vec::new(),
        ..Default::default()
    };
    let mut review = FootprintReview::with(settings, Arc::new(|_: &str| {}));
    review.rt.puck.socket = Some(socket.to_path_buf());
    let mut cx = Context::new();
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 900.0))
        .with_step_dt(DT)
        .build_ui_state(
            move |ui, state: &mut FootprintReview| state.ui(ui, &mut cx, Id::new("fp puck")),
            review,
        );
    h.step();
    assert!(fake.wait_for_clients(1, GUARD), "the tab never connected");
    h
}

/// The footprint alone and the test datasheet open
fn open(h: &mut Harness<'static, FootprintReview>, dir: &Path) {
    let ctx = h.ctx.clone();
    let pdf = datasheet(dir);
    h.state_mut().open_path(&ctx, &footprint());
    h.state_mut().open_datasheet(&ctx, &pdf);
    h.state_mut().rt.pdf.as_mut().unwrap().wait_idle(&ctx);
    h.step();
    h.step();
    assert!(!h.state().rt.items.is_empty());
}

fn mouse<'a>(h: &'a Harness<'static, FootprintReview>) -> &'a SpaceMouse {
    h.state().rt.puck.mouse.as_ref().expect("the client runs")
}

/// Waits (real time, for the client's thread) until `cond` holds of the client
fn until(h: &Harness<'static, FootprintReview>, what: &str, cond: impl Fn(&SpaceMouse) -> bool) {
    let deadline = Instant::now() + GUARD;
    while !cond(mouse(h)) {
        assert!(Instant::now() < deadline, "never happened: {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// The puck held at `axes`, then one frame. A deflection the client holds already is not sent again: the wait is
/// on the client's axes, which a repeat leaves as they are, so its event would arrive in some later frame
fn push(h: &mut Harness<'static, FootprintReview>, fake: &FakeSpacenavd, axes: [i32; 6]) {
    if mouse(h).axes() != axes {
        fake.send(Event::motion(axes));
        until(h, "the motion arrived", |m| m.axes() == axes);
    }
    h.step();
}

/// A button down or up, then one frame
fn button(h: &mut Harness<'static, FootprintReview>, fake: &FakeSpacenavd, n: i32, down: bool) {
    fake.send(Event::button(n, down));
    until(h, "the button arrived", |m| m.held().contains(&n) == down);
    h.step();
}

/// The screen points a full push moves the content in a frame, by the default mapping
fn full_push_step() -> f32 {
    Mapping::default().speed.pan * DT
}

#[test]
fn the_puck_pans_the_page_and_moves_the_footprint_at_one_screen_speed() {
    let dir = scratch("pan");
    let socket = dir.join("spnav.sock");
    let fake = FakeSpacenavd::start(&socket).unwrap();
    let mut h = harness(&socket, &fake);
    open(&mut h, &dir);
    let full = Mapping::default().full_scale as i32;
    let step = full_push_step();
    // The page follows the hand: slide right, the page moves right by the same screen points at every zoom
    for zoom in [1.0, 8.0, 0.25] {
        h.state_mut().zoom = zoom;
        let before = h.state().pan;
        push(&mut h, &fake, [full, 0, 0, 0, 0, 0]);
        let after = h.state().pan;
        assert!(
            (after[0] - before[0] - step).abs() < 0.01 && after[1] == before[1],
            "zoom {zoom}: {before:?} → {after:?}, want +{step}"
        );
    }
    // Lift up: the page moves up
    let before = h.state().pan;
    push(&mut h, &fake, [0, full, 0, 0, 0, 0]);
    assert!((h.state().pan[1] - (before[1] - step)).abs() < 0.01);
    // At rest nothing moves
    push(&mut h, &fake, [0; 6]);
    let rest = h.state().pan;
    h.step();
    assert_eq!(h.state().pan, rest);
    // The footprint instead: the same screen speed, in page points by the zoom; the page stays (its centre free of
    // the drawing's lines, VIEW-35)
    h.state_mut().puck = PuckMoves::Footprint;
    h.state_mut().centre_snap = Some(false);
    for zoom in [1.0, 4.0] {
        h.state_mut().zoom = zoom;
        let (pan, origin) = (h.state().pan, h.state().place.origin);
        push(&mut h, &fake, [full, 0, 0, 0, 0, 0]);
        let st = h.state();
        assert_eq!(st.pan, pan);
        let moved = (st.place.origin[0] - origin[0]) * zoom;
        assert!(
            (moved - step).abs() < 0.01,
            "zoom {zoom}: {moved} screen points"
        );
    }
    push(&mut h, &fake, [0; 6]);
    // Pull towards you (raw z, the default's "grow"): the view zooms in about the pointer, the page point under it
    // stays
    let canvas = h.state().rt.canvas;
    let at = canvas.center() + vec2(120.0, -80.0);
    h.hover_at(at);
    h.step();
    let (zoom, under) = (h.state().zoom, h.state().to_page(canvas, at));
    push(&mut h, &fake, [0, 0, full, 0, 0, 0]);
    let st = h.state();
    let want = zoom * (Mapping::default().speed.zoom * DT).exp();
    assert!((st.zoom - want).abs() < 1e-4, "{} want {want}", st.zoom);
    let still = st.to_page(canvas, at);
    assert!(
        (still[0] - under[0]).abs() < 0.01 && (still[1] - under[1]).abs() < 0.01,
        "{under:?} → {still:?}"
    );
    push(&mut h, &fake, [0; 6]);
    // The client first, then the fake (its socket is in the folder)
    drop(h);
    drop(fake);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn taps_and_rings_do_the_canvas_actions() {
    let dir = scratch("pie");
    let socket = dir.join("spnav.sock");
    let fake = FakeSpacenavd::start(&socket).unwrap();
    let mut h = harness(&socket, &fake);
    open(&mut h, &dir);
    let canvas = h.state().rt.canvas;
    let (left, right) = {
        let b = Mapping::default().buttons;
        (b.left, b.right)
    };
    // A tap of the left button lays the ruler's first end at the pointer, a second tap its other end (level, well
    // above the drawing's lines, so neither snaps)
    let a = canvas.center() + vec2(-100.0, -250.0);
    let b = canvas.center() + vec2(100.0, -250.0);
    h.hover_at(a);
    h.step();
    let want_a = h.state().to_page(canvas, a);
    button(&mut h, &fake, left, true);
    button(&mut h, &fake, left, false);
    assert!(
        h.state().rt.ruler_placing,
        "the other end follows the pointer"
    );
    h.hover_at(b);
    h.step();
    let want_b = h.state().to_page(canvas, b);
    button(&mut h, &fake, left, true);
    button(&mut h, &fake, left, false);
    let st = h.state();
    assert!(!st.rt.ruler_placing);
    let [ra, rb] = st.ruler.expect("a ruler");
    for (got, want) in [(ra, want_a), (rb, want_b)] {
        assert!(
            (got[0] - want[0]).abs() < 1.0 && (got[1] - want[1]).abs() < 1.0,
            "{ra:?} {rb:?}, want {want_a:?} {want_b:?}"
        );
    }
    // A tap of the right one: the puck moves the footprint, again the page
    button(&mut h, &fake, right, true);
    button(&mut h, &fake, right, false);
    assert_eq!(h.state().puck, PuckMoves::Footprint);
    button(&mut h, &fake, right, true);
    button(&mut h, &fake, right, false);
    assert_eq!(h.state().puck, PuckMoves::Page);
    // Held: the right ring opens at the pointer; out through its top slice turns the footprint, and while still
    // held, back through the centre and out again turns it once more
    let o = canvas.center();
    h.hover_at(o);
    h.step();
    button(&mut h, &fake, right, true);
    for _ in 0..8 {
        h.step();
    }
    assert!(h.state().rt.puck.pie.is_open(), "the ring opened");
    // The ring as drawn: larger than the style's when the names need the room
    let (_, outer) = h.state().rt.puck.pie.radii().expect("open");
    for _ in 0..2 {
        for r in [60.0, 120.0, outer + 20.0] {
            h.hover_at(o - vec2(0.0, r));
            h.step();
        }
        h.hover_at(o);
        h.step();
    }
    assert_eq!(h.state().place.rotation, 180.0);
    button(&mut h, &fake, right, false);
    assert!(!h.state().rt.puck.pie.is_open());
    // Both held: Accept is disabled for a footprint alone (a preview), so crossing its slice does nothing
    button(&mut h, &fake, left, true);
    button(&mut h, &fake, right, true);
    for _ in 0..8 {
        h.step();
    }
    assert_eq!(
        h.state().rt.puck.pie.ring(),
        Some(ve_spacemouse::Ring::Both)
    );
    h.hover_at(o - vec2(0.0, outer + 20.0));
    h.step();
    assert_eq!(h.state().accept_blocker().as_deref(), Some(PREVIEW_WHY));
    assert!(h.state().rt.confirm.is_none());
    button(&mut h, &fake, left, false);
    button(&mut h, &fake, right, false);
    // The client first, then the fake (its socket is in the folder)
    drop(h);
    drop(fake);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Accept's reason for a footprint alone, shown under the ring while the pointer is on its slice
const PREVIEW_WHY: &str = "a footprint opened alone is a preview: there are no MPNs to review it for; pick it from a \
                           board's list or a symbol library";

/// Every slot names its action and its key (from the settings), and a disabled one says why
#[test]
fn every_slot_names_its_action_and_key() {
    let settings = FootprintReviewSettings {
        keys: crate::settings::Keys {
            rotate: "Space".into(),
            blink: "".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    let review = FootprintReview::with(settings, Arc::new(|_: &str| {}));
    let menu = review.pie_menu();
    let slots: Vec<_> = [menu.center_left.as_ref(), menu.center_right.as_ref()]
        .into_iter()
        .flatten()
        .chain(
            [&menu.ring_left, &menu.ring_right, &menu.ring_both]
                .into_iter()
                .flat_map(|r| r.iter().flatten()),
        )
        .collect();
    assert_eq!(slots.len(), 2 + 10 + 10 + 4);
    for s in &slots {
        let (name, key) = s.label.split_once(" · ").expect(&s.label);
        assert!(!name.is_empty() && !key.is_empty(), "{}", s.label);
        assert!(!s.icon.is_empty(), "{}", s.label);
        if let Some(why) = &s.disabled {
            assert!(why.len() > 10, "{}: {why}", s.label);
        }
    }
    let label = |a: Action| {
        slots
            .iter()
            .find(|s| s.action == a)
            .map(|s| s.label.clone())
            .unwrap()
    };
    assert_eq!(label(Action::Rotate), "Turn 90° · Space");
    assert_eq!(label(Action::Blink), "Blink · no key");
    assert_eq!(label(Action::Ruler), "Ruler · R");
    assert_eq!(label(Action::Accept), "Accept · A");
    assert_eq!(label(Action::ModelView), "Next model view · K");
    assert_eq!(label(Action::View3d), "3D model · 3");
    assert_eq!(
        label(Action::Mode(Tool::MeasureModel)),
        "Measure the model · O"
    );
    assert_eq!(label(Action::Mode(Tool::Move)), "Back to Move · M");
    assert_eq!(label(Action::Mode(Tool::MeasurePdf)), "Measure the PDF · E");
    assert_eq!(
        label(Action::Mode(Tool::MeasureFootprint)),
        "Measure the footprint · G"
    );
    // Nothing open: only what the puck moves can be done; the rest says why
    for s in &slots {
        assert_eq!(
            s.disabled.is_none(),
            s.action == Action::Puck,
            "{}",
            s.label
        );
    }
    let why = |a: Action| {
        slots
            .iter()
            .find(|s| s.action == a)
            .and_then(|s| s.disabled.clone())
            .unwrap()
    };
    assert_eq!(
        why(Action::Rotate),
        "No footprint shown: pick a symbol (left)"
    );
    assert_eq!(why(Action::FullWidth), "Open the datasheet first (left)");
    assert_eq!(
        why(Action::Mode(Tool::Move)),
        "In Move already: a press drags what is under it"
    );
    assert_eq!(
        why(Action::Accept),
        "pick a symbol first: its footprint and datasheet follow"
    );
}

/// Calibrate from the tab: while its window is open the puck and the buttons are measurements, not navigation or
/// menus; Cancel closes it. The mapping goes into the settings file, the rest of the file kept.
#[test]
fn calibrate_from_the_tab_and_the_mapping_saved() {
    let dir = scratch("calibrate");
    let socket = dir.join("spnav.sock");
    let fake = FakeSpacenavd::start(&socket).unwrap();
    let mut h = harness(&socket, &fake);
    // The section sits low in the panel: scrolled to first, the scroll settled, then opened
    h.get_by_label("SpaceMouse").scroll_to_me();
    for _ in 0..10 {
        h.step();
    }
    h.get_by_label("SpaceMouse").click();
    // The section opens over a few frames; a click lands once it is open
    for _ in 0..10 {
        h.step();
    }
    h.get_by_label("Calibrate…").click();
    h.step();
    h.step();
    // The window, not its heading of the same text
    h.get_by_role_and_label(egui::accesskit::Role::Window, "Calibrate the SpaceMouse");
    let full = Mapping::default().full_scale as i32;
    let pan = h.state().pan;
    push(&mut h, &fake, [full, 0, 0, 0, 0, 0]);
    push(&mut h, &fake, [0; 6]);
    assert_eq!(h.state().pan, pan, "no navigation while calibrating");
    let b = Mapping::default().buttons.right;
    button(&mut h, &fake, b, true);
    for _ in 0..8 {
        h.step();
    }
    assert!(
        !h.state().rt.puck.pie.is_open(),
        "no menu while calibrating"
    );
    button(&mut h, &fake, b, false);
    h.get_by_label("Cancel").click();
    h.step();
    assert!(!h.state().rt.puck.settings.calibrating());
    // The mapping into the shared spacemouse.toml (a folder of the test's own), not the app's settings file; Save to ~/.config writes the user's file (SPM-6)
    let user = dir.join("cfg/spacemouse.toml");
    h.state_mut().rt.puck.settings = ve_spacemouse::SettingsPanel::new(
        ve_spacemouse::Config::load_from(&dir, Some(user.clone())),
        ve_spacemouse::CalibrateSteps::TwoD,
    );
    let mut m = h.state().rt.puck.settings.mapping().clone();
    m.speed.pan = 3000.0;
    h.state_mut().rt.puck.settings.set_mapping(m.clone());
    h.step();
    h.get_by_label("Save to ~/.config").scroll_to_me();
    for _ in 0..10 {
        h.step();
    }
    h.get_by_label("Save to ~/.config").click();
    h.step();
    let again = ve_spacemouse::Config::load_from(&dir, Some(user.clone()));
    assert_eq!(again.mapping(), &m);
    assert!(
        h.state()
            .rt
            .puck
            .settings
            .note()
            .is_some_and(|n| n.starts_with("saved to")),
        "{:?}",
        h.state().rt.puck.settings.note()
    );
    // The client first, then the fake (its socket is in the folder)
    drop(h);
    drop(fake);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Move moves after the window lost focus with the puck turned or Ctrl held (round 8's "Move only turned the
/// model"): spacenavd stops sending to a window without focus, so the client keeps the last deflection, and a
/// Ctrl let go in another window never reaches this one. Neither may stay seen: while the window has no focus and
/// after it, until the puck reports again, it stands still, and a drag without Ctrl now moves, not turns
#[test]
fn a_lost_focus_leaves_no_turn_held() {
    let dir = scratch("focus");
    let socket = dir.join("spnav.sock");
    let fake = FakeSpacenavd::start(&socket).unwrap();
    let mut h = harness(&socket, &fake);
    open(&mut h, &dir);
    let st = h.state_mut();
    st.model_views.look = modelviews::ModelLook::Solid;
    st.rt.aim = super::grab::Grab::Solid;
    st.puck = PuckMoves::Footprint;
    st.rt.settings.model_snap.enabled = false;
    h.step();
    let full = Mapping::default().full_scale as i32;
    // The puck twisted: the model turns
    let turn0 = h.state().model_views.solid.turn;
    push(&mut h, &fake, [0, 0, 0, 0, 0, full]);
    push(&mut h, &fake, [0, 0, 0, 0, 0, full]);
    assert!(
        h.state().model_views.solid.turn.angle_between(turn0) > 1e-3,
        "the puck turns it"
    );
    // Focus goes elsewhere with the puck still twisted; the hand lets go there, so no rest event comes
    h.event(egui::Event::WindowFocused(false));
    h.step();
    h.event(egui::Event::WindowFocused(true));
    h.step();
    let held = h.state().model_views.solid.turn;
    for _ in 0..5 {
        h.step();
    }
    assert!(
        h.state().model_views.solid.turn.angle_between(held) < 1e-6,
        "the model keeps turning by a deflection from before the focus went"
    );
    // Ctrl held, the focus gone and back: Ctrl is let go elsewhere, so the drag moves the model, not turns it
    let ctrl = egui::Modifiers {
        command: true,
        ctrl: true,
        ..Default::default()
    };
    h.event(egui::Event::ModifiersChanged(ctrl));
    h.step();
    h.event(egui::Event::WindowFocused(false));
    h.step();
    h.event(egui::Event::WindowFocused(true));
    h.step();
    // A press on the footprint: it moves (the model, read from no file here, is nothing to pick), nothing turns
    let a = {
        let st = h.state();
        st.to_screen(st.rt.canvas, st.place.origin)
    };
    let before = (h.state().model_views.solid.turn, h.state().place.origin);
    h.hover_at(a);
    h.step();
    h.drag_at(a);
    h.step();
    for i in 1..=4 {
        h.hover_at(a + vec2(10.0 * i as f32, 0.0));
        h.step();
    }
    h.drop_at(a + vec2(40.0, 0.0));
    h.step();
    let st = h.state();
    assert!(
        st.model_views.solid.turn.angle_between(before.0) < 1e-6,
        "the drag turned the model"
    );
    assert!(
        (st.place.origin[0] - before.1[0] - 40.0 / st.zoom).abs() < 0.5,
        "the drag moves: {:?} → {:?}",
        before.1,
        st.place.origin
    );
    // The puck reports again, the pointer gone and last over the model: it turns the model again
    h.state_mut().rt.aim = super::grab::Grab::Solid;
    push(&mut h, &fake, [0, 0, 0, 0, 0, 0]);
    let rest = h.state().model_views.solid.turn;
    push(&mut h, &fake, [0, 0, 0, 0, 0, full]);
    assert!(
        h.state().model_views.solid.turn.angle_between(rest) > 1e-3,
        "the puck turns it again"
    );
    drop(h);
    drop(fake);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// VIEW-33: the puck drives one thing. On the page it pans the view and nothing on the page moves or turns, a twist
/// included; on a thing it drives what is under the pointer (as a drag picks it), else what the pointer was last
/// over, marked on the canvas, and the page stays; the thing is picked as the puck leaves rest and kept until it
/// rests again
#[test]
fn the_puck_drives_one_thing() {
    let dir = scratch("one");
    let socket = dir.join("spnav.sock");
    let fake = FakeSpacenavd::start(&socket).unwrap();
    let mut h = harness(&socket, &fake);
    open(&mut h, &dir);
    let st = h.state_mut();
    st.model_views.look = modelviews::ModelLook::Solid;
    st.rt.aim = super::grab::Grab::Solid;
    st.rt.settings.model_snap.enabled = false;
    h.step();
    let full = Mapping::default().full_scale as i32;
    let solid_origin = |h: &Harness<'static, FootprintReview>| {
        h.state()
            .model_views
            .solid
            .place
            .as_ref()
            .expect("placed in 3D")
            .origin
    };
    let snapshot = |h: &Harness<'static, FootprintReview>| {
        let st = h.state();
        (
            st.pan,
            st.place.origin,
            solid_origin(h),
            st.model_views.solid.turn,
        )
    };

    // On the page: a slide with a twist in it pans the view; the model neither turns nor moves
    let (pan0, fp0, model0, turn0) = snapshot(&h);
    push(&mut h, &fake, [full, 0, 0, 0, 0, full / 2]);
    push(&mut h, &fake, [full, 0, 0, 0, 0, full / 2]);
    let (pan1, fp1, model1, turn1) = snapshot(&h);
    assert!(pan1[0] > pan0[0], "the page pans: {pan0:?} → {pan1:?}");
    assert_eq!((fp1, model1), (fp0, model0), "nothing on the page moves");
    assert!(
        turn1.angle_between(turn0) < 1e-6,
        "the model turned with the page"
    );
    push(&mut h, &fake, [0; 6]);

    // On a thing, the pointer off the canvas and last over the 3D model: the model moves and turns; the page stays
    h.state_mut().puck = PuckMoves::Footprint;
    h.hover_at(pos2(1.0, 1.0));
    h.step();
    let (pan0, fp0, model0, turn0) = snapshot(&h);
    push(&mut h, &fake, [full, 0, 0, 0, 0, full / 2]);
    push(&mut h, &fake, [full, 0, 0, 0, 0, full / 2]);
    let (pan1, fp1, model1, turn1) = snapshot(&h);
    assert_eq!(pan1, pan0, "the page stays");
    assert_eq!(fp1, fp0, "the footprint stays");
    assert!(
        model1[0] > model0[0],
        "the model moves: {model0:?} → {model1:?}"
    );
    assert!(turn1.angle_between(turn0) > 1e-3, "the model turns");
    push(&mut h, &fake, [0; 6]);

    // The pointer on the footprint: the footprint moves, as a drag there would, and keeps moving after it left
    // the pointer; the model stays
    let at = {
        let st = h.state();
        st.to_screen(st.rt.canvas, st.place.origin)
    };
    h.hover_at(at);
    h.step();
    let (pan0, fp0, model0, turn0) = snapshot(&h);
    for _ in 0..30 {
        push(&mut h, &fake, [full, 0, 0, 0, 0, full / 2]);
    }
    let (pan1, fp1, model1, turn1) = snapshot(&h);
    assert_eq!(pan1, pan0, "the page stays");
    assert_eq!(model1, model0, "the model stays");
    assert!(turn1.angle_between(turn0) < 1e-6, "the model turned");
    let moved = (fp1[0] - fp0[0]) * h.state().zoom;
    assert!(
        (moved - 30.0 * full_push_step()).abs() < 0.5,
        "the footprint moves all the way, {moved} points"
    );
    push(&mut h, &fake, [0; 6]);
    assert_eq!(h.state().rt.puck.target, None, "at rest the pick is let go");

    // The pointer off the canvas again: the footprint it was last over moves, the model stays
    h.hover_at(pos2(1.0, 1.0));
    h.step();
    assert!(!h.state().rt.pointer_on_canvas);
    assert_eq!(h.state().aimed(), super::grab::Grab::Footprint);
    let (_, fp0, model0, _) = snapshot(&h);
    push(&mut h, &fake, [full, 0, 0, 0, 0, 0]);
    push(&mut h, &fake, [full, 0, 0, 0, 0, 0]);
    let (_, fp1, model1, _) = snapshot(&h);
    assert!(fp1[0] > fp0[0], "the footprint moves: {fp0:?} → {fp1:?}");
    assert_eq!(model1, model0, "the model stays");
    push(&mut h, &fake, [0; 6]);
    drop(h);
    drop(fake);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// VIEW-34: a mouse drag holds the footprint and the puck pans and zooms the page under it: the footprint stays
/// under the pointer at the same spot of it, at the page's scale, so the puck carries it across the page, and
/// letting go drops it there. While held the puck drives the page even when switched to a thing.
#[test]
fn the_puck_carries_what_a_drag_holds() {
    let dir = scratch("carry");
    let socket = dir.join("spnav.sock");
    let fake = FakeSpacenavd::start(&socket).unwrap();
    let mut h = harness(&socket, &fake);
    open(&mut h, &dir);
    let full = Mapping::default().full_scale as i32;
    // The screen point of the footprint's origin, the spot held
    let held = |h: &Harness<'static, FootprintReview>| {
        let st = h.state();
        st.to_screen(st.rt.canvas, st.place.origin)
    };
    let close = |a: Pos2, b: Pos2, what: &str| {
        assert!((a - b).length() < 0.5, "{what}: {a:?} → {b:?}");
    };
    // The footprint's centre free of the drawing's lines, so it stays under the pointer exactly (VIEW-35)
    h.state_mut().centre_snap = Some(false);
    for moves in [PuckMoves::Page, PuckMoves::Footprint] {
        h.state_mut().puck = moves;
        let a = held(&h);
        h.hover_at(a);
        h.step();
        h.drag_at(a);
        h.step();
        for i in 1..=4 {
            h.hover_at(a + vec2(10.0 * i as f32, 0.0));
            h.step();
        }
        let at = a + vec2(40.0, 0.0);
        close(held(&h), at, "the drag moves it under the pointer");
        // The puck slides: the page pans under the footprint, which stays under the pointer and so moves across
        // the page
        let (pan0, origin0) = (h.state().pan, h.state().place.origin);
        for _ in 0..5 {
            push(&mut h, &fake, [full, full / 2, 0, 0, 0, 0]);
        }
        let st = h.state();
        assert!(
            st.pan[0] > pan0[0] + 1.0,
            "{moves:?}: the page pans: {pan0:?} → {:?}",
            st.pan
        );
        let page_moved = [
            st.place.origin[0] - origin0[0],
            st.place.origin[1] - origin0[1],
        ];
        let panned = [
            (st.pan[0] - pan0[0]) / st.zoom,
            (st.pan[1] - pan0[1]) / st.zoom,
        ];
        assert!(
            (page_moved[0] + panned[0]).abs() < 0.01 && (page_moved[1] + panned[1]).abs() < 0.01,
            "{moves:?}: the footprint moves across the page against the pan: {page_moved:?} vs {panned:?}"
        );
        close(held(&h), at, "a pan keeps it under the pointer");
        // Pull: the view zooms in; the footprint stays under the pointer at the page's scale
        let zoom0 = h.state().zoom;
        for _ in 0..5 {
            push(&mut h, &fake, [0, 0, full, 0, 0, 0]);
        }
        assert!(h.state().zoom > zoom0 * 1.1, "the view zooms");
        close(held(&h), at, "a zoom keeps it under the pointer");
        push(&mut h, &fake, [0; 6]);
        // Let go: it stays where it was carried
        let carried = h.state().place.origin;
        h.drop_at(at);
        h.step();
        h.step();
        assert_eq!(h.state().place.origin, carried, "dropped where it was");
        close(held(&h), at, "dropped under the pointer");
        h.state_mut().zoom = zoom0;
        h.step();
    }
    drop(h);
    drop(fake);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// VIEW-35: the puck moving the footprint snaps its centre to the drawing's lines; Alt held frees it
#[test]
fn the_puck_snaps_the_footprint_centre() {
    let dir = scratch("centre");
    let socket = dir.join("spnav.sock");
    let fake = FakeSpacenavd::start(&socket).unwrap();
    let mut h = harness(&socket, &fake);
    open(&mut h, &dir);
    assert_eq!(
        h.state().page,
        1,
        "the land pattern page, its dimension line at y 200"
    );
    let full = Mapping::default().full_scale as i32;
    let st = h.state_mut();
    st.puck = PuckMoves::Footprint;
    st.zoom = 1.0;
    // Off the canvas, so the puck drives what Q picks: the footprint
    h.hover_at(pos2(1.0, 1.0));
    h.step();
    // 5 points above the dimension line, the snap reaching 10: a slide along it lands it on the line
    h.state_mut().place.origin = [150.0, 195.0];
    h.step();
    push(&mut h, &fake, [full / 4, 0, 0, 0, 0, 0]);
    let o = h.state().place.origin;
    assert!(o[1] == 200.0 && o[0] > 150.0, "onto the line: {o:?}");
    push(&mut h, &fake, [0; 6]);
    // Alt held: free
    h.state_mut().place.origin = [150.0, 195.0];
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::ALT));
    h.step();
    push(&mut h, &fake, [full / 4, 0, 0, 0, 0, 0]);
    let o = h.state().place.origin;
    assert!(o[1] == 195.0 && o[0] > 150.0, "Alt: free: {o:?}");
    push(&mut h, &fake, [0; 6]);
    drop(h);
    drop(fake);
    std::fs::remove_dir_all(&dir).unwrap();
}

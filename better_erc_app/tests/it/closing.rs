//! Closing the app leaves nothing of the window with a thread, whatever is under way.

use crate::support::{nets_view, options, schematic};
use better_erc_app::BetterErcApp;
use egui_kittest::Harness;
use std::sync::{Arc, Weak};

const DESIGNS: [&str; 3] = [
    "pin-14_ringing_inputs",
    "hs-13_source_side",
    "i2c-11_device_off_on_live_bus",
];

/// The app without a wait for its loads, and what lives as long as its context
fn started() -> (Harness<'static, BetterErcApp>, Weak<()>) {
    let mut options = options(DESIGNS.map(schematic).to_vec(), nets_view);
    options.shell = options.shell.slot_panels(true, true);
    let h = Harness::builder()
        .with_size(egui::vec2(1300.0, 800.0))
        .build_eframe(|cc| BetterErcApp::new(cc, options));
    let kept = Arc::new(());
    let context = Arc::downgrade(&kept);
    h.ctx
        .data_mut(|d| d.insert_temp(egui::Id::new("kept"), kept));
    (h, context)
}

/// Closes the app after each of these numbers of frames, so that loads, events or queries are under way
#[test]
fn no_thread_keeps_the_context() {
    for frames in 0..20 {
        let (mut h, context) = started();
        h.run_steps(frames);
        // A thread with a session must not keep the window either
        let session = h.state().session().clone();
        drop(h);
        assert!(
            context.upgrade().is_none(),
            "a thread keeps the context after {frames} frames"
        );
        drop(session);
    }
}

#[test]
fn a_query_under_way_does_not_keep_the_context() {
    let (mut h, context) = started();
    let session = h.state().session().clone();
    assert!(
        session
            .workspace()
            .wait_idle(std::time::Duration::from_secs(60))
    );
    // This frame asks the queries of the view and the panels
    h.step();
    drop(h);
    assert!(context.upgrade().is_none());
}

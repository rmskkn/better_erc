//! The app on this repo's test schematics, the same on every machine and run.

use better_erc::OpenOptions;
use better_erc::workspace::WorkspaceOptions;
use better_erc_app::session::{AnswerOptions, SessionOptions};
use better_erc_app::views::NetsView;
use better_erc_app::{AppOptions, BetterErcApp, shell_options};
use egui_kittest::Harness;
use std::path::{Path, PathBuf};
use std::time::Duration;
use ve_app::ve_shell::ResumeGuard;
use ve_app::{Layout, ShellOptions};
use ve_basics::BuildInfo;
use ve_basics::perf::{ManualClock, Recorder, RingRecorder, Settings};

/// How long a test waits for the threads before it fails
const PATIENCE: Duration = Duration::from_secs(60);

/// A test schematic by its file name without the extension
pub fn schematic(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../test_schematics/sources")
        .join(name)
        .with_extension("kicad_sch")
}

/// The app's shell without the machine's part: a fixed build, the brand colours, a clock that stands still, and a
/// fresh layout of `layout`
pub fn fixed_shell(layout: fn() -> Layout) -> ShellOptions {
    let mut options = shell_options()
        .default_layout(layout)
        // A view's picture stays the same when the panels change
        .slot_panels(false, false);
    options.shell.build_info = BuildInfo {
        name: "better_erc_app",
        version: "1.2.3",
        git_sha: "abc1234",
        build_time: "8 Oct 2026 12:00",
        debug: false,
        commit_unix: None,
    };
    options.shell.desktop_theme = None;
    options.shell.resume.hyprland = false;
    options.shell.resume.pressure = None;
    options.shell.resume_guard = Some(
        ResumeGuard::new(options.shell.resume)
            .with_probe(Box::new(ve_os::resume::FakeProbe::new()))
            .with_prefetcher(ve_os::resume::Prefetcher::fake().0),
    );
    let recorder = RingRecorder::with_clock(Settings::default(), ManualClock::new()).unwrap();
    options
        .desktop(ve_theme::topbar::Desktop::Tiling)
        .recorder(Recorder::new(recorder))
}

/// The app's options for a test with `paths` open
pub fn options(paths: Vec<PathBuf>, layout: fn() -> Layout) -> AppOptions {
    AppOptions {
        shell: fixed_shell(layout),
        session: SessionOptions {
            workspace: WorkspaceOptions {
                watch: false,
                ..WorkspaceOptions::default()
            },
            open: OpenOptions::default(),
            answers: AnswerOptions::default(),
        },
        paths,
        guard: None,
    }
}

/// The app with every load done
pub fn app(options: AppOptions) -> Harness<'static, BetterErcApp> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1300.0, 800.0))
        .wgpu()
        .build_eframe(|cc| BetterErcApp::new(cc, options));
    settle(&mut h);
    h
}

/// Waits for the loads, then draws until nothing changes
pub fn settle(h: &mut Harness<'static, BetterErcApp>) {
    let session = h.state().session().clone();
    assert!(session.workspace().wait_idle(PATIENCE), "a load hangs");
    // An answer can lead to the next question: a table's selection to the inspector's
    for _ in 0..3 {
        h.run_steps(2);
        assert!(session.wait_answers(PATIENCE), "a query hangs");
    }
    h.run();
}

/// A layout without views
pub fn no_views() -> Layout {
    Layout::Tabs(Vec::new())
}

/// The Nets view alone
pub fn nets_view() -> Layout {
    Layout::tabs_of(vec![Box::<NetsView>::default()])
}

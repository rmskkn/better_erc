//! Entry point of `better_erc`: the command line, the log, the window.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // hide console window on Windows in release

use better_erc_app::{APP_ID, AppOptions, BetterErcApp, STORAGE_NAME, TITLE};
use clap::{CommandFactory, Parser, ValueHint};
use std::path::PathBuf;

const VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("GIT_SHA"),
    ", commit ",
    env!("BUILD_TIME"),
    ")"
);

/// Shown under --help. Completion is dynamic (clap_complete's `CompleteEnv`): the shell asks the app itself.
const AFTER_HELP: &str = "Examples:\n  better_erc\n  better_erc hw/main hw/sensor/sensor.kicad_pro\n\n\
The projects of the last session open again; the ones named here open beside them. An Altium or OrCAD design \
of several files opens from the app: File, Open netlist files.\n\n\
Shell completion: add `source <(COMPLETE=bash better_erc)` to ~/.bashrc, \
`source <(COMPLETE=zsh better_erc)` to ~/.zshrc, or `COMPLETE=fish better_erc | source` to \
~/.config/fish/config.fish.";

/// Shows electronics designs with their findings, parts, nets, power and buses
#[derive(Parser)]
#[command(name = "better_erc", version = VERSION, after_help = AFTER_HELP)]
struct Cli {
    /// Designs to open: a .kicad_pro, .kicad_sch, .kicad_pcb or netlist, or a directory with one design in it
    #[arg(value_name = "PATH", value_hint = ValueHint::AnyPath)]
    paths: Vec<PathBuf>,
}

fn main() -> eframe::Result {
    clap_complete::CompleteEnv::with_factory(Cli::command).complete();
    let cli = Cli::parse();
    env_logger::init(); // Log to stderr (if you run with `RUST_LOG=debug`).

    let dir = eframe::storage_dir(STORAGE_NAME);
    // A start that died before its first frame moves the saved state aside
    let guard = ve_basics::StartupGuard::begin(dir.clone());
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([800.0, 600.0])
            .with_title(TITLE)
            // The launcher's StartupWMClass (deploy/better_erc.desktop)
            .with_app_id(APP_ID)
            .with_icon(
                eframe::icon_data::from_png_bytes(better_erc_app::ICON_PNG).unwrap_or_default(),
            ),
        // Where the state was saved before the app had an id
        persistence_path: dir.map(|d| d.join("app.ron")),
        ..ve_native::native_options()
    };
    let options = AppOptions {
        paths: cli.paths,
        guard: Some(guard),
        ..AppOptions::default()
    };
    eframe::run_native(
        STORAGE_NAME,
        native_options,
        Box::new(move |cc| Ok(Box::new(BetterErcApp::new(cc, options)))),
    )
}

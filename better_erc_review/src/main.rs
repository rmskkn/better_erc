//! Entry point of `berc-footprints`: the command line, the log, the window.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // hide console window on Windows in release

use better_erc_review::app::{APP_ID, ICON_PNG, ReviewApp, TITLE, shell_options};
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

/// Shown under --help. Completion is dynamic (clap_complete's `CompleteEnv`): the shell asks the program itself.
const AFTER_HELP: &str = "Examples:\n  berc-footprints\n  berc-footprints hw/main/main.kicad_pro\n  \
berc-footprints lib/connectors.kicad_sym\n\n\
Without a path it goes on with the review of the last session.\n\n\
Shell completion: add `source <(COMPLETE=bash berc-footprints)` to ~/.bashrc, \
`source <(COMPLETE=zsh berc-footprints)` to ~/.zshrc, or `COMPLETE=fish berc-footprints | source` to \
~/.config/fish/config.fish.";

/// Compares a footprint with its datasheet drawing and records the review
#[derive(Parser)]
#[command(name = "berc-footprints", version = VERSION, after_help = AFTER_HELP)]
struct Cli {
    /// What to review: a KiCad project, schematic or board, a symbol library, or one footprint
    #[arg(value_name = "PATH", value_hint = ValueHint::AnyPath)]
    path: Option<PathBuf>,
}

fn main() -> eframe::Result {
    clap_complete::CompleteEnv::with_factory(Cli::command).complete();
    let cli = Cli::parse();
    env_logger::init();
    let dir = eframe::storage_dir(APP_ID);
    // A start that died before its first frame moves the saved state aside
    let guard = ve_basics::StartupGuard::begin(dir);
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([800.0, 600.0])
            .with_title(TITLE)
            // The launcher's StartupWMClass (deploy/berc-footprints.desktop)
            .with_app_id(APP_ID)
            .with_icon(eframe::icon_data::from_png_bytes(ICON_PNG).unwrap_or_default()),
        ..ve_native::native_options()
    };
    eframe::run_native(
        APP_ID,
        native_options,
        Box::new(move |cc| {
            let review = ReviewApp::saved(cc.storage);
            Ok(Box::new(
                ReviewApp::new(cc, shell_options(), review, cli.path).guarded(guard),
            ))
        }),
    )
}

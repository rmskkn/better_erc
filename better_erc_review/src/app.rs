//! The window of the footprint review program: `ve_app`'s shell with the review as its one view.

use crate::FootprintReview;
use egui::Id;
use std::path::PathBuf;
use ve_app::{Shell, ShellOptions, Slots};
use ve_basics::StartupGuard;
use ve_basics::actions::Action;
use ve_dash::Message;
use ve_theme::Tone;

/// The program's id: the Wayland app id, the launcher's `StartupWMClass` and icon name
pub const APP_ID: &str = "berc-footprints";

/// The program's name in its bars and its window title
pub const TITLE: &str = "Footprint Review";

/// The program's icon, 256 px
pub const ICON_PNG: &[u8] = include_bytes!("../../better_erc_app/assets/icon-256.png");

/// Where the review is in the program's storage
const KEY: &str = "review";

const OPEN: &str = "file.open";
const OPEN_FILTERS: [(&str, &[&str]); 2] = [
    (
        "KiCad projects, symbol libraries and footprints",
        &[
            "kicad_pro",
            "kicad_sch",
            "kicad_pcb",
            "kicad_sym",
            "kicad_mod",
        ],
    ),
    ("All files", &["*"]),
];

/// The eframe app
pub struct ReviewApp {
    shell: Shell,
    review: FootprintReview,
    /// What the command line or the file dialog named, opened in the next frame
    open: Option<PathBuf>,
    guard: Option<StartupGuard>,
}

/// The shell's options: the name and the menus
pub fn shell_options() -> ShellOptions {
    let open = Action::new(OPEN, "Open…")
        .group("File")
        .keys(&["Ctrl+O"])
        .help("Open a KiCad project, a symbol library or one footprint");
    ShellOptions::new(TITLE, ve_basics::build_info!())
        .description("Compares a footprint with its datasheet drawing and records the review.")
        .actions([open])
}

impl ReviewApp {
    /// Sets up the window with the review of the last session, then opens `path`
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        options: ShellOptions,
        mut review: FootprintReview,
        path: Option<PathBuf>,
    ) -> ReviewApp {
        // The shell's style goes on top of the icon fonts
        crate::add_icon_fonts(&cc.egui_ctx);
        if let Some(render_state) = &cc.wgpu_render_state {
            crate::register_gpu(&cc.egui_ctx, render_state);
        }
        review.init();
        let context = ve_app::prelude::Context::new(Box::new(()));
        ReviewApp {
            shell: Shell::new(cc, context, options),
            review,
            open: path,
            guard: None,
        }
    }

    /// Tells `guard` when the first frame is drawn, and the person what it moved aside
    #[must_use]
    pub fn guarded(mut self, guard: StartupGuard) -> ReviewApp {
        if let Some(moved) = &guard.recovered {
            let text = format!(
                "The last start failed before the window showed: this one began with the defaults. The old state is in {}",
                moved.display()
            );
            self.shell.messages().push(Message::new(Tone::Warn, text));
        }
        self.guard = Some(guard);
        self
    }

    /// The review of the last session, a new one when nothing is saved or it does not read (logged)
    pub fn saved(storage: Option<&dyn eframe::Storage>) -> FootprintReview {
        let Some(text) = storage.and_then(|s| s.get_string(KEY)) else {
            return FootprintReview::default();
        };
        serde_json::from_str(&text).unwrap_or_else(|e| {
            log::warn!("the saved review does not read, starting without: {e}");
            FootprintReview::default()
        })
    }
}

impl eframe::App for ReviewApp {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        eframe::App::logic(&mut self.shell, ctx, frame);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if let Some(path) = self.open.take() {
            let path = std::path::absolute(&path).unwrap_or(path);
            self.review.open_path(ui.ctx(), &path);
        }
        let review = &mut self.review;
        let slots = Slots::new().centre(|ui| review.ui(ui, Id::new("review")));
        let out = self.shell.show(ui, slots);
        if let Some(guard) = self.guard.take() {
            guard.first_frame_done();
        }
        if out.fired.iter().any(|f| f.id == OPEN) {
            let dialog = rfd::FileDialog::new()
                .set_title("Open a KiCad project, a symbol library or a footprint");
            let dialog = OPEN_FILTERS
                .iter()
                .fold(dialog, |d, (name, ends)| d.add_filter(*name, ends));
            self.open = dialog.pick_file();
        }
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.shell.raw_input_hook(ctx, raw_input);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::App::save(&mut self.shell, storage);
        match serde_json::to_string(&self.review) {
            Ok(text) => storage.set_string(KEY, text),
            Err(e) => log::error!("the review is not saved: {e}"),
        }
    }

    fn persist_egui_memory(&self) -> bool {
        self.shell.persist_egui_memory()
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        self.shell.clear_color(visuals)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// The launcher names the app as its window does, so the dock groups them
    #[test]
    fn the_desktop_file_matches_the_app_id() {
        let entry = include_str!("../deploy/berc-footprints.desktop");
        for key in ["StartupWMClass", "Exec"] {
            let line = format!("{key}={APP_ID}");
            assert!(entry.lines().any(|l| l == line), "no line {line}");
        }
    }

    #[test]
    fn the_review_fills_the_window() {
        let mut h = Harness::builder()
            .with_size(egui::vec2(1200.0, 800.0))
            .build_eframe(|cc| {
                let options = shell_options().persist(false);
                let settings = crate::settings::FootprintReviewSettings::default();
                let mut review = FootprintReview::with(settings, std::sync::Arc::new(|_: &str| {}));
                // As after `init`, without the person's settings
                review.rt.started = true;
                ReviewApp::new(cc, options, review, None)
            });
        h.run_steps(3);
        h.get_all_by_label("File").next().unwrap().click();
        h.run_steps(3);
        h.get_by_label_contains("Open…");
        h.get_by_label("Footprint opacity");
    }
}

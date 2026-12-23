use crate::BetterErcApp;
use better_erc_review::settings::Settings;
use egui::Ui;
use ve_theme::topbar::{Brand, FieldMode, Logo, TopBar, TopBarSettings, WindowControls};

impl BetterErcApp {
    /// The vhrd top bar: the brand with its app menu, File and Window at the left, the theme and colours at the
    /// right; the system title bar keeps the window controls
    pub(super) fn menu_bar(&mut self, ctx: &egui::Context, ui: &mut Ui) {
        let info = ve_basics::build_info!();
        let icon = self.icon.clone();
        let logo = icon.as_ref().map_or(Logo::None, |t| Logo::Image(t.into()));
        let brand = Brand::new("Better ERC", &info).logo(logo);
        let settings = TopBarSettings {
            window_controls: WindowControls::System,
            field: FieldMode::None,
            ..Default::default()
        };
        let debug_shown = &mut self.state.debug_window_shown;
        let (look, colors_note) = (&self.look, &mut self.colors_note);
        let mut bar = TopBar::new(&brand, &settings);
        // NOTE: no File->Quit on web pages!
        if !cfg!(target_arch = "wasm32") {
            bar = bar.left("File", 40.0, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Quit").clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            });
        }
        let out = bar
            .left("Window", 64.0, |ui| {
                ui.menu_button("Window", |ui| {
                    if ui.toggle_value(debug_shown, "Debug").changed() {
                        ui.close();
                    }
                });
            })
            .right("Colours", 72.0, |ui| colors_menu(look, colors_note, ui))
            .right(
                "Theme",
                84.0,
                egui::widgets::global_theme_preference_buttons,
            )
            .show(ui);
        if out.app_menu == Some(ve_basics::AppMenuAction::ResetStorage) {
            self.reset_storage(ctx);
        }
    }
}

/// Where the colours come from (the desktop theme, the brand, a fixed accent), saved in the settings file at once
fn colors_menu(look: &Option<ve_theme::Look>, colors_note: &mut Option<String>, ui: &mut Ui) {
    let Some(look) = look else {
        ui.add_enabled(false, egui::Button::new("Colours"))
            .on_disabled_hover_text("Not in this run: the brand colours are fixed (a test)");
        return;
    };
    ui.menu_button("Colours", |ui| {
        if let Some(source) = look.ui(ui) {
            let file = Settings::file();
            *colors_note = Some(match &file {
                None => "not saved: neither BERC_CONFIG, XDG_CONFIG_HOME nor HOME is set".into(),
                Some(f) => {
                    let (mut all, _) = Settings::load_from(f);
                    all.colors = source;
                    match all.save_to(f) {
                        Ok(()) => format!("saved to {}", f.display()),
                        Err(e) => e,
                    }
                }
            });
        }
        if let Some(note) = colors_note {
            ui.weak(note);
        }
    })
    .response
    .on_hover_text(
        "Where the colours come from: the desktop theme, the vhrd brand, or an accent of your own",
    );
}

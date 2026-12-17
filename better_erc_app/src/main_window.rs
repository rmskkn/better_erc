mod default_state;
#[cfg(test)]
mod look_tests;
mod menu_bar;
mod side_panel;

use crate::prelude::*;
use crate::tabs::{Tab, TreeBehavior};
use egui::{Panel, Window};
use egui_tiles::Tile;

pub struct BetterErcApp {
    cx: Context,
    state: State,
    /// The colours, following the desktop theme while the setting says so; none in tests (the brand colours)
    look: Option<ve_theme::Look>,
    /// How the last save of the colour setting went
    colors_note: Option<String>,
    /// The top bar's brand icon (`assets/icon-256.png`); `None` if it failed to decode.
    icon: Option<egui::TextureHandle>,
}

#[derive(Serialize, Deserialize)]
#[serde(default)] // if we add new fields, give them default values when deserializing old state
struct State {
    tabs: egui_tiles::Tree<Tab>,
    #[serde(skip)]
    tabs_behavior: TreeBehavior,
    debug_window_shown: bool,
}

impl BetterErcApp {
    /// Called once before the first frame.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Create context, message bus and launch UI re-painter
        let cx = Context::new();
        // let egui_cx = cc.egui_ctx.clone();
        // tokio::spawn(async move {
        //     re_painter(egui_cx, bus_rx).await;
        // });

        // Load previous app state (if any).
        let mut state: State = if let Some(storage) = cc.storage {
            eframe::get_value(storage, eframe::APP_KEY).unwrap_or_else(|| {
                info!("Default state created, because deserializing failed");
                Default::default()
            })
        } else {
            info!("Default state created, because persistence is disabled");
            Default::default()
        };

        // Restore context for tabs
        state.tabs_behavior.feed_cx(cx.clone());

        // Init tabs
        for (_id, tile) in state.tabs.tiles.iter_mut() {
            if let Tile::Pane(tab) = tile {
                tab.init(&cx);
            }
        }

        // The footprint review's blend pass, for the renderer eframe made (main.rs: no multisampling, no depth buffer)
        if let Some(rs) = cc.wgpu_render_state.as_ref() {
            crate::tabs::footprint_review::blend::register(&cc.egui_ctx, rs, 1, None);
            crate::tabs::footprint_review::model3d::register(&cc.egui_ctx, rs);
        }

        let (settings, _) = crate::settings::Settings::load();
        let look = follow_look(&cc.egui_ctx, settings.colors);
        let icon = ve_basics::load_icon(
            &cc.egui_ctx,
            "app-icon",
            include_bytes!("../assets/icon-256.png"),
        );

        Self {
            cx,
            state,
            look: Some(look),
            colors_note: None,
            icon,
        }
    }

    /// The app's frame: the menu bar, the side panel, the debug window and the tabs
    fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();

        Panel::top("top_panel")
            .exact_size(ve_theme::Tokens::of_ui(ui).chrome.top_bar)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.menu_bar(&ctx, ui));

        Panel::left("side_panel").resizable(true).show(ui, |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                self.side_panel(ui);
            });
        });

        if self.state.debug_window_shown {
            Window::new("Debug")
                .open(&mut self.state.debug_window_shown)
                .collapsible(true)
                .scroll([true, true])
                .show(&ctx, |ui| {
                    crate::windows::debug::DebugWindow {}.ui(
                        &mut self.state.tabs,
                        &mut self.state.tabs_behavior,
                        ui,
                    );
                });
        }

        egui::CentralPanel::default().show(ui, |ui| {
            self.state.tabs.ui(&mut self.state.tabs_behavior, ui);
        });
    }

    /// The top bar's app menu (ve_theme BAS-4), confirmed: the tabs layout and the debug window's flag go back
    /// to their defaults.
    fn reset_storage(&mut self, ctx: &egui::Context) {
        self.state = State::default();
        self.state.tabs_behavior.feed_cx(self.cx.clone());
        for (_id, tile) in self.state.tabs.tiles.iter_mut() {
            if let Tile::Pane(tab) = tile {
                tab.init(&self.cx);
            }
        }
        ve_basics::reset_egui_memory(ctx);
    }
}

/// The app's fonts and style: the vhrd look (ve_theme: IBM Plex, the brand's dark and light styles, egui following
/// the system's choice) with the phosphor icon fonts behind Plex; the brand colours whatever the desktop's theme
/// (tests)
#[cfg(test)]
pub fn setup_look(ctx: &egui::Context) {
    icon_fonts(ctx);
    ve_theme::setup(ctx);
}

/// [`setup_look`] with the colours from `source`: the desktop theme's (omarchy), followed when it switches, the
/// brand's, or the brand's with a fixed accent
pub fn follow_look(ctx: &egui::Context, source: ve_theme::ColorSource) -> ve_theme::Look {
    follow_look_with(ctx, source, ve_theme::omarchy_colors_path())
}

/// [`follow_look`] with the desktop theme's colours file named; `None`: no desktop theme
pub fn follow_look_with(
    ctx: &egui::Context,
    source: ve_theme::ColorSource,
    path: Option<std::path::PathBuf>,
) -> ve_theme::Look {
    icon_fonts(ctx);
    ve_theme::Look::setup_with_path(ctx, source, path)
}

/// The phosphor icon fonts behind Plex (ve_theme adds Plex in front)
fn icon_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Fill);
    ctx.set_fonts(fonts);
}

impl eframe::App for BetterErcApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, &self.state);
    }
}

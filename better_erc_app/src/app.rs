//! The window: `ve_app`'s shell with the app's menus and the session behind the views.

use crate::open_dialog::Picker;
use crate::pages::{self, Page};
use crate::panels::{Inspector, PICKER, PICKER_WIDTH, PowerStates, ProjectTabs};
use crate::session::{self, Request, Session, SessionOptions};
use std::path::PathBuf;
use ve_app::{Shell, ShellOptions, Slots};
use ve_basics::StartupGuard;
use ve_basics::actions::{Action, DynamicEntry, DynamicMenu, Fired};
use ve_dash::Message;
use ve_theme::Tone;
use ve_theme::topbar::Logo;

const OPEN: &str = "file.open";
const OPEN_FOLDER: &str = "file.open_folder";
const OPEN_NETLISTS: &str = "file.open_netlists";
const RELOAD: &str = "file.reload";
const CLOSE: &str = "file.close";

const NOTHING_OPEN: &str = "No project is open";

/// Bumped when the saved layout of an older version no longer fits
const LAYOUT_VERSION: u32 = 2;

/// What the app starts with
pub struct AppOptions {
    /// The shell's options, [`shell_options`] unless a test fixes the machine's part of them
    pub shell: ShellOptions,
    pub session: SessionOptions,
    /// Designs to open beside those of the last session
    pub paths: Vec<PathBuf>,
    /// Finished when the first frame is drawn
    pub guard: Option<StartupGuard>,
}

impl Default for AppOptions {
    fn default() -> AppOptions {
        AppOptions {
            shell: shell_options(),
            session: SessionOptions::default(),
            paths: Vec::new(),
            guard: None,
        }
    }
}

/// The shell's options: the name, the menus, the views of a fresh layout
pub fn shell_options() -> ShellOptions {
    let options = ShellOptions::new(crate::TITLE, ve_basics::build_info!())
        .description("Shows electronics designs with their findings, parts, nets, power and buses.")
        .actions(actions().into_iter().chain(pages::actions()))
        .layout_version(LAYOUT_VERSION)
        .slot_panels(true, true);
    pages::layouts(options)
}

fn actions() -> [Action; 4] {
    [
        Action::new(OPEN, "Open…")
            .group("File")
            .keys(&["Ctrl+O"])
            .help("Open KiCad projects, schematics or boards, or a netlist of another tool, each in a tab of its own"),
        Action::new(OPEN_FOLDER, "Open folder…")
            .group("File")
            .keys(&["Ctrl+Shift+O"])
            .help("Open the one design in a folder"),
        Action::new(OPEN_NETLISTS, "Open netlist files…")
            .group("File")
            .help("Open one design from several files: an Altium EDIF with its WireList, an OrCAD netlist with its library and part list"),
        Action::new(RELOAD, "Reload")
            .group("File")
            .keys(&["F5"])
            .help("Read every open project again; a project whose files change is read again by itself"),
    ]
}

/// The eframe app
pub struct BetterErcApp {
    shell: Shell,
    session: Session,
    picker: Picker,
    /// Whether the left and the right panel are there
    panels: [bool; 2],
    inspector: Inspector,
    power_states: PowerStates,
    guard: Option<StartupGuard>,
}

impl BetterErcApp {
    /// Sets up the window and opens the projects of the last session, then those of the options
    pub fn new(cc: &eframe::CreationContext<'_>, options: AppOptions) -> BetterErcApp {
        let mut shell_options = options.shell;
        let panels = shell_options.shell.slot_panels;
        if let Some(icon) = ve_basics::load_icon(&cc.egui_ctx, "app-icon", crate::ICON_PNG) {
            // The options hold no texture handle, so the icon stays for the life of the app
            let source = egui::load::SizedTexture::from_handle(&icon);
            cc.egui_ctx
                .data_mut(|d| d.insert_temp(egui::Id::new("app-icon"), icon));
            shell_options = shell_options.logo(Logo::Image(source.into()));
        }

        let (session, events) = Session::new(options.session);
        let shell = Shell::new(cc, session.context(), shell_options);
        session.show_events(
            events,
            session::Bar {
                jobs: shell.jobs().clone(),
                messages: shell.messages().clone(),
            },
            &cc.egui_ctx,
        );
        for project in cc.storage.map(session::load).unwrap_or_default() {
            session.reopen(project);
        }
        for path in options.paths {
            session.open(path, Vec::new());
        }
        if let Some(moved) = options.guard.as_ref().and_then(|g| g.recovered.as_ref()) {
            let text = format!(
                "The last start failed before the window showed: this one began with the defaults. The old state is in {}",
                moved.display()
            );
            shell.messages().push(Message::new(Tone::Warn, text));
        }
        if let Some(storage) = cc.storage {
            session.show_page_panel(session::load_page_panel(storage));
        }
        let picker = Picker::new(session.clone());
        BetterErcApp {
            shell,
            session,
            picker,
            panels,
            inspector: Inspector::default(),
            power_states: PowerStates::default(),
            guard: options.guard,
        }
    }

    /// The shell the app draws in
    pub fn shell(&self) -> &Shell {
        &self.shell
    }

    /// What the views share
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// The menus follow the open projects
    fn set_menus(&mut self) {
        let projects = self.session.workspace().projects();
        let actions = self.shell.actions_mut();
        let open = match projects.is_empty() {
            true => Err(NOTHING_OPEN.into()),
            false => Ok(()),
        };
        actions.set_enabled(RELOAD, open);
        actions.set_checked(pages::PANEL, self.session.shows_page_panel());
        let entries = projects.iter().map(|p| {
            DynamicEntry::new(p.name.to_string(), p.name.to_string())
                .tooltip(format!("Close {}", p.path.display()))
        });
        let close = DynamicMenu::new(CLOSE, "File/Close")
            .when_empty("No project", NOTHING_OPEN)
            .entries(entries);
        actions.set_dynamic(close);
    }

    fn run(&mut self, fired: &Fired) {
        match (fired.id, &fired.key) {
            (OPEN, _) => self.picker.open_files(),
            (OPEN_FOLDER, _) => self.picker.open_folder(),
            (OPEN_NETLISTS, _) => self.picker.open_netlists(),
            (RELOAD, _) => {
                let workspace = self.session.workspace();
                for project in workspace.projects() {
                    workspace.reload(&project.name);
                }
            }
            (CLOSE, Some(key)) => {
                let projects = self.session.workspace().projects();
                if let Some(p) = projects.iter().find(|p| p.name.to_string() == *key) {
                    self.session.close(&p.name);
                }
            }
            (pages::PANEL, _) => {
                let shows = self.session.shows_page_panel();
                self.session.apply([Request::ShowPagePanel(!shows)]);
            }
            (id, _) if let Some(page) = Page::of_action(id) => {
                self.shell.chrome_mut().pick_place(page.key());
            }
            (id, _) => log::error!("the action {id} does nothing"),
        }
    }
}

impl Drop for BetterErcApp {
    fn drop(&mut self) {
        self.session.end();
    }
}

impl eframe::App for BetterErcApp {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        eframe::App::logic(&mut self.shell, ctx, frame);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.set_menus();
        let session = &self.session;
        let tabs = ProjectTabs::of(session);
        let mut closed = None;
        let mut asked = Vec::new();
        let mut slots =
            Slots::new()
                .documents(tabs.strip())
                .top_right(PICKER, PICKER_WIDTH, |ui| {
                    self.power_states.show(ui, session);
                });
        if self.panels[0] {
            let places = pages::places(session, self.shell.page(), |page| {
                self.shell.is_page_empty(page)
            });
            slots = slots
                .nav(pages::TITLE, places, |ui, page| {
                    closed = pages::empty(ui, page)
                })
                .place_panel(|ui, page| pages::panel(ui, session, page, &mut asked));
        }
        if self.panels[1] {
            slots = slots.right("Inspector", |ui| self.inspector.show(ui, session));
        }
        let out = self.shell.show(ui, slots);
        session.apply(tabs.requests(&out.documents));
        session.apply(asked);
        if let Some(page) = closed {
            self.shell.open_widget(page.view());
        }
        for fired in &out.fired {
            self.run(fired);
        }
        if let Some(project) = out.bottom.action.as_deref().and_then(session::reload_asked) {
            self.session.workspace().reload(&project);
        }
        if self.session.take_open_files() {
            self.picker.open_files();
        }
        self.picker.show(ui.ctx());
        if self.session.end_frame() {
            ui.ctx().request_repaint();
        }
        if let Some(guard) = self.guard.take() {
            guard.first_frame_done();
        }
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.shell.raw_input_hook(ctx, raw_input);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::App::save(&mut self.shell, storage);
        session::save(storage, &self.session.saved());
        session::save_page_panel(storage, self.session.shows_page_panel());
    }

    fn persist_egui_memory(&self) -> bool {
        self.shell.persist_egui_memory()
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        self.shell.clear_color(visuals)
    }
}

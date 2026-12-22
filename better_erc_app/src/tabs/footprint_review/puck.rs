//! The SpaceMouse in the footprint review (VIEW-20), through spacenavd ([`ve_spacemouse`]): the puck moves the page
//! (or the footprint, [`PuckMoves`]) and zooms the view; its two buttons open pie menus with the canvas' actions,
//! each slot named with its key, a disabled one saying why. The canvas' keys and the pie's slots are the same
//! [`Action`]s, done by [`FootprintReview::act`].
//!
//! Pan is in screen points per second: a push moves the page across the screen at the same speed at every zoom.
//! The mapping (which raw axis does what, the speed, which button is which) is shared by every app on
//! ve_spacemouse: `spacemouse.toml` in `~/.config` or a project's `.config`, shown, calibrated and saved by
//! ve_spacemouse's settings panel in the tab. A `[spacemouse]` the settings file kept before moves there once
//! ([`crate::settings::move_spacemouse`]).

use super::*;
use ve_spacemouse::{
    Axes, CalibrateSteps, Config, Event, PieMenu, PieState, SettingsPanel, Slot, icons,
};
use ve_theme::Tone;
use ve_theme::props::{PropertyRow, Segmented, SubPane, notice};

/// What the canvas does on a key or a pie slot
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    FullWidth,
    Ruler,
    RulerZoom,
    Scale,
    Dimension,
    /// Out of the ruler step and back to Move (Esc)
    EndRuler,
    /// Into a mode; its own key again goes back to Move ([`FootprintReview::tool_key`])
    Mode(Tool),
    Rotate,
    Mirror,
    Blink,
    CuLayer,
    Invert,
    PageUp,
    PageDown,
    /// What the puck moves: the page or the footprint
    Puck,
    Accept,
    NextToReview,
    /// The review note field takes the keyboard
    Note,
    /// The pieces selected as a DXF beside the notes file
    SaveDxf,
    /// The canvas between the page and the 3D model
    View3d,
    /// Silhouettes: the next model view picked, moving; 3D: the shaded model turned to the next side
    ModelView,
    /// Silhouettes or 3D (VIEW-27)
    ModelLook,
    /// The footprint or the model over the page hidden, or shown again where it was (VIEW-28)
    HideFootprint,
    HideModel,
    /// The 3D model see-through (VIEW-30)
    XRay,
    /// Everything shown read again from disk (VIEW-31)
    Reload,
    /// The model onto the footprint as KiCad places it (VIEW-32)
    ModelOnFootprint,
    /// The footprint's centre snapping to the drawing's lines while it moves, on or off (VIEW-35)
    CentreSnap,
    /// Accept's question answered: write, or nothing
    Write,
    Cancel,
}

/// What the puck drives; its push and pull always zoom the view. It drives one thing at a time (VIEW-33)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PuckMoves {
    /// The page under the footprint and all: the view pans, nothing on it moves or turns
    #[default]
    Page,
    /// One thing over the page: what is under the pointer, as a drag picks it, else what the moves switch (Q)
    /// picks; its slide moves it, and tilt, roll and twist turn it when it is the shaded 3D model
    Footprint,
}

/// The SpaceMouse's state in the tab: never saved
pub(super) struct Puck {
    /// The socket to connect to on the first frame; none: no SpaceMouse (the tests that don't fake one)
    pub socket: Option<PathBuf>,
    #[cfg(unix)]
    mouse: Option<ve_spacemouse::SpaceMouse>,
    /// Events a test took from the client as it waited for them: the next frame sees them first
    #[cfg(all(test, unix))]
    arrived: Vec<Event>,
    /// The deflection this frame
    pub axes: Axes,
    /// The window lost its focus since the puck last reported: spacenavd sends to the focused window only, so the
    /// client may still hold a deflection the hand let go elsewhere. The puck counts as at rest until it reports
    /// again
    stale: bool,
    pub pie: PieState,
    /// What the puck drives since it left rest: picked once as it starts, so moving a thing away from under the
    /// pointer never hands the motion to another one; none at rest
    pub target: Option<grab::Grab>,
    /// The mapping, its files and the calibrate step (ve_spacemouse's shared panel); no files until the tab
    /// starts ([`FootprintReview::init`]), so tests never read the host's
    pub settings: SettingsPanel,
}

impl Default for Puck {
    fn default() -> Self {
        Puck {
            socket: cfg!(unix).then(|| PathBuf::from("/var/run/spnav.sock")),
            #[cfg(unix)]
            mouse: None,
            #[cfg(all(test, unix))]
            arrived: Vec::new(),
            axes: Axes::default(),
            stale: false,
            pie: PieState::default(),
            target: None,
            settings: SettingsPanel::new(Config::none(), CalibrateSteps::TwoD),
        }
    }
}

impl Puck {
    /// spacenavd's events since the last frame; the client started on the first call
    fn poll(&mut self, ctx: &egui::Context) -> Vec<Event> {
        #[cfg(unix)]
        {
            if self.mouse.is_none()
                && let Some(socket) = &self.socket
            {
                let mouse = ve_spacemouse::SpaceMouse::start(ve_spacemouse::Options {
                    socket: socket.clone(),
                    ..Default::default()
                });
                self.mouse = Some(mouse.with_repaint(ctx));
            }
            if let Some((events, axes)) = self.mouse.as_ref().map(|m| (m.poll(), m.axes())) {
                #[cfg(test)]
                let events = [std::mem::take(&mut self.arrived), events].concat();
                self.see_focus(ctx, &events);
                self.axes = if self.stale { Axes::default() } else { axes };
                return events;
            }
        }
        let _ = ctx;
        Vec::new()
    }

    /// The focus this frame: lost (or not there), the deflection held is stale; a motion reported with the focus
    /// there is fresh again
    fn see_focus(&mut self, ctx: &egui::Context, events: &[Event]) {
        let (lost, focused) = ctx.input(|i| {
            let lost = i
                .raw
                .events
                .iter()
                .any(|e| matches!(e, egui::Event::WindowFocused(false)));
            (lost, i.focused)
        });
        if lost || !focused {
            self.stale = true;
        } else if events.iter().any(|e| matches!(e, Event::Motion { .. })) {
            self.stale = false;
        }
    }

    /// One line on the connection, and whether the SpaceMouse is there
    fn status(&self) -> (String, bool) {
        #[cfg(unix)]
        if let Some(m) = &self.mouse {
            let s = m.status();
            return (s.line(), s == ve_spacemouse::Status::Connected);
        }
        ("no SpaceMouse in this build".into(), false)
    }

    /// The socket the client reads, for the status' tooltip
    fn socket_line(&self) -> String {
        self.socket
            .as_ref()
            .map_or("none".into(), |s| s.display().to_string())
    }
}

/// A key as a pie slot shows it after the action's name
fn short_key(k: Option<egui::Key>) -> String {
    k.map_or_else(|| "no key".into(), |k| k.symbol_or_name().to_string())
}

impl FootprintReview {
    /// The first part of a frame: spacenavd's events, fed to the calibrate step while it is open
    pub(super) fn puck_poll(&mut self, ctx: &egui::Context) -> Vec<Event> {
        let events = self.rt.puck.poll(ctx);
        let now = ctx.input(|i| i.time);
        self.rt.puck.settings.feed(&events, now);
        events
    }

    /// The puck this frame: it drives one thing (VIEW-33). On the page, its slide pans the view; on a thing, it
    /// moves what is under the pointer as a drag picks it, else what the moves switch (Q) picks, and turns it by tilt,
    /// roll and twist when it is the shaded 3D model. Moves are in screen points, so a push goes as fast at every
    /// zoom; push and pull zoom the view about the pointer over the canvas, else the canvas' middle. Nothing while
    /// the calibrate step measures the motions. While a mouse drag holds something (`holding`) the puck drives the
    /// page whatever it is switched to, and the canvas carries the held thing along (VIEW-34).
    pub(super) fn puck_nav(
        &mut self,
        ctx: &egui::Context,
        canvas: Rect,
        pointer: Option<Pos2>,
        holding: bool,
    ) {
        if self.rt.puck.settings.calibrating() {
            return;
        }
        let nav = self.rt.puck.settings.mapping().apply(&self.rt.puck.axes);
        if nav.is_zero() {
            self.rt.puck.target = None;
            return;
        }
        let target = match self.rt.puck.target {
            _ if holding => grab::Grab::Page,
            Some(t) => t,
            None => {
                let t = self.puck_target(canvas, pointer);
                self.rt.puck.target = Some(t);
                self.centre_restart();
                t
            }
        };
        let dt = ctx.input(|i| i.stable_dt).min(0.1);
        let d = nav.pan_screen() * dt;
        if target == grab::Grab::Page {
            self.pan[0] += d.x;
            self.pan[1] += d.y;
        } else {
            // Tilt, roll and twist turn the shaded model when it is the one driven (VIEW-27)
            if target == grab::Grab::Solid {
                self.solid_puck(&nav, dt);
            }
            let zoom = self.zoom;
            if target == grab::Grab::Footprint {
                // Its centre snaps to the drawing's lines, Alt held: free (VIEW-35)
                let (free, now) = ctx.input(|i| (i.modifiers.alt, i.time));
                self.move_footprint([d.x / zoom, d.y / zoom], free, now);
            } else {
                let place = if target == self.aimed() {
                    Some(self.moving_mut())
                } else {
                    self.grab_place_mut(target)
                };
                if let Some(place) = place {
                    place.origin[0] += d.x / zoom;
                    place.origin[1] += d.y / zoom;
                }
            }
        }
        let factor = (nav.zoom * dt).exp();
        if factor != 1.0 {
            let at = pointer
                .filter(|p| canvas.contains(*p))
                .unwrap_or(canvas.center());
            let before = self.to_page(canvas, at);
            self.zoom = (self.zoom * factor).clamp(0.05, 400.0);
            let after = self.to_screen(canvas, before);
            self.pan[0] += at.x - after.x;
            self.pan[1] += at.y - after.y;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }

    /// What the puck drives as it starts from rest: the page, or the thing under the pointer as a drag picks it,
    /// else what the pointer was last over
    fn puck_target(&self, canvas: Rect, pointer: Option<Pos2>) -> grab::Grab {
        if self.puck == PuckMoves::Page {
            return grab::Grab::Page;
        }
        pointer
            .filter(|p| canvas.contains(*p))
            .map(|p| self.grab_at(self.to_page(canvas, p)))
            .filter(|g| *g != grab::Grab::Page)
            .unwrap_or_else(|| self.aimed())
    }

    /// What the puck acts on with the pointer off the canvas, in two words, for the pie: `footprint`, `3D model`,
    /// `top view`
    fn moves_thing(&self) -> String {
        self.grab_name(self.aimed())
            .trim_start_matches("the ")
            .to_string()
    }

    /// What the puck moves, for the controls and the help line
    pub(super) fn puck_moves_line(&self) -> String {
        match self.puck {
            PuckMoves::Page => "moves the page".into(),
            PuckMoves::Footprint => format!(
                "moves what is under the pointer, else what it was last over, {}",
                self.grab_name(self.aimed())
            ),
        }
    }

    /// The pie menus on the SpaceMouse's buttons, over everything; what fired is done at the place the menu
    /// opened. Not while the calibrate step records the buttons.
    pub(super) fn puck_pie(&mut self, ctx: &egui::Context, events: &[Event]) {
        if self.rt.puck.settings.calibrating() {
            return;
        }
        let menu = self.pie_menu();
        let buttons = ve_spacemouse::buttons(events, self.rt.puck.settings.mapping());
        let fired = menu.show(ctx, &mut self.rt.puck.pie, &buttons);
        let (free, lines) = ctx.input(|i| (i.modifiers.shift, !i.modifiers.alt));
        for f in fired {
            let at = self.to_page(self.rt.canvas, f.at);
            self.act(ctx, f.action, Some(at), free, lines);
            self.usage("puck pie");
        }
    }

    /// The pie menus: the left button's ruler and page, the right one's footprint, both for Accept and the next
    /// symbol; a tap of the left button lays the ruler, of the right one switches what the puck moves. While
    /// Accept's question is open, the taps answer it and every ring slot says so.
    pub(super) fn pie_menu(&self) -> PieMenu<Action> {
        use Action::*;
        let k = self.keys();
        let slot = |name: &str, key: String, icon: &str, a: Action| {
            Slot::new(format!("{name} · {key}"), icon, a)
        };
        let pdf = self.rt.pdf.as_ref().filter(|p| p.page_count() > 0);
        let no_pdf = "Open the datasheet first (left)";
        let no_fp = "No footprint shown: pick a symbol (left)";
        let no_ruler = format!(
            "No ruler yet: {} lays one, or the left button's tap",
            short_key(k.ruler)
        );
        let pages = pdf.map_or(0, |p| p.page_count());
        let measuring = format!(
            "Measuring: the scale is set in the Scale mode ({})",
            short_key(k.ruler)
        );
        let dimension = if self.tool.measures() {
            Some(measuring.clone())
        } else if self.ruler.is_none() {
            Some(no_ruler.clone())
        } else if self.dimension_number().is_none() {
            Some(format!(
                "No number printed between the ruler's ends: {} types its length",
                short_key(k.scale)
            ))
        } else {
            None
        };
        let footprint = |s: Slot<Action>| s.disabled_if(self.rt.items.is_empty(), no_fp);
        let datasheet = |s: Slot<Action>| s.disabled_if(pdf.is_none(), no_pdf);
        let mut menu = PieMenu {
            center_left: Some(datasheet(slot(
                "Ruler",
                short_key(k.ruler),
                icons::RULER,
                Ruler,
            ))),
            center_right: Some(slot(
                &match self.puck {
                    PuckMoves::Page => format!("Move {}", self.moves_thing()),
                    PuckMoves::Footprint => "Move page".into(),
                },
                short_key(k.puck),
                icons::ARROWS_OUT_CARDINAL,
                Puck,
            )),
            // Clockwise from the top
            ring_left: vec![
                Some(datasheet(slot(
                    "Full width",
                    short_key(k.full_width),
                    icons::ARROWS_OUT_LINE_HORIZONTAL,
                    FullWidth,
                ))),
                Some(
                    slot(
                        "Zoom on a ruler end",
                        short_key(k.ruler_zoom),
                        icons::MAGNIFYING_GLASS_PLUS,
                        RulerZoom,
                    )
                    .disabled_if(self.ruler.is_none(), no_ruler.clone()),
                ),
                Some(
                    slot("Type the length", short_key(k.scale), icons::TEXTBOX, Scale)
                        .disabled_if(self.ruler.is_none(), no_ruler)
                        .disabled_if(self.tool.measures(), measuring),
                ),
                Some(Slot {
                    disabled: dimension,
                    ..slot(
                        "The dimension's number",
                        short_key(k.dimension),
                        icons::NUMBER_SQUARE_TWO,
                        Dimension,
                    )
                }),
                Some(
                    slot(
                        "Back to Move",
                        short_key(k.move_tool),
                        icons::HAND_GRABBING,
                        Mode(Tool::Move),
                    )
                    .disabled_if(
                        self.tool == Tool::Move,
                        "In Move already: a press drags what is under it",
                    ),
                ),
                Some(datasheet(slot(
                    if self.tool == Tool::MeasurePdf {
                        "Stop measuring the PDF"
                    } else {
                        "Measure the PDF"
                    },
                    short_key(k.measure_pdf),
                    icons::RULER,
                    Mode(Tool::MeasurePdf),
                ))),
                Some(datasheet(slot(
                    if self.tool == Tool::Select {
                        "Stop selecting"
                    } else {
                        "Select the drawing"
                    },
                    short_key(k.select),
                    icons::CURSOR_CLICK,
                    Mode(Tool::Select),
                ))),
                Some(
                    datasheet(slot(
                        "Next page",
                        "PgDn".into(),
                        icons::ARROW_FAT_DOWN,
                        PageDown,
                    ))
                    .disabled_if(
                        pdf.is_some() && self.page + 1 >= pages,
                        "This is the last page",
                    ),
                ),
                Some(datasheet(slot(
                    "Invert the page",
                    short_key(k.invert),
                    icons::CIRCLE_HALF,
                    Invert,
                ))),
                Some(
                    datasheet(slot(
                        "Previous page",
                        "PgUp".into(),
                        icons::ARROW_FAT_UP,
                        PageUp,
                    ))
                    .disabled_if(pdf.is_some() && self.page == 0, "This is the first page"),
                ),
            ],
            ring_right: vec![
                Some(footprint(slot(
                    "Turn 90°",
                    short_key(k.rotate),
                    icons::ARROW_CLOCKWISE,
                    Rotate,
                ))),
                Some(footprint(slot(
                    "Bottom view",
                    short_key(k.mirror),
                    icons::FLIP_HORIZONTAL,
                    Mirror,
                ))),
                Some(footprint(slot(
                    if self.blink { "Stop blinking" } else { "Blink" },
                    short_key(k.blink),
                    icons::EYE,
                    Blink,
                ))),
                Some(footprint(slot(
                    "Copper, mask, paste",
                    short_key(k.cu_layer),
                    icons::STACK,
                    CuLayer,
                ))),
                Some(footprint(slot(
                    if self.tool == Tool::MeasureFootprint {
                        "Stop measuring the footprint"
                    } else {
                        "Measure the footprint"
                    },
                    short_key(k.measure_footprint),
                    icons::RULER,
                    Mode(Tool::MeasureFootprint),
                ))),
                Some(
                    slot(
                        if self.view_3d {
                            "Back to the page"
                        } else {
                            "3D model"
                        },
                        short_key(k.view_3d),
                        icons::CUBE,
                        View3d,
                    )
                    .disabled_if(
                        !self.view_3d && self.model_blocker().is_some(),
                        self.model_blocker().unwrap_or_default(),
                    ),
                ),
                Some(
                    slot(
                        if self.tool == Tool::MeasureModel {
                            "Stop measuring the model"
                        } else {
                            "Measure the model"
                        },
                        short_key(k.measure_model),
                        icons::RULER,
                        Mode(Tool::MeasureModel),
                    )
                    .disabled_if(
                        self.tool != Tool::MeasureModel && self.model_blocker().is_some(),
                        self.model_blocker().unwrap_or_default(),
                    ),
                ),
                Some(
                    slot(
                        match self.model_views.look {
                            modelviews::ModelLook::Silhouettes => "Next model view",
                            modelviews::ModelLook::Solid => "Model to the next side",
                        },
                        short_key(k.model_view),
                        icons::SQUARES_FOUR,
                        ModelView,
                    )
                    .disabled_if(
                        self.model_blocker().is_some(),
                        self.model_blocker().unwrap_or_default(),
                    ),
                ),
                Some(
                    slot(
                        match self.model_views.look {
                            modelviews::ModelLook::Silhouettes => "Model in 3D",
                            modelviews::ModelLook::Solid => "Model as silhouettes",
                        },
                        short_key(k.model_look),
                        icons::CUBE_TRANSPARENT,
                        ModelLook,
                    )
                    .disabled_if(
                        self.model_blocker().is_some(),
                        self.model_blocker().unwrap_or_default(),
                    ),
                ),
                Some(
                    slot(
                        "Model onto the footprint",
                        short_key(k.model_on_footprint),
                        icons::ARROWS_IN,
                        ModelOnFootprint,
                    )
                    .disabled_if(
                        self.model_blocker().is_some(),
                        self.model_blocker().unwrap_or_default(),
                    ),
                ),
            ],
            ring_both: vec![
                Some(
                    slot("Accept", short_key(k.accept), icons::CHECK_CIRCLE, Accept).disabled_if(
                        self.accept_blocker().is_some(),
                        self.accept_blocker().unwrap_or_default(),
                    ),
                ),
                Some(
                    slot(
                        "Next to review",
                        short_key(k.next),
                        icons::SKIP_FORWARD,
                        NextToReview,
                    )
                    .disabled_if(
                        self.next_to_review().is_none(),
                        if self.rt.symbols.is_none() {
                            "No symbol list open: open a library or a board (left)"
                        } else {
                            "Nothing else in the list needs a review"
                        },
                    ),
                ),
                Some(footprint(slot(
                    "Write a note",
                    short_key(k.note),
                    icons::NOTE_PENCIL,
                    Note,
                ))),
                Some(
                    slot(
                        "Save the selection as DXF",
                        short_key(k.save_dxf),
                        icons::FLOPPY_DISK,
                        SaveDxf,
                    )
                    .disabled_if(
                        self.dxf_blocker().is_some(),
                        self.dxf_blocker().unwrap_or_default(),
                    ),
                ),
            ],
            free_hint: String::new(),
            ..Default::default()
        };
        if self.rt.confirm.is_some() {
            let why = "Accept's question is open: Write (Enter) or Cancel (Esc) first";
            for ring in [
                &mut menu.ring_left,
                &mut menu.ring_right,
                &mut menu.ring_both,
            ] {
                for s in ring.iter_mut().flatten() {
                    s.disabled = Some(why.into());
                }
            }
            menu.center_left = Some(Slot::new("Write · Enter", icons::FLOPPY_DISK, Write));
            menu.center_right = Some(Slot::new("Cancel · Esc", icons::X, Cancel));
        }
        menu
    }

    /// An action of the canvas, from its key or a pie slot; `at`: the place it is about (page points), `free`:
    /// Shift held, `lines`: Alt not held
    pub(super) fn act(
        &mut self,
        ctx: &egui::Context,
        action: Action,
        at: Option<[f32; 2]>,
        free: bool,
        lines: bool,
    ) {
        let pages = self.rt.pdf.as_ref().map_or(0, PdfDoc::page_count);
        match action {
            Action::FullWidth => {
                self.rt.fit_width = true;
                self.usage("full width");
            }
            Action::Ruler => {
                if let Some(at) = at {
                    self.ruler_key(at, free, lines);
                }
            }
            Action::RulerZoom => self.ruler_zoom_key(self.rt.canvas),
            Action::Scale => self.scale_key(),
            Action::Dimension => self.use_dimension_number(),
            Action::EndRuler => self.set_tool(Tool::Move),
            Action::Mode(t) => self.tool_key(t),
            Action::Rotate => {
                let place = self.moving_mut();
                place.rotation = (place.rotation + 90.0).rem_euclid(360.0);
            }
            Action::Mirror => {
                let place = self.moving_mut();
                place.mirror = !place.mirror;
            }
            Action::Blink => match self.moves_now() {
                modelviews::Moves::Model => self.model_views.blink = !self.model_views.blink,
                modelviews::Moves::Footprint => self.blink = !self.blink,
            },
            Action::CuLayer => self.cycle_cu_layer(),
            Action::Invert => {
                self.invert = Some(!self.page_inverted());
                self.usage("invert");
            }
            Action::PageUp => {
                if self.page > 0 {
                    self.page -= 1;
                    self.rt.fit_page = true;
                }
            }
            Action::PageDown => {
                if self.page + 1 < pages {
                    self.page += 1;
                    self.rt.fit_page = true;
                }
            }
            Action::Puck => {
                self.puck = match self.puck {
                    PuckMoves::Page => PuckMoves::Footprint,
                    PuckMoves::Footprint => PuckMoves::Page,
                };
                self.usage("puck moves");
            }
            Action::Accept => {
                if self.rt.confirm.is_none() && self.accept_blocker().is_none() {
                    self.accept(ctx);
                }
            }
            Action::NextToReview => {
                if let Some(i) = self.next_to_review() {
                    self.select_symbol(i, true);
                    self.usage("next");
                }
            }
            Action::Note => {
                self.rt.focus_note = true;
                self.usage("note key");
            }
            Action::SaveDxf => self.save_dxf(),
            Action::View3d => self.toggle_3d(),
            Action::ModelView => self.cycle_model_view(ctx.input(|i| i.time)),
            Action::ModelLook => self.toggle_look(),
            Action::HideFootprint => self.toggle_hidden(false),
            Action::HideModel => self.toggle_hidden(true),
            Action::XRay => self.toggle_xray(),
            Action::CentreSnap => self.toggle_centre_snap(),
            Action::Reload => self.reload_all(),
            Action::ModelOnFootprint => self.model_on_footprint(ctx.input(|i| i.time)),
            Action::Write => self.confirmed(ctx, true),
            Action::Cancel => self.confirmed(ctx, false),
        }
    }

    /// The SpaceMouse in the controls: whether it is there, what the puck moves, Calibrate and the mapping
    pub(super) fn puck_controls(&mut self, ui: &mut Ui) {
        let (line, connected) = self.rt.puck.status();
        let moves = self.puck_moves_line();
        SubPane::new("SpaceMouse")
            .id_salt("fp spacemouse")
            .summary(if connected { moves.as_str() } else { "not connected" })
            .tooltip(
                "The 3D mouse through spacenavd: what its puck moves, its mapping and calibration",
            )
            .default_open(false)
            .show(ui, |ui| {
                notice(ui, if connected { Tone::Good } else { Tone::Warn }, line).on_hover_text(
                    format!("spacenavd's socket: {}", self.rt.puck.socket_line()),
                );
                let k = short_key(self.keys().puck);
                let last = self.grab_name(self.aimed());
                PropertyRow::new("The puck moves")
                    .tooltip(format!("{k} switches"))
                    .show(ui, |ui| {
                        Segmented::new(&mut self.puck)
                            .id_salt("puck moves")
                            .item(
                                PuckMoves::Page,
                                "the page",
                                format!("its slide pans the view; nothing on it moves or turns; {k} switches"),
                            )
                            .item(
                                PuckMoves::Footprint,
                                "a thing",
                                format!(
                                    "it moves what is under the pointer, else what it was last over \
                                     ({last}, marked on the canvas), and turns the 3D model; the page stays; {k} \
                                     switches",
                                ),
                            )
                            .fill_width()
                            .show(ui);
                    });
                let calibrating = self.rt.puck.settings.calibrating();
                let live = self.rt.puck.axes;
                self.rt.puck.settings.ui(ui, Some(&live));
                if !calibrating && self.rt.puck.settings.calibrating() {
                    self.usage("puck calibrate");
                }
            });
    }

    /// The calibrate step's window while it is open; its mapping, once used, is the one in use, unsaved until Save
    /// to ~/.config or Save locally; closing the window with it unsaved asks (SPM-6)
    pub(super) fn calibration_window(&mut self, ctx: &egui::Context) {
        if self.rt.puck.settings.calibration_window(ctx) {
            self.usage("puck calibrated");
        }
        self.rt.puck.settings.leave_guard(ctx);
    }
}

#[cfg(test)]
#[path = "puck_tests.rs"]
mod tests;

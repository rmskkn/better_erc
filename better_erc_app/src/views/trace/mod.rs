//! The way of a signal (VIEW-6): from a net or a pin through the parts that pass it to its ends, across linked
//! boards. This file has the widget and what it keeps, `query.rs` what it asks, `follow.rs` how that is worked out,
//! `diagram.rs` how the answer is drawn.

mod diagram;
mod follow;
mod query;

pub use query::TraceQuery;

use crate::draw;
use crate::session::{Focus, Session};
use better_erc::workspace::{Item, ItemRef, Scope};
use diagram::{Canvas, counted};
use egui::DragValue;
use query::{Trace, Traced};
use std::collections::BTreeSet;
use std::sync::Arc;
use ve_app::prelude::*;
use ve_theme::{ActionButton, EmptyState, UiExt};

/// What the answer is called in the texts of the empty and loading states
const WHAT: &str = "signals";

/// How many parts a trace follows on one way before the person sets another limit
const PARTS_MAX: usize = 8;
/// The highest limit to set
const PARTS_LIMIT: usize = 32;

/// The way of the selected net's or pin's signal.
///
/// A net or pin selected in another view starts a new trace; one selected in this view does not, or a click would
/// take the picture away.
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct TraceView {
    start: Option<ItemRef>,
    parts_max: usize,
    #[serde(skip)]
    further: Vec<ItemRef>,
    /// The selection as this view knows it, so that another view's change shows
    #[serde(skip)]
    seen: Arc<BTreeSet<ItemRef>>,
    #[serde(skip)]
    last: Option<Arc<Traced>>,
    #[serde(skip)]
    canvas: Canvas,
}

impl Default for TraceView {
    fn default() -> TraceView {
        TraceView {
            start: None,
            parts_max: PARTS_MAX,
            further: Vec::new(),
            seen: Arc::default(),
            last: None,
            canvas: Canvas::default(),
        }
    }
}

impl TraceView {
    /// A view that stops after `parts_max` parts
    pub fn stopping_after(parts_max: usize) -> TraceView {
        TraceView {
            parts_max: parts_max.clamp(1, PARTS_LIMIT),
            ..TraceView::default()
        }
    }

    fn start_at(&mut self, start: ItemRef) {
        self.start = Some(start);
        self.further.clear();
        self.canvas.reset();
    }

    /// Starts at what another view selected
    fn follow_selection(&mut self, focus: &Focus) {
        if self.seen == focus.selection {
            return;
        }
        self.seen = focus.selection.clone();
        if let Some(item) = traceable(focus)
            && self.start.as_ref() != Some(item)
        {
            self.start_at(item.clone());
        }
    }

    fn toolbar(&mut self, ui: &mut Ui, focus: &Focus, traced: Option<&Traced>) {
        ui.horizontal_wrapped(|ui| {
            let selected = traceable(focus);
            let why_not = match selected {
                None => Some("Select a net or a pin first."),
                Some(item) if self.start.as_ref() == Some(item) => {
                    Some("The trace starts there already.")
                }
                Some(_) => None,
            };
            let again = ActionButton::new("Trace from here", "Start at the selected net or pin")
                .disabled_because(why_not);
            if ui.add(again).clicked()
                && let Some(item) = selected
            {
                self.start_at(item.clone());
            }
            let suffix = if self.parts_max == 1 { " part" } else { " parts" };
            let limit = DragValue::new(&mut self.parts_max)
                .range(1..=PARTS_LIMIT)
                .prefix("Up to ")
                .suffix(suffix);
            ui.add(limit).on_hover_text(
                "How many parts the trace follows on one way before it stops. Drag, or click to type.",
            );
            if let Some(Traced::Trace(trace)) = traced {
                let (summary, help) = summary(trace);
                ui.muted_label(summary).on_hover_text(help);
            }
        });
    }
}

#[typetag::serde(name = "trace")]
impl Widget for TraceView {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Signal trace"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        let session = Session::of(cx);
        let focus = session.focus();
        self.follow_selection(&focus);
        let projects = session.workspace().projects();
        // A signal crosses boards whatever the scope of the lists beside it
        let scope = match &self.start {
            Some(start) => Scope::System(start.project.clone()),
            None => Scope::Workspace,
        };
        let query = TraceQuery {
            start: self.start.clone(),
            parts_max: self.parts_max,
            further: self.further.clone(),
        };
        let traced = session.ask(&scope, &query).or_last(&mut self.last);

        let mut out = Vec::new();
        ui.push_id(id, |ui| {
            self.toolbar(ui, &focus, traced.value.as_deref());
            draw::content(
                ui,
                (&projects, &scope),
                (WHAT, &traced),
                &mut out,
                |ui, traced, out| match &**traced {
                    Traced::Trace(trace) => {
                        self.further
                            .extend(self.canvas.show(ui, &focus, trace, out));
                    }
                    other => nothing_to_follow(ui, other),
                },
            );
        });
        session.apply(out.iter().cloned());
        if out.iter().any(selects) {
            self.seen = session.focus().selection;
        }
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "Where the signal of the selected net or pin goes: through resistors, switches, level \
                    translators and connectors to the pins it ends at, also on linked boards."
                .into(),
            ..FrameSpec::default()
        }
    }
}

inventory::submit!(WidgetInfo {
    base_title: "Signal trace",
    group_path: "",
    tags: &["trace", "signal", "net", "follow", "path"],
    spawn_fn: || Box::<TraceView>::default(),
});

fn selects(request: &crate::session::Request) -> bool {
    use crate::session::Request;
    matches!(request, Request::Select(_) | Request::Toggle(_))
}

/// The first selected item a signal can start from
fn traceable(focus: &Focus) -> Option<&ItemRef> {
    let mut items = focus.selection.iter();
    items.find(|i| matches!(i.item, Item::Net(_) | Item::Pin { .. }))
}

/// What the trace has, and whether it is whole
fn summary(trace: &Trace) -> (String, &'static str) {
    let ends = trace.wires.iter().map(|w| w.ends.len()).sum();
    let stops = trace.wires.iter().filter(|w| w.left > 0).count();
    let all = format!(
        "{}, {}",
        counted(trace.wires.len(), "net"),
        counted(ends, "end")
    );
    match stops {
        0 => (all, "The whole signal: no limit stopped the trace"),
        _ => (
            format!("{all}. Stopped at {}", counted(stops, "net")),
            "The trace reached its limit. Click a box ‘Go on’ to follow the signal from there, or raise the limit.",
        ),
    }
}

fn nothing_to_follow(ui: &mut Ui, traced: &Traced) {
    let (title, text) = match traced {
        Traced::NoStart | Traced::Trace(_) => (
            "No net or pin is selected".to_owned(),
            "Select one in another view: its signal shows here with every part it passes.".to_owned(),
        ),
        Traced::Gone => (
            "The start is gone".to_owned(),
            "The net or pin is not in the open designs any more. Select another one.".to_owned(),
        ),
        Traced::NotConnected(pin) => (
            format!("{pin} is not connected"),
            "The pin is on no net, so no signal leaves it.".to_owned(),
        ),
        Traced::Power(net) => (
            format!("{net} is a supply"),
            "A rail or ground feeds parts and carries no signal. Select a signal net or a pin on one."
                .to_owned(),
        ),
    };
    let _nothing_to_click = EmptyState::new(title).text(text).show(ui);
}

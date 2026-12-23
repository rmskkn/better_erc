//! `DRAW` - How the sheet is drawn. The checks read the [`Scene`] of each sheet: item boxes and wire ties, with
//! the settings shared under `drawing.` declared here, named as the table at the top of `docs/checks/draw/index.md`.

use crate::meta::Param;
use crate::{Ctx, Location};
use erc_analysis::scene::{Item, Scene};
use erc_model::geometry::{Colour, Rect};
use erc_model::{Pt, Subject};

pub mod arrange;
mod block;
mod branch;
mod colour;
mod draw_1;
mod draw_10;
mod draw_11;
mod draw_12;
mod draw_13;
mod draw_14;
mod draw_15;
mod draw_16;
mod draw_17;
mod draw_18;
mod draw_19;
mod draw_2;
mod draw_20;
mod draw_21;
mod draw_22;
mod draw_23;
mod draw_24;
mod draw_25;
mod draw_26;
mod draw_27;
mod draw_28;
mod draw_29;
mod draw_3;
mod draw_30;
mod draw_31;
mod draw_32;
mod draw_33;
mod draw_34;
mod draw_35;
mod draw_36;
mod draw_37;
mod draw_37_leaders;
mod draw_38;
mod draw_39;
mod draw_4;
mod draw_40;
mod draw_41;
mod draw_42;
mod draw_43;
mod draw_44;
mod draw_45;
mod draw_46;
mod draw_47;
mod draw_48;
mod draw_49;
mod draw_5;
mod draw_50;
mod draw_51;
mod draw_52;
mod draw_53;
mod draw_54;
mod draw_56;
mod draw_57;
mod draw_58;
mod draw_59;
mod draw_6;
mod draw_7;
mod draw_8;
mod draw_9;
mod drawn_nets;
mod links;
mod moving;
mod overlap;
pub mod place;
mod repeat;
mod section;
mod sheet_frame;
mod wire_drawn;
mod wiring;

const MM: f64 = 1e6;

pub(crate) const CLEARANCE_PART: Param = Param {
    name: "drawing.clearance.part",
    default: 1.27,
    unit: "mm",
    doc: "margin around a symbol's body and its pins",
    choices: &[],
};

pub(crate) const CLEARANCE_POWER: Param = Param {
    name: "drawing.clearance.power",
    default: 1.27,
    unit: "mm",
    doc: "margin around a power or ground symbol and its name",
    choices: &[],
};

pub(crate) const CLEARANCE_SPACING: Param = Param {
    name: "drawing.clearance.spacing",
    default: 0.0,
    unit: "",
    doc: "tight: two parts' bodies, pins and fields need only the packed margin between them; sparse: their own margins",
    choices: &["tight", "sparse"],
};

pub(crate) const CLEARANCE_PACKED: Param = Param {
    name: "drawing.clearance.packed",
    default: 0.127,
    unit: "mm",
    doc: "margin around a part's body, pins and fields against another part's, in tight spacing",
    choices: &[],
};

/// The font a text that names none is measured in; read when the design is opened, not by a check
pub(crate) const FONT: Param = Param {
    name: "drawing.font",
    default: 0.0,
    unit: crate::meta::TEXT,
    doc: "font family a text that names none is measured in, as KiCad draws it (`KiCad Font`: the stroke font); \
          unset: KiCad's own default font (eeschema `appearance.default_font`)",
    choices: &[],
};

pub(crate) const CLEARANCE_TEXT: Param = Param {
    name: "drawing.clearance.text",
    default: 0.635,
    unit: "mm",
    doc: "margin around a field, a label, a pin name or number, a note box",
    choices: &[],
};

pub(crate) const ALIGN_WINDOW: Param = Param {
    name: "drawing.align.window",
    default: 20.32,
    unit: "mm",
    doc: "neighbourhood within which items must align exactly",
    choices: &[],
};

pub(crate) const ALIGN_SNAP: Param = Param {
    name: "drawing.align.snap",
    default: 5.08,
    unit: "mm",
    doc: "offsets below this (and above zero) are near misses",
    choices: &[],
};

pub(crate) const ALIGN_REACH: Param = Param {
    name: "drawing.align.reach",
    default: 0.5,
    unit: "",
    doc: "farthest apart two items may be and still be compared, as a share of the page's longer side",
    choices: &[],
};

pub(crate) const PIN_LEAD: Param = Param {
    name: "drawing.pin_lead",
    default: 1.27,
    unit: "mm",
    doc: "straight wire at a pin or power symbol before the first bend",
    choices: &[],
};

pub(crate) const fn weight(name: &'static str, default: f64, doc: &'static str) -> Param {
    Param {
        name,
        default,
        unit: "",
        doc,
        choices: &[],
    }
}

pub(crate) const W_LEN: Param = weight("drawing.route.w_len", 1.0, "cost per step of wire");

pub(crate) const W_BEND: Param = weight("drawing.route.w_bend", 2.0, "cost per bend");

pub(crate) const W_CROSS: Param = weight(
    "drawing.route.w_cross",
    4.0,
    "cost per crossing with another net",
);

pub(crate) const W_CROSS_NEAR: Param = weight(
    "drawing.route.w_cross_near",
    8.0,
    "cost of a crossing within one step of a pin end or a junction",
);

pub(crate) const MIN_SAVING: Param = weight(
    "drawing.route.min_saving",
    2.0,
    "cost a redraw must save to be worth a finding",
);

pub(crate) const STEP: Param = Param {
    name: "drawing.route.step",
    default: 2.54,
    unit: "mm",
    doc: "the grid step wire is counted in",
    choices: &[],
};

pub(crate) const HEADING_SIZE: Param = Param {
    name: "drawing.heading_size",
    default: 2.54,
    unit: "mm",
    doc: "height of a section heading; larger bold text is a title",
    choices: &[],
};

pub(crate) const SECTION_REACH: Param = Param {
    name: "drawing.section.reach",
    default: 5.08,
    unit: "mm",
    doc: "how far left of its heading a section's parts may stand",
    choices: &[],
};

pub(crate) const COLOUR_SLACK: Param = Param {
    name: "drawing.note.colour_slack",
    default: 8.0,
    unit: "counts",
    doc: "difference per colour channel a note box's or leader's stroke may have from its colour",
    choices: &[],
};

pub(crate) const FIELDS_PITCH: Param = Param {
    name: "drawing.fields.pitch",
    default: 2.0,
    unit: "mm",
    doc: "baseline-to-baseline distance between the lines of a field column, the same on every part",
    choices: &[],
};

pub(crate) const FIELDS_BODY_GAP: Param = Param {
    name: "drawing.fields.body_gap",
    default: 0.635,
    unit: "mm",
    doc: "space between a field column (or a packed part's Reference and Value) and the body and pins",
    choices: &[],
};

pub(crate) const FIELDS_STEP: Param = Param {
    name: "drawing.fields.step",
    default: 0.25,
    unit: "mm",
    doc: "grid field anchors are placed on, and the step a column slides or moves out by",
    choices: &[],
};

pub(crate) const FIELDS_GAP_MAX: Param = Param {
    name: "drawing.fields.gap_max",
    default: 2.0,
    unit: "mm",
    doc: "fields farther than this from their body are placed again",
    choices: &[],
};

pub(crate) const FIELDS_ENDS_RAISE: Param = Param {
    name: "drawing.fields.ends_raise",
    default: 1.27,
    unit: "mm",
    doc: "how far above a horizontal packed part's pin line its Reference and Value sit",
    choices: &[],
};

pub(crate) const FIELDS_HIDE_DEFAULTS: Param = Param {
    name: "drawing.fields.hide_defaults",
    default: 0.0,
    unit: "",
    doc: "in_the_way: a rating at its default is hidden only where the fields need room; always: wherever it is shown",
    choices: &["in_the_way", "always"],
};

/// The words a simulator directive starts with, as in ngspice and KiCad's simulator
const DIRECTIVES: &[&str] = &[
    ".ac", ".control", ".csparam", ".dc", ".disto", ".end", ".endc", ".ends", ".four", ".func",
    ".global", ".ic", ".include", ".lib", ".meas", ".measure", ".model", ".nodeset", ".noise",
    ".op", ".options", ".option", ".param", ".plot", ".print", ".probe", ".pz", ".save", ".sens",
    ".sp", ".step", ".subckt", ".temp", ".tf", ".title", ".tran",
];

/// Whether a text starts with a simulator directive
fn is_directive(text: &str) -> bool {
    let word = text.split_whitespace().next().unwrap_or("");
    DIRECTIVES.contains(&word.to_lowercase().as_str())
}

/// Whether a colour is this one, within `slack` counts per channel
fn near_colour(c: Colour, (r, g, b): (u8, u8, u8), slack: f64) -> bool {
    let d = |x: u8, y: u8| (x as f64 - y as f64).abs() <= slack;
    d(c.r, r) && d(c.g, g) && d(c.b, b)
}

/// A length setting in nanometres
fn nm(cx: &Ctx, meta: &crate::CheckMeta, p: &Param) -> i64 {
    (cx.param(meta, p.name) * MM).round() as i64
}

/// What a finding on a sheet is about: its sheet, or the board when the board's sheets do not name the file
fn sheet_subject(cx: &Ctx, scene: &Scene) -> Subject {
    scene.sheet.map_or(Subject::Board(cx.board_id), |s| {
        Subject::Sheet(cx.board_id, s)
    })
}

/// `R1 Value at x 12.7 y 25.4`, in the run's units
fn at(cx: &Ctx, item: &Item, p: Pt) -> String {
    format!("{} at {}", item.name, cx.units().xy(p.x, p.y))
}

/// Where an item is, on the point of interest
fn location(scene: &Scene, item: &Item, p: Pt) -> Location {
    Location {
        file: scene.geometry.file.clone(),
        what: item.name.clone(),
        line: item.line,
        at: Some((p.x as f64 / MM, p.y as f64 / MM)),
        related: None,
    }
}

/// A finding on one item, at a point of it
fn one<'c, 'a>(
    cx: &'c Ctx<'a>,
    meta: &'static crate::CheckMeta,
    scene: &Scene,
    item: &Item,
    p: Pt,
) -> crate::finding::FindingBuilder<'c, 'a> {
    let sheet = sheet_subject(cx, scene);
    cx.finding(meta)
        .subject(sheet)
        .scene_item(sheet, item)
        .location(location(scene, item, p))
}

/// The body item of a symbol of the scene
fn body_of<'s>(scene: &'s Scene, symbol: usize) -> Option<&'s Item> {
    let mut own = scene.items.iter().filter(|i| i.owner == Some(symbol));
    own.find(|i| i.kind == erc_analysis::scene::ItemKind::Body)
}

/// A point of the box to name for the item: its centre, or the part of a wire next to `near`
fn near_point(item: &Item, near: Rect) -> Pt {
    if item.kind.is_wire() {
        let c = near.center();
        Pt::new(
            c.x.clamp(item.rect.min.x, item.rect.max.x),
            c.y.clamp(item.rect.min.y, item.rect.max.y),
        )
    } else {
        item.rect.center()
    }
}

//! `DRAW-32` Free-standing text, or a note that is of no kind (TODO, Information, Caution, Debug, Critical, Layout,
//! Cost, Ref, Spec) by its box's stroke colour or its text's prefix

use super::block::is_cost;
use super::draw_50::note_id;
use super::{COLOUR_SLACK, HEADING_SIZE, is_directive, near_colour, nm, one};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::{Item, ItemKind as K, Scene};
use erc_model::geometry::{DrawnTextBox, Text};

pub struct Draw32;

pub(super) const GROUP_HEADING_SIZE: Param = Param {
    name: "drawing.group_heading_size",
    default: 1.905,
    unit: "mm",
    doc: "height of a group heading inside a section",
    choices: &[],
};

/// A colour setting of a note kind
const fn colour(name: &'static str, doc: &'static str) -> Param {
    Param {
        name,
        default: 0.0,
        unit: COLOUR,
        doc,
        choices: &[],
    }
}

const TODO: Param = colour(
    "drawing.note.colour.todo",
    "stroke colour of a TODO note box; unset: a legend box's, else rgb(0, 131, 143)",
);
const INFORMATION: Param = colour(
    "drawing.note.colour.information",
    "stroke colour of an Information note box; unset: a legend box's, else rgb(110, 110, 110)",
);
const CAUTION: Param = colour(
    "drawing.note.colour.caution",
    "stroke colour of a Caution note box; unset: a legend box's, else rgb(167, 118, 1)",
);
const DEBUG: Param = colour(
    "drawing.note.colour.debug",
    "stroke colour of a Debug note box; unset: a legend box's, else rgb(232, 113, 10)",
);
const CRITICAL: Param = colour(
    "drawing.note.colour.critical",
    "stroke colour of a Critical note box; unset: a legend box's, else rgb(210, 40, 70)",
);
const LAYOUT: Param = colour(
    "drawing.note.colour.layout",
    "stroke colour of a Layout note box; unset: a legend box's, else rgb(21, 101, 192)",
);
const COST: Param = colour(
    "drawing.note.colour.cost",
    "stroke colour of a Cost note box; unset: a legend box's, else none",
);
const REF: Param = colour(
    "drawing.note.colour.ref",
    "stroke colour of a Ref note box (a pointer to notes elsewhere); unset: a legend box's, else rgb(230, 0, 160)",
);
const SPEC: Param = colour(
    "drawing.note.colour.spec",
    "stroke colour of a Spec note box (a section's design values); unset: a legend box's, else rgb(56, 142, 60)",
);

static META: CheckMeta = CheckMeta {
    id: "DRAW-32",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[
        HEADING_SIZE,
        GROUP_HEADING_SIZE,
        COLOUR_SLACK,
        TODO,
        INFORMATION,
        CAUTION,
        DEBUG,
        CRITICAL,
        LAYOUT,
        COST,
        REF,
        SPEC,
    ],
};

/// A note kind of the drawing guide
struct Kind {
    name: &'static str,
    /// The other name a prefix or a legend may give it
    alias: Option<&'static str>,
    /// The setting of its stroke colour
    setting: Param,
    /// Its stroke colour when neither the setting nor a legend box gives one
    default: Option<(u8, u8, u8)>,
    /// Earlier default colours a box may still have: accepted as this kind when the default is in force
    earlier: &'static [(u8, u8, u8)],
}

/// The note kinds
const KINDS: [Kind; 9] = [
    Kind {
        name: "TODO",
        alias: None,
        setting: TODO,
        default: Some((0, 131, 143)),
        earlier: &[],
    },
    Kind {
        name: "Information",
        alias: Some("Info"),
        setting: INFORMATION,
        default: Some((110, 110, 110)),
        // this grey, which drops to 2.1:1 on the dark theme
        earlier: &[(72, 72, 72)],
    },
    Kind {
        name: "Caution",
        alias: None,
        setting: CAUTION,
        default: Some((167, 118, 1)),
        earlier: &[],
    },
    Kind {
        name: "Debug",
        alias: None,
        setting: DEBUG,
        default: Some((232, 113, 10)),
        earlier: &[],
    },
    Kind {
        name: "Critical",
        alias: None,
        setting: CRITICAL,
        default: Some((210, 40, 70)),
        earlier: &[],
    },
    Kind {
        name: "Layout",
        alias: None,
        setting: LAYOUT,
        default: Some((21, 101, 192)),
        earlier: &[],
    },
    Kind {
        name: "Cost",
        alias: None,
        setting: COST,
        default: None,
        earlier: &[],
    },
    Kind {
        name: "Ref",
        alias: None,
        setting: REF,
        default: Some((230, 0, 160)),
        earlier: &[],
    },
    Kind {
        name: "Spec",
        alias: None,
        setting: SPEC,
        default: Some((56, 142, 60)),
        earlier: &[],
    },
];

/// The index of the Information kind in [`KINDS`]: a solid box in its colour is the old parameter box, now a Spec
const INFORMATION_KIND: usize = 1;

/// The index of the Cost kind in [`KINDS`]
const COST_KIND: usize = 6;

/// The index of the Ref kind in [`KINDS`]
const REF_KIND: usize = 7;

/// The kind a word names, case ignored
fn kind_named(word: &str) -> Option<usize> {
    let word = word.trim();
    KINDS.iter().position(|k| {
        word.eq_ignore_ascii_case(k.name) || k.alias.is_some_and(|a| word.eq_ignore_ascii_case(a))
    })
}

/// The kind a text's prefix names: its first word, ended by a colon (`TODO: fit R5`, `info:`)
fn prefix_kind(text: &str) -> Option<usize> {
    let (head, _) = text.trim_start().split_once(':')?;
    if head.contains(char::is_whitespace) {
        return None;
    }
    kind_named(head)
}

/// Whether a text points at notes elsewhere: it starts with `See` and a list of note ids (`See N4`, `see N12, N14`)
fn is_ref(text: &str) -> bool {
    let mut words = text.split_whitespace();
    let see = words.next().is_some_and(|w| w.eq_ignore_ascii_case("see"));
    let id = words
        .next()
        .map(|w| w.trim_end_matches([',', '.', ';', ':']))
        .and_then(note_id);
    see && id.is_some()
}

/// The kind a legend box defines: its whole text is the kind's name, a colon after it or not (`Caution`, `TODO:`)
pub(super) fn legend_kind(text: &str) -> Option<usize> {
    let t = text.trim();
    kind_named(t.strip_suffix(':').unwrap_or(t))
}

/// The kind a note box heading names: its first word, a colon after it or not (`Caution`, `Caution: back-feed`)
fn heading_kind(text: &str) -> Option<usize> {
    let word = text
        .trim_start()
        .split([':', ' ', '\n'])
        .next()
        .unwrap_or("");
    kind_named(word)
}

/// A kind's stroke colours: the one in force first, then the earlier defaults it still accepts; empty when it has
/// none
type KindColours = [Vec<(u8, u8, u8)>; KINDS.len()];

/// A legend box's stroke colour and the path of its sheet
type LegendBox = ((u8, u8, u8), String);

/// Where a kind's colour came from
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Source {
    /// The project's `drawing.note.colour.<kind>`
    Setting,
    /// A legend box on the sheet of this path
    Legend(String),
    /// The drawing guide's colour
    Default,
    /// No colour: the kind is known by prefix only
    None,
}

/// The stroke colour of each kind and where it came from: its setting, else the first legend box of the board, else
/// its default
fn kind_colours(cx: &Ctx) -> (KindColours, [Source; KINDS.len()]) {
    let mut legend: [Option<LegendBox>; KINDS.len()] = std::array::from_fn(|_| None);
    for scene in cx.scenes() {
        let sheet = scene
            .sheet
            .map_or_else(|| "/".to_owned(), |s| cx.board().sheet_path(s));
        for b in &scene.geometry.text_boxes {
            if let (Some(k), Some(c)) = (legend_kind(&b.text.text), b.stroke.colour) {
                legend[k].get_or_insert(((c.r, c.g, c.b), sheet.clone()));
            }
        }
    }
    let mut sources: [Source; KINDS.len()] = std::array::from_fn(|_| Source::None);
    let colours = std::array::from_fn(|i| {
        let k = &KINDS[i];
        let set = cx.colour(&META, k.setting.name).map(|c| (c.r, c.g, c.b));
        let (colour, source) = match (set, &legend[i], k.default) {
            (Some(c), _, _) => (vec![c], Source::Setting),
            (None, Some((c, sheet)), _) => (vec![*c], Source::Legend(sheet.clone())),
            (None, None, Some(c)) => (
                std::iter::once(c)
                    .chain(k.earlier.iter().copied())
                    .collect(),
                Source::Default,
            ),
            (None, None, None) => (Vec::new(), Source::None),
        };
        sources[i] = source;
        colour
    });
    (colours, sources)
}

/// The run's note on where the kinds' colours came from: `note colours (DRAW-32): TODO, Ref from the legend on
/// /Notes/; Information from drawing.note.colour; the others the drawing guide's`
fn colour_note(sources: &[Source; KINDS.len()]) -> String {
    let mut by_source: std::collections::BTreeMap<&Source, Vec<&str>> = Default::default();
    for (k, s) in KINDS.iter().zip(sources) {
        by_source.entry(s).or_default().push(k.name);
    }
    let parts: Vec<String> = by_source
        .iter()
        .map(|(s, kinds)| {
            let kinds = kinds.join(", ");
            match s {
                Source::Setting => format!("{kinds} from drawing.note.colour"),
                Source::Legend(sheet) => format!("{kinds} from the legend on {sheet}"),
                Source::Default => format!("{kinds} the drawing guide's defaults"),
                Source::None => format!("{kinds} none (prefix only)"),
            }
        })
        .collect();
    format!("note colours (DRAW-32): {}", parts.join("; "))
}

/// What is wrong with a free text item, if anything
fn free_text(
    cx: &Ctx,
    scene: &Scene,
    item: &Item,
    t: &Text,
    heading: (i64, i64),
) -> Option<String> {
    if t.text.trim_start().starts_with('.') {
        return (!is_directive(t.text.trim_start())).then(|| {
            format!(
                "{} starts with a dot and is no simulator directive",
                item.name
            )
        });
    }
    let in_box = scene
        .items
        .iter()
        .any(|o| o.kind == K::TextBox && scene.grouped(item, o));
    let mut sheets = scene.items.iter().filter(|o| o.kind == K::Sheet);
    let caption = sheets.any(|o| o.rect.contains(t.bbox.min) && o.rect.contains(t.bbox.max));
    let is_heading = t.size.0 >= heading.0.min(heading.1);
    let box_heading = in_box && (t.bold || heading_kind(&t.text).is_some());
    let tagged = is_cost(&t.text) || is_ref(&t.text) || prefix_kind(&t.text).is_some();
    if caption || is_heading || box_heading || tagged {
        return None;
    }
    Some(format!(
        "{} stands free at {}: no heading, no cost line, no kind prefix",
        item.name,
        cx.units().len(t.size.0)
    ))
}

/// What is wrong with a text box, if anything
fn note_box(
    scene: &Scene,
    item: &Item,
    b: &DrawnTextBox,
    colours: &KindColours,
    slack: f64,
) -> Option<String> {
    let stroke = b.stroke.colour;
    let near =
        |k: &[(u8, u8, u8)]| stroke.is_some_and(|c| k.iter().any(|k| near_colour(c, *k, slack)));
    if b.stroke.style == "solid" && near(&colours[INFORMATION_KIND]) {
        return Some(format!(
            "{} is a parameter box in the old style, solid in the Information colour: make it a Spec note",
            item.name
        ));
    }
    let by_colour: Vec<usize> = (0..KINDS.len()).filter(|i| near(&colours[*i])).collect();
    let heading = || {
        let texts = scene.items.iter().filter(|i| i.kind == K::Text);
        texts
            .zip(&scene.geometry.texts)
            .filter(|(t, _)| scene.grouped(item, t))
            .find_map(|(_, t)| heading_kind(&t.text.text))
    };
    let text = &b.text.text;
    let by_word = prefix_kind(text)
        .or_else(|| legend_kind(text))
        .or_else(|| is_cost(text).then_some(COST_KIND))
        .or_else(|| is_ref(text).then_some(REF_KIND))
        .or_else(heading);
    match (by_colour.first(), by_word) {
        (None, None) => Some(format!(
            "{} is of no note kind: its stroke is no kind's colour and its text has no kind prefix",
            item.name
        )),
        (Some(c), Some(w)) if !by_colour.contains(&w) => Some(format!(
            "{} has a {} stroke but reads as {}",
            item.name, KINDS[*c].name, KINDS[w].name
        )),
        _ => None,
    }
}

/// How to fix a finding: the prefixes, and the colours of the kinds that have one
fn fix(colours: &KindColours) -> String {
    let prefixes: Vec<String> = KINDS.iter().map(|k| format!("{}:", k.name)).collect();
    let strokes: Vec<String> = KINDS
        .iter()
        .zip(colours)
        .filter_map(|(k, c)| {
            c.first()
                .map(|(r, g, b)| format!("{} rgb({r}, {g}, {b})", k.name))
        })
        .collect();
    format!(
        "start the text with a kind ({}), or put it in a box of a kind's stroke ({}); a heading is {} or larger",
        prefixes.join(", "),
        strokes.join(", "),
        GROUP_HEADING_SIZE.name
    )
}

impl Check for Draw32 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Free text that is neither a section or group heading, nor a note heading in a group with its box, nor a
    /// sheet box's caption, nor a simulator directive, nor a cost line, nor a pointer to notes, nor of a kind by its
    /// prefix; text boxes of no
    /// kind by stroke colour or prefix, or whose colour and prefix name different kinds.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let heading = (
            nm(cx, &META, &HEADING_SIZE),
            nm(cx, &META, &GROUP_HEADING_SIZE),
        );
        let slack = cx.param(&META, COLOUR_SLACK.name);
        let (colours, sources) = kind_colours(cx);
        cx.note(colour_note(&sources));
        let fix = fix(&colours);
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let g = scene.geometry;
            let texts = scene.items.iter().filter(|i| i.kind == K::Text);
            for (item, t) in texts.zip(&g.texts) {
                if let Some(m) = free_text(cx, scene, item, &t.text, heading) {
                    let f = one(cx, &META, scene, item, t.text.at);
                    out.push(f.message(m).fix(fix.clone()).build());
                }
            }
            let boxes = scene.items.iter().filter(|i| i.kind == K::TextBox);
            for (item, b) in boxes.zip(&g.text_boxes) {
                if let Some(m) = note_box(scene, item, b, &colours, slack) {
                    let f = one(cx, &META, scene, item, b.rect.min);
                    out.push(f.message(m).fix(fix.clone()).build());
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw32));

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::testing::{fingerprints_of, fingerprints_of_with};

    /// A sheet with these items
    pub(in crate::draw) fn sheet(items: &[String]) -> String {
        format!(
            "(kicad_sch (version 20231120) (generator \"eeschema\") (generator_version \"8.0\") \
             (uuid \"e3200000-0000-4000-8000-000000000000\") (paper \"A4\") (lib_symbols) \
             {} (sheet_instances (path \"/\" (page \"1\"))))",
            items.concat()
        )
    }

    /// A free text at row `n`, of this size, not bold
    fn text(n: u32, s: &str, size: f64) -> String {
        format!(
            "(text \"{s}\" (exclude_from_sim yes) (at 30.48 {} 0) \
             (effects (font (size {size} {size})) (justify left bottom)) \
             (uuid \"e3200000-0000-4000-8000-0000000001{n:02}\"))",
            10 * n
        )
    }

    /// A dashed text box at row `n` with this stroke colour
    pub(in crate::draw) fn text_box(n: u32, s: &str, (r, g, b): (u8, u8, u8)) -> String {
        format!(
            "(text_box \"{s}\" (exclude_from_sim yes) (at 120 {} 0) (size 38.1 7.62) \
             (stroke (width 0.1524) (type dash) (color {r} {g} {b} 1)) (fill (type none)) \
             (effects (font (size 1.27 1.27)) (justify left top)) \
             (uuid \"e3200000-0000-4000-8000-0000000002{n:02}\"))",
            10 * n
        )
    }

    /// The options of a run with the Information colour set
    fn information(colour: &str) -> crate::RunOptions {
        let mut opts = crate::RunOptions::default();
        opts.config.set_text(INFORMATION.name, colour).unwrap();
        opts
    }

    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&Draw32, "draw-32_free_text"),
            [
                "DRAW-32:item text \".notes for later\"|sheet /",
                "DRAW-32:item text \"A loose remark\"|sheet /",
                "DRAW-32:item text box \"Keep this short\"|sheet /",
                "DRAW-32:item text box \"No kind at all\"|sheet /"
            ]
        );
    }

    #[test]
    fn prefixes() {
        assert_eq!(prefix_kind("TODO: fit R5"), Some(0));
        assert_eq!(prefix_kind("info:keep"), Some(1));
        assert_eq!(prefix_kind("CAUTION : no"), None);
        assert_eq!(prefix_kind("Cost: $1 each"), Some(COST_KIND));
        assert_eq!(prefix_kind("TODO fit R5"), None);
        assert_eq!(prefix_kind("I2C: 0x48"), None);
        assert_eq!(legend_kind("Layout:"), Some(5));
        assert_eq!(legend_kind("Layout: short"), None);
    }

    #[test]
    fn prefixed_text_and_boxes_are_notes() {
        let items = [
            text(1, "Debug: J3 shorts the boot pin", 1.27),
            text(2, "A loose remark", 1.27),
            text_box(1, "TODO: pick the TVS", (1, 2, 3)),
            text_box(2, "No kind at all", (1, 2, 3)),
            text_box(3, "Critical: 5 V max", (167, 118, 1)),
        ];
        assert_eq!(
            fingerprints_of(&Draw32, &sheet(&items)),
            [
                "DRAW-32:item text \"A loose remark\"|sheet /",
                "DRAW-32:item text box \"Critical: 5 V max\"|sheet /",
                "DRAW-32:item text box \"No kind at all\"|sheet /"
            ]
        );
    }

    #[test]
    fn cost_lines_and_unbolded_headings_pass() {
        let items = [
            text(1, "$0.030 @25 · $0.014 @1k", 1.27),
            text(2, "Sheet: $1.29 @25", 1.27),
            text(3, "MCU STM32G0", 2.54),
            text(4, "Port 1 - MCU", 1.905),
            text(5, "Vsense RCPT", 1.27),
            text_box(1, "$0.706 @25 · $0.303 @1k", (1, 2, 3)),
        ];
        assert_eq!(
            fingerprints_of(&Draw32, &sheet(&items)),
            ["DRAW-32:item text \"Vsense RCPT\"|sheet /"]
        );
    }

    #[test]
    fn pointers_to_notes_are_ref() {
        assert!(is_ref("See N4"));
        assert!(is_ref("see N12, N14"));
        assert!(is_ref("See N18 for fw impl."));
        assert!(!is_ref("user hack, see N16"));
        assert!(!is_ref("See the datasheet"));
        let items = [
            text(1, "See N4", 1.27),
            text_box(1, "see N12, N14", (1, 2, 3)),
            text_box(2, "user hack, see N16", (230, 0, 160)),
            text_box(3, "Keep R5 at 10k", (230, 0, 160)),
            text_box(4, "Ref: pinout in N2", (1, 2, 3)),
        ];
        assert_eq!(
            fingerprints_of(&Draw32, &sheet(&items)),
            Vec::<String>::new()
        );
    }

    #[test]
    fn information_is_dark_grey_and_a_solid_grey_box_is_an_old_parameter_box() {
        let solid = text_box(2, "R1 = 10k", (110, 110, 110)).replace("(type dash)", "(type solid)");
        let items = [
            text_box(1, "How the divider was found", (110, 110, 110)),
            solid,
            text_box(3, "Vout = 3.3 V", (56, 142, 60)),
        ];
        assert_eq!(
            fingerprints_of(&Draw32, &sheet(&items)),
            ["DRAW-32:item text box \"R1 = 10k\"|sheet /"]
        );
        let earlier = sheet(&[text_box(1, "Earlier grey", (72, 72, 72))]);
        assert_eq!(
            fingerprints_of(&Draw32, &earlier),
            Vec::<String>::new(),
            "this grey is still Information by default"
        );
        let other = sheet(&[text_box(1, "Other grey", (40, 40, 40))]);
        assert_eq!(
            fingerprints_of(&Draw32, &other),
            ["DRAW-32:item text box \"Other grey\"|sheet /"]
        );
        assert_eq!(
            fingerprints_of_with(&Draw32, &earlier, &information("rgb(110, 110, 110)")),
            ["DRAW-32:item text box \"Earlier grey\"|sheet /"],
            "a set colour replaces the earlier ones"
        );
    }

    #[test]
    fn colour_sources_are_noted() {
        let mut sources: [Source; KINDS.len()] = std::array::from_fn(|_| Source::Default);
        sources[0] = Source::Legend("/Notes/".to_owned());
        sources[1] = Source::Setting;
        sources[COST_KIND] = Source::None;
        assert_eq!(
            colour_note(&sources),
            "note colours (DRAW-32): Information from drawing.note.colour; TODO from the legend on /Notes/; \
             Caution, Debug, Critical, Layout, Ref, Spec the drawing guide's defaults; Cost none (prefix only)"
        );
    }

    #[test]
    fn colour_from_the_setting() {
        let schematic = sheet(&[text_box(1, "Gain = 0.1394", (90, 90, 90))]);
        assert_eq!(
            fingerprints_of(&Draw32, &schematic),
            ["DRAW-32:item text box \"Gain = 0.1394\"|sheet /"]
        );
        let opts = information("rgb(90, 90, 90)");
        assert_eq!(
            fingerprints_of_with(&Draw32, &schematic, &opts),
            Vec::<String>::new()
        );
        let mut opts = crate::RunOptions::default();
        assert!(opts.config.set_text(INFORMATION.name, "#484848").is_err());
    }

    #[test]
    fn colour_from_a_legend_box() {
        let note = text_box(1, "Gain = 0.1394", (0, 150, 60));
        let legend = text_box(2, "Info:", (0, 150, 60));
        assert_eq!(
            fingerprints_of(&Draw32, &sheet(std::slice::from_ref(&note))),
            ["DRAW-32:item text box \"Gain = 0.1394\"|sheet /"]
        );
        let both = sheet(&[note, legend]);
        assert_eq!(fingerprints_of(&Draw32, &both), Vec::<String>::new());
        assert_eq!(
            fingerprints_of_with(&Draw32, &both, &information("rgb(110, 110, 110)")),
            ["DRAW-32:item text box \"Gain = 0.1394\"|sheet /"],
            "the setting wins over the legend"
        );
    }

    #[test]
    fn the_run_notes_a_legend_and_its_sheet() {
        let both = sheet(&[
            text_box(1, "Gain = 0.1394", (0, 150, 60)),
            text_box(2, "Info:", (0, 150, 60)),
        ]);
        let report = crate::testing::report_of(&Draw32, &both);
        let notes: Vec<&str> = report.notes.iter().map(|n| n.message.as_str()).collect();
        assert!(
            notes
                .iter()
                .any(|n| n.contains("Information from the legend on /")),
            "{notes:?}"
        );
    }
}

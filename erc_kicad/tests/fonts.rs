//! Text widths in an outline font against KiCad's own: `kicad-cli sch export svg` writes each text's string with
//! its advance width (`textLength`), which for an outline font is exactly the width KiCad measures. The default
//! font is IBM Plex Sans (shipped in `tests/fixtures/fonts`, SIL Open Font License); kicad-cli finds it among the
//! system's fonts. Skipped with a message when kicad-cli or a system copy of IBM Plex Sans is missing.

use erc_model::geometry::SheetGeometry;
use erc_model::{DirFiles, Files, ImportOptions, MemFiles};
use std::path::{Path, PathBuf};
use std::process::Command;

const PLEX: &str = "IBM Plex Sans";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn opts(default_font: Option<&str>) -> ImportOptions {
    ImportOptions {
        default_font: default_font.map(str::to_owned),
        font_dirs: vec![fixtures().join("fonts")],
        ..ImportOptions::default()
    }
}

fn sheet(file: &str, opts: &ImportOptions) -> (SheetGeometry, Vec<erc_model::ImportNote>) {
    sheet_of(&DirFiles(fixtures()), file, opts)
}

fn sheet_of(
    files: &dyn Files,
    file: &str,
    opts: &ImportOptions,
) -> (SheetGeometry, Vec<erc_model::ImportNote>) {
    let imported = erc_kicad::project::read(files, file, opts).unwrap();
    let mut geometry = imported.design.boards[0].geometry.clone().unwrap();
    (geometry.sheets.remove(0), imported.notes)
}

/// The width of each free text and label, by its string, in millimetres
fn widths(s: &SheetGeometry) -> Vec<(String, f64)> {
    let texts = s.texts.iter().map(|t| &t.text);
    let labels = s.labels.iter().map(|l| &l.text);
    texts
        .chain(labels)
        .map(|t| {
            let b = t.bbox;
            let long = if t.vertical { b.height() } else { b.width() };
            (t.text.clone(), long as f64 / 1e6)
        })
        .collect()
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Each `<text>` of an SVG export: its string with the markup KiCad keeps there, and its `textLength`
fn lengths(svg: &str) -> Vec<(String, f64)> {
    let flat = svg.replace('\n', " ");
    flat.split("<text ")
        .skip(1)
        .filter_map(|t| {
            let len = t.split("textLength=\"").nth(1)?.split('"').next()?;
            let text = t.split_once('>')?.1.split("</text>").next()?;
            Some((unescape(text), len.parse().ok()?))
        })
        .collect()
}

/// The fixture exported by kicad-cli with IBM Plex Sans as the default font; `None` when it cannot be
fn kicad_lengths(file: &str) -> Option<Vec<(String, f64)>> {
    let out = std::env::temp_dir().join(format!("berc-fonts-{}-{file}", std::process::id()));
    let config = out.join("config/10.0");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("eeschema.json"),
        format!(r#"{{"appearance":{{"default_font":"{PLEX}"}}}}"#),
    )
    .unwrap();
    let matched = Command::new("fc-match")
        .args(["-f", "%{family}", PLEX])
        .output();
    if !matched.is_ok_and(|m| String::from_utf8_lossy(&m.stdout).contains(PLEX)) {
        eprintln!("{PLEX} is not installed: widths not compared with KiCad");
        return None;
    }
    let export = Command::new("kicad-cli")
        .env("KICAD_CONFIG_HOME", out.join("config"))
        .args(["sch", "export", "svg", "-e", "-n", "-o"])
        .arg(&out)
        .arg(fixtures().join(file))
        .output();
    let Ok(export) = export else {
        eprintln!("kicad-cli not installed: widths not compared with KiCad");
        return None;
    };
    assert!(export.status.success(), "{export:?}");
    let svg = std::fs::read_to_string(out.join(file.replace(".kicad_sch", ".svg"))).unwrap();
    let _ = std::fs::remove_dir_all(&out);
    Some(lengths(&svg))
}

/// Every text of the fixture as wide as KiCad draws it, to 0.1 % or 2 µm: the face's own (`DejaVu Sans`, `KiCad
/// Font`) or the default font, bold and italic faces, kerning, sub- and superscripts, an overbar
#[test]
fn widths_match_kicad_output() {
    let Some(kicad) = kicad_lengths("fonts.kicad_sch") else {
        return;
    };
    let (s, _) = sheet("fonts.kicad_sch", &opts(Some(PLEX)));
    let ours = widths(&s);
    let shown = |t: &str| {
        t.replace("~{", "")
            .replace("_{", "")
            .replace("^{", "")
            .replace('}', "")
    };
    let mut worst = (0.0, String::new());
    for (text, length) in &kicad {
        let Some((_, w)) = ours.iter().find(|(t, _)| *t == shown(text)) else {
            continue;
        };
        // The stroke font's textLength has its pen width on both ends
        let length = if text == "Stroke face" {
            length - 0.2032
        } else {
            *length
        };
        let off = (w - length).abs();
        if off > worst.0 {
            worst = (off, text.clone());
        }
        assert!(
            off < (length * 1e-3).max(0.002),
            "{text}: ours {w:.4} mm, KiCad's {length:.4} mm"
        );
    }
    assert!(kicad.len() >= 14, "only {} texts compared", kicad.len());
    eprintln!("largest difference {:.4} mm ({})", worst.0, worst.1);
}

/// Without a default font, and with KiCad's own name for it, texts are measured in the stroke font; a family the
/// system does not have is the stroke font too, said once in a note. The text with a face of its own names the
/// font shipped with the tests here, so no font of the system is needed
#[test]
fn stroke_font_unless_an_outline_one_is_named() {
    const FILE: &str = "fonts.kicad_sch";
    let text = std::fs::read_to_string(fixtures().join(FILE)).unwrap();
    let own_face = "(face \"DejaVu Sans\")";
    assert!(text.contains(own_face), "the fixture's own face changed");
    let shipped = text.replace(own_face, &format!("(face \"{PLEX}\")"));
    let files = MemFiles::default().with(FILE, shipped);
    let read = |default_font: Option<&str>| sheet_of(&files, FILE, &opts(default_font));

    let (stroke, notes) = read(None);
    let (named, _) = read(Some("KiCad Font"));
    assert_eq!(widths(&stroke), widths(&named));
    assert!(
        notes.iter().all(|n| !n.at.starts_with("font ")),
        "{notes:?}"
    );
    let (plex, _) = read(Some(PLEX));
    let width = |s: &SheetGeometry, t: &str| widths(s).into_iter().find(|w| w.0 == t).unwrap().1;
    assert!(width(&plex, "User switch") < width(&stroke, "User switch") * 0.9);
    assert_eq!(width(&plex, "Stroke face"), width(&stroke, "Stroke face"));

    let (missing, notes) = read(Some("No Such Family"));
    assert_eq!(widths(&missing), widths(&stroke));
    let font_notes: Vec<_> = notes.iter().filter(|n| n.at.starts_with("font ")).collect();
    assert_eq!(font_notes.len(), 1, "{notes:?}");
    assert_eq!(font_notes[0].at, "font No Such Family");
}

/// The geometry fixture with IBM Plex Sans as the default font: fields, pin names and numbers, labels and texts
/// at their sizes and turns are as wide as KiCad draws them. A text's box is matched by its string and either
/// side, the turn left aside; a multi-line text is one `<text>` per line there and is left out.
#[test]
fn every_text_of_a_sheet_matches_kicad_output() {
    let Some(kicad) = kicad_lengths("geometry.kicad_sch") else {
        return;
    };
    let (s, _) = sheet("geometry.kicad_sch", &opts(Some(PLEX)));
    let mut ours: Vec<(String, erc_model::geometry::Rect)> = Vec::new();
    for sym in &s.symbols {
        for f in sym.fields.iter().filter(|f| !f.hidden) {
            ours.push((f.text.text.clone(), f.text.bbox));
        }
        for p in &sym.pins {
            ours.extend(p.name_box.map(|b| (p.name.clone(), b)));
            ours.extend(p.number_box.map(|b| (p.number.clone(), b)));
        }
    }
    let texts = s.texts.iter().map(|t| &t.text);
    ours.extend(
        texts
            .chain(s.labels.iter().map(|l| &l.text))
            .map(|t| (t.text.clone(), t.bbox)),
    );
    let mut compared = 0;
    for (text, length) in &kicad {
        let off = ours
            .iter()
            .filter(|(t, _)| t == text)
            .flat_map(|(_, b)| [b.width(), b.height()])
            .map(|w| (w as f64 / 1e6 - length).abs())
            .fold(f64::MAX, f64::min);
        if off == f64::MAX {
            continue;
        }
        compared += 1;
        assert!(
            off < 0.002,
            "{text}: {off:.4} mm off KiCad's {length:.4} mm"
        );
    }
    assert!(compared >= 300, "only {compared} texts compared");
}

/// A free text's box covers its letters where KiCad draws them: lifted above its anchor by a fixed 0.25 mm and, in
/// an outline font, by a share of its line box. The letters' top and baseline below were read off
/// `kicad-cli sch export svg` of the fixture with IBM Plex Sans as the default font, rendered at 25 px/mm.
#[test]
fn free_text_sits_where_kicad_draws_it() {
    let (s, _) = sheet("text_place.kicad_sch", &opts(Some(PLEX)));
    let drawn = [
        ("HHHH 15", 18.40, 19.84),
        ("HHHH 30", 37.04, 40.00),
        ("HHHH 127", 58.60, 59.80),
        ("HHHH 15b", 77.44, 79.00),
        // The stroke font's letters with its pen width
        ("HHHH stroke", 18.84 + 80.0, 20.48 + 80.0),
    ];
    for (text, top, base) in drawn {
        let t = s.texts.iter().find(|t| t.text.text == text).unwrap();
        let (y0, y1) = (
            t.text.bbox.min.y as f64 / 1e6,
            t.text.bbox.max.y as f64 / 1e6,
        );
        assert!(
            (y0 - top).abs() < 0.15 && (y1 - base).abs() < 0.15,
            "{text}: box y {y0:.3}..{y1:.3}, KiCad's letters {top:.2}..{base:.2}"
        );
    }
}

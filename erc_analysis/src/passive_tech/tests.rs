use super::*;
use erc_model::passive::PassiveParam as P;
use erc_model::{Board, DirFiles, ImportOptions, Provenance};
use std::path::Path;

/// What the store and a part file say of the resistor R4, `EX-R-100`
const LOCK: &str = r#"
version = 1
source = "file parts.toml"

[[part]]
mpn = "EX-R-100"
match = "found"
facts = [
    { key = "power", value = 0.1, unit = "W", source = "manual", rank = 100, at = "2026-11-25T00:00:00Z" },
    { key = "technology", text = "thin_film", source = "manual", rank = 100, at = "2026-11-25T00:00:00Z" },
]
"#;

const PART_FILE: &str = r#"
[docs]
DS1 = "Example resistor, rev. A"

[[part]]
name = "EX-R"
match = ["EX-R-100"]

[part.passive]
technology = { is = "metal_film", doc = "DS1 p. 1" }
aec_q200 = { is = true, doc = "DS1 p. 2" }
"#;

fn board() -> Board {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/analyses");
    let file = "net-24_passive_technology.kicad_sch";
    let imported =
        erc_kicad::project::read(&DirFiles(dir), file, &ImportOptions::default()).unwrap();
    imported.design.boards.into_iter().next().unwrap()
}

fn read(board: &Board) -> PassiveTech {
    let view = board.view(None);
    let classes = PartClasses::of(board);
    let values = Values::of(view, &classes);
    let lock = PartsLock::parse("parts.lock.toml", LOCK).unwrap();
    let part_files = ProjectParts::from([("parts/ex.toml".to_owned(), PART_FILE.to_owned())]);
    PassiveTech::of(Sources {
        view,
        classes: &classes,
        values: &values,
        part_files: &part_files,
        lock: Some(&lock),
    })
}

fn get<'t>(board: &Board, tech: &'t PassiveTech, designator: &str) -> &'t Passive {
    tech.get(board.part_by_designator(designator).unwrap())
        .unwrap()
}

#[test]
fn a_technology_from_each_source() {
    let board = board();
    let tech = read(&board);
    for (designator, technology, from) in [
        ("C1", Technology::Mlcc, TechSource::OrderCode),
        ("C2", Technology::TaMno2, TechSource::OrderCode),
        ("C4", Technology::Mlcc, TechSource::Field),
        ("C5", Technology::Mlcc, TechSource::Value),
        ("C6", Technology::AlWet, TechSource::Drawn),
        ("C7", Technology::TaPolymer, TechSource::Description),
        ("C8", Technology::Mlcc, TechSource::Drawn),
        ("R1", Technology::ThickFilm, TechSource::OrderCode),
        ("R2", Technology::MetalStrip, TechSource::OrderCode),
        ("R4", Technology::ThinFilm, TechSource::Snapshot),
    ] {
        let passive = get(&board, &tech, designator);
        let best = passive.best(P::Technology).unwrap();
        assert_eq!(
            (best.technology(), best.from),
            (Some(technology), from),
            "{designator}"
        );
        assert_eq!(passive.technology(), Some(technology), "{designator}");
        assert_eq!(
            passive.is_assumed(),
            from == TechSource::Drawn,
            "{designator}"
        );
    }
}

#[test]
fn what_nothing_states_has_no_answer() {
    let board = board();
    let tech = read(&board);
    for designator in ["C9", "R3", "L2"] {
        let passive = get(&board, &tech, designator);
        assert_eq!(passive.technology(), None, "{designator}");
        assert!(!passive.is_known(), "{designator}");
    }
    let not_fitted = board.part_by_designator("R6").unwrap();
    assert_eq!(tech.get(not_fitted), None);
    // 17 fitted passives, without C9, R3 and L2
    assert_eq!(tech.coverage(), (14, 17));
}

#[test]
fn parameters_with_their_sources() {
    let board = board();
    let tech = read(&board);
    let c4 = get(&board, &tech, "C4");
    assert_eq!(c4.word(P::Dielectric), Some("C0G"));
    assert_eq!(c4.dielectric_class(), Some(DielectricClass::Class1));
    assert_eq!(c4.number(P::RatedVoltage), Some(50.0));
    assert_eq!(c4.tolerance_pct(), Some(5.0));
    let c5 = get(&board, &tech, "C5");
    assert_eq!(c5.dielectric_class(), Some(DielectricClass::Class2));
    assert_eq!(c5.number(P::RatedVoltage), Some(25.0));
    assert_eq!(c5.tolerance_pct(), Some(10.0));
    let r2 = get(&board, &tech, "R2");
    assert_eq!(r2.number(P::Power), Some(1.0));
    let l1 = get(&board, &tech, "L1");
    assert_eq!(l1.word(P::Core), Some("powder_iron"));
    assert_eq!(l1.word(P::Shielding), Some("full"));
    let l2 = get(&board, &tech, "L2");
    assert_eq!(l2.word(P::Shielding), Some("none"));
    let source = &c5.best(P::Dielectric).unwrap().fact.source;
    assert!(matches!(source, Provenance::Schematic { .. }), "{source:?}");
}

#[test]
fn conflicts_stay_visible() {
    let board = board();
    let tech = read(&board);
    // The Voltage field asks for less than either order code is rated for
    let c3 = get(&board, &tech, "C3");
    assert_eq!(c3.number(P::RatedVoltage), Some(50.0));
    let against = c3.conflicts(P::RatedVoltage);
    assert_eq!(against.len(), 1);
    assert_eq!(against[0].from, TechSource::Field);
    assert_eq!(against[0].value().number(), Some(25.0));
    let r1 = get(&board, &tech, "R1");
    assert_eq!(r1.tolerance_pct(), Some(1.0));
    assert_eq!(r1.conflicts(P::Tolerance).len(), 1);
    let r4 = get(&board, &tech, "R4");
    let against = r4.conflicts(P::Technology);
    assert_eq!(against.len(), 1);
    assert_eq!(against[0].from, TechSource::PartData);
    assert_eq!(against[0].fact.note.as_deref(), Some("DS1 p. 1"));
    assert_eq!(r4.flag(P::AecQ200), Some(true));
}

#[test]
fn an_answer_per_order_code() {
    let board = board();
    let tech = read(&board);
    // One of the two order codes has a soft termination: no answer holds for both
    let c3 = get(&board, &tech, "C3");
    assert_eq!(c3.mpns, ["Mpn1", "Mpn2"]);
    let each: Vec<Option<&str>> = c3
        .each(P::Termination)
        .into_iter()
        .map(|s| s?.value().word())
        .collect();
    assert_eq!(each[0], Some("soft"));
    assert_ne!(each[1], Some("soft"));
    let r5 = get(&board, &tech, "R5");
    assert_eq!(r5.technology(), None);
    let each: Vec<Option<Technology>> = r5
        .each(P::Technology)
        .into_iter()
        .map(|s| s?.technology())
        .collect();
    assert_eq!(
        each,
        [Some(Technology::ThickFilm), Some(Technology::ThinFilm)]
    );
    assert_eq!(r5.tolerance_pct(), Some(1.0));
}

#[test]
fn a_general_name_does_not_contradict_an_exact_one() {
    let stated = |from: TechSource, t: Technology| Stated {
        param: P::Technology,
        from,
        mpn: None,
        fact: Fact::new(
            PassiveValue::Word(t.name().to_owned()),
            Provenance::Derived {
                rule: "test".to_owned(),
            },
        ),
    };
    let passive = Passive::new(
        PassiveKind::Capacitor,
        Vec::new(),
        vec![
            stated(TechSource::Drawn, Technology::AlWet),
            stated(TechSource::Description, Technology::TaPolymer),
            stated(TechSource::Field, Technology::Tantalum),
        ],
    );
    assert_eq!(passive.technology(), Some(Technology::TaPolymer));
    let against: Vec<TechSource> = passive
        .conflicts(P::Technology)
        .iter()
        .map(|s| s.from)
        .collect();
    assert_eq!(against, [TechSource::Drawn]);
}

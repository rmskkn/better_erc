//! Where a value comes from, in words.

use better_erc::model::{Fact, Provenance};

/// The source of a value
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Source {
    /// In a few words (`from the schematic`)
    pub words: String,
    /// The file, the rule and the note
    pub detail: String,
    /// It rests on an assumption, or on a drawing that was read back
    pub is_estimate: bool,
}

impl Source {
    pub(super) fn of<T>(fact: &Fact<T>) -> Source {
        let mut detail = match fact.source.args().join(", ") {
            args if args.is_empty() => String::new(),
            args => format!("{}: {args}", words(&fact.source)),
        };
        if let Some(note) = &fact.note {
            detail.push_str(&format!("\n{note}"));
        }
        if let Some(at) = fact.at {
            detail.push_str(&format!("\nStated {at}"));
        }
        Source {
            words: words(&fact.source).to_owned(),
            detail,
            is_estimate: fact.source.is_estimate(),
        }
    }
}

fn words(source: &Provenance) -> &'static str {
    match source {
        Provenance::Schematic { .. } => "from the schematic",
        Provenance::Netlist { .. } => "from the netlist",
        Provenance::Board { .. } => "from the board file",
        Provenance::Placement { .. } => "from the placement file",
        Provenance::Pdf { .. } => "from the schematic PDF",
        Provenance::KicadProject { .. } => "from the KiCad project",
        Provenance::ProjectFile { .. } => "from the project file",
        Provenance::Internals { .. } => "from the module's inside",
        Provenance::PartDb { .. } => "from the part database",
        Provenance::Store { .. } => "from the part store",
        Provenance::Vendor { .. } => "from the vendor",
        Provenance::Datasheet { .. } => "from a datasheet",
        Provenance::Distributor { .. } => "from a distributor",
        Provenance::Llm { .. } => "from a datasheet a model read",
        Provenance::Manual { .. } => "entered by a person",
        Provenance::Derived { .. } => "worked out by berc",
        Provenance::Assumed { .. } => "assumed by berc",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_reads_in_words_with_its_detail() {
        let file = "a.kicad_sch".to_owned();
        let fact = Fact::new(3.3, Provenance::Schematic { file }).with_note("the net's name");
        let source = Source::of(&fact);
        assert_eq!(source.words, "from the schematic");
        assert_eq!(
            source.detail,
            "from the schematic: a.kicad_sch\nthe net's name"
        );
        assert!(!source.is_estimate);
        let rule = "class from the designator prefix".to_owned();
        assert!(Source::of(&Fact::new((), Provenance::Assumed { rule })).is_estimate);
    }
}

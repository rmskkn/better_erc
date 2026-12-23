//! Where a value comes from.

use better_erc::model::Provenance;

/// Where a value comes from, in words
pub fn source(from: &Provenance) -> String {
    match from {
        Provenance::Schematic { file } => format!("from the schematic {file}"),
        Provenance::Netlist { file } => format!("from the netlist {file}"),
        Provenance::Board { file } => format!("from the board file {file}"),
        Provenance::Placement { file } => format!("from the placement file {file}"),
        Provenance::Pdf { file, .. } if from.is_estimate() => {
            format!("read from how {file} is drawn")
        }
        Provenance::Pdf { file, .. } => format!("from {file}"),
        Provenance::KicadProject { file } => format!("from the KiCad project {file}"),
        Provenance::ProjectFile { file, key } => format!("set in {file}, {key}"),
        Provenance::Internals { name, pin } => {
            format!("from what is inside the part: {name}, pin {pin}")
        }
        Provenance::PartDb { file, entry } => format!("from the part data {file}, {entry}"),
        Provenance::Store { part } => format!("from the part store, part {part}"),
        Provenance::Vendor { name } => format!("from the vendor {name}"),
        Provenance::Datasheet { doc } => format!("from the datasheet {doc}"),
        Provenance::Distributor { name } => format!("from the distributor {name}"),
        Provenance::Llm { model } => {
            format!("read from a datasheet by {model}, not reviewed yet")
        }
        Provenance::Manual { who } => format!("entered by {who}"),
        Provenance::Derived { rule } => format!("worked out: {rule}"),
        Provenance::Assumed { rule } => format!("assumed: {rule}"),
    }
}

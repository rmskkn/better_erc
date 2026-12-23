//! The details of a board.

use super::parts::{facts, title};
use super::query::BoardFacts;
use egui::Ui;

pub(super) fn show(ui: &mut Ui, board: &BoardFacts) {
    let role = match board.is_linked {
        true => "linked to the project",
        false => "the project's own",
    };
    title(ui, &board.name, "board", role);
    let version = board.version.as_deref().unwrap_or("unknown");
    let files = board.files.join("\n");
    facts(ui, |f| {
        f.fact("Project", &board.project, "The project it is open in");
        match &board.revision {
            Some(rev) => f.fact("Revision", rev, "From the first sheet's title block"),
            None => f.fact("Revision", "—", "The first sheet's title block has none"),
        };
        f.fact("Sheets", board.sheets.to_string(), "With the top sheet");
        f.fact("Parts", board.parts.to_string(), "Without power symbols");
        f.fact("Nets", board.nets.to_string(), "");
        f.fact("Read as", &board.tool, format!("File version: {version}"));
        f.fact("Files", board.files.len().to_string(), files);
    });
}

//! The status of each check in the catalogue: done (its code is registered and a test schematic shows what it
//! finds), in progress (its file in features/ says `wip`, or no test schematic covers its code yet) or planned
//! (no code). The catalogue's index lines carry it as a class on their anchor, which the book's stylesheet shows as a coloured list
//! bullet, and a section of `docs/checks.md` counts it per tier and per category against the release goals.

use erc_checks::catalogue::{Catalogue, Entry};
use erc_checks::meta::Tier;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// The release that plans each tier's checks, from the project's stage plan
const GOALS: [(Tier, &str); 4] = [
    (Tier::Easy, "v0.5"),
    (Tier::Mid, "v0.6"),
    (Tier::Hard, "v0.7"),
    (Tier::Judgement, "v0.7"),
];

/// How far a check is implemented
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Registered, covered by a test schematic, and not in progress in features/
    Done,
    /// In progress in features/, or registered and covered by no test schematic
    InProgress,
    /// No code
    Planned,
}

impl Status {
    const ALL: [Status; 3] = [Status::Done, Status::InProgress, Status::Planned];

    /// The class on the index line's anchor and on a dot, which brand.css colours
    pub fn class(self) -> &'static str {
        match self {
            Status::Done => "berc-done",
            Status::InProgress => "berc-in-progress",
            Status::Planned => "berc-planned",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Status::Done => "done",
            Status::InProgress => "in progress",
            Status::Planned => "planned",
        }
    }

    /// The status's dot as the list bullet shows it: filled, half or hollow, so the shape tells it apart without
    /// the colour
    pub fn dot(self) -> String {
        let glyph = match self {
            Status::Done => '●',
            Status::InProgress => '◐',
            Status::Planned => '○',
        };
        format!("<span class=\"berc-dot {}\">{glyph}</span>", self.class())
    }
}

/// What decides the statuses: the registered checks, the checks a test schematic covers (one is named for the
/// check, or the check fires on it, which its expectation file pins), and the checks in progress in features/ with
/// what is missing
#[derive(Debug, Default)]
pub struct Sources {
    pub registered: BTreeSet<String>,
    pub tested: BTreeSet<String>,
    pub partial: BTreeMap<String, String>,
}

impl Sources {
    pub fn status(&self, id: &str) -> Status {
        if self.partial.contains_key(id) {
            Status::InProgress
        } else if !self.registered.contains(id) {
            Status::Planned
        } else if self.tested.contains(id) {
            Status::Done
        } else {
            Status::InProgress
        }
    }

    /// What an in-progress check still lacks, Markdown; `None` for the other statuses
    pub fn missing(&self, id: &str) -> Option<String> {
        if let Some(m) = self.partial.get(id) {
            return Some(m.clone());
        }
        (self.status(id) == Status::InProgress)
            .then(|| "a test schematic that shows what it finds.".to_owned())
    }
}

/// The features in progress (`status: wip`) that are catalogue checks, with the text after their `Missing:`, or their
/// summary without one. `files` are the texts of the files in `features/`: front matter between `---` lines, then
/// Markdown, wrapped.
pub fn partial<'a>(
    files: impl IntoIterator<Item = &'a str>,
    catalogue: &Catalogue,
) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for file in files {
        let Some((front, body)) = file
            .strip_prefix("---\n")
            .and_then(|rest| rest.split_once("\n---\n"))
        else {
            continue;
        };
        let key = |name: &str| {
            front.lines().find_map(|l| {
                l.strip_prefix(name)
                    .and_then(|v| v.strip_prefix(": "))
                    .map(str::trim)
            })
        };
        let Some(id) = key("id").filter(|id| catalogue.entry(id).is_some()) else {
            continue;
        };
        if key("status") != Some("wip") {
            continue;
        }
        let missing = match body.split_once("Missing: ") {
            Some((_, m)) => m.split_whitespace().collect::<Vec<_>>().join(" "),
            None => key("summary")
                .unwrap_or_default()
                .trim_matches('"')
                .to_owned(),
        };
        out.insert(id.to_owned(), missing.trim_end_matches('.').to_owned());
    }
    out
}

/// The catalogue with each index line's anchor carrying its status's class; other lines unchanged
pub fn mark_lines(catalogue: &str, sources: &Sources) -> String {
    let mut out = String::with_capacity(catalogue.len() + catalogue.len() / 8);
    for line in catalogue.lines() {
        let entry = Catalogue::parse(line).entries.pop();
        match (entry, line.split_once("</a>")) {
            (Some(e), Some((_, rest))) => write!(
                out,
                "- <a id=\"{}\" class=\"{}\"></a>{rest}",
                e.anchor,
                sources.status(&e.id).class()
            )
            .expect("writing to a String"),
            _ => out.push_str(line),
        }
        out.push('\n');
    }
    out
}

/// Counts of each status
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub done: usize,
    pub in_progress: usize,
    pub planned: usize,
}

impl Counts {
    fn of<'a>(entries: impl Iterator<Item = &'a Entry>, sources: &Sources) -> Counts {
        let mut c = Counts::default();
        for e in entries {
            match sources.status(&e.id) {
                Status::Done => c.done += 1,
                Status::InProgress => c.in_progress += 1,
                Status::Planned => c.planned += 1,
            }
        }
        c
    }

    pub fn total(self) -> usize {
        self.done + self.in_progress + self.planned
    }

    /// The table cells: each status, the total, and the share done
    fn cells(self) -> String {
        format!(
            "{} | {} | {} | {} | {} %",
            self.done,
            self.in_progress,
            self.planned,
            self.total(),
            percent(self.done, self.total())
        )
    }
}

/// `part` of `whole` in whole percent, rounded down so 100 % means all
fn percent(part: usize, whole: usize) -> usize {
    (part * 100).checked_div(whole).unwrap_or(0)
}

/// The header of a counts table whose first columns are `first`
fn header(first: &[&str]) -> String {
    let statuses: Vec<String> = Status::ALL
        .iter()
        .map(|s| format!("{} {}", s.dot(), s.name()))
        .collect();
    let columns = first.len() + statuses.len() + 2;
    format!(
        "| {} | {} | Total | Done |\n|{}\n",
        first.join(" | "),
        statuses.join(" | "),
        "---|".repeat(columns)
    )
}

/// The generated part of the catalogue's status section: the overall counts, a table per tier with its goal, and
/// a table per category
pub fn section(catalogue: &Catalogue, sources: &Sources) -> String {
    let all = Counts::of(catalogue.entries.iter(), sources);
    let runs = catalogue
        .entries
        .iter()
        .filter(|e| sources.registered.contains(&e.id))
        .count();
    let mut out = String::new();
    writeln!(
        out,
        "Of the {} checks in the catalogue, better_erc runs {runs}. By status: {} done, {} in progress and {} planned.\n",
        all.total(),
        all.done,
        all.in_progress,
        all.planned
    )
    .expect("writing to a String");
    out.push_str(&header(&["Tier", "Goal"]));
    for (tier, goal) in GOALS {
        let c = Counts::of(catalogue.entries.iter().filter(|e| e.tier == tier), sources);
        writeln!(out, "| `{}` | {goal} | {} |", tier.name(), c.cells())
            .expect("writing to a String");
    }
    writeln!(out, "| all | | {} |\n", all.cells()).expect("writing to a String");
    out.push_str(&header(&["Category"]));
    for c in &catalogue.categories {
        let counts = Counts::of(
            catalogue.entries.iter().filter(|e| e.category == c.id),
            sources,
        );
        writeln!(
            out,
            "| [{} - {}](checks/{}/index.md) | {} |",
            c.id,
            c.title,
            c.id.to_lowercase(),
            counts.cells()
        )
        .expect("writing to a String");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: &str = "# Catalogue

### 🛡️ PIN - Power input
- <a id=\"pin-1\"></a>⚠️ `PIN-1` No reverse polarity protection · impl: mid (NET-5) · [📖](checks/pin/pin-1.md) <!-- CHK-59 -->
- <a id=\"pin-2\" class=\"berc-planned\"></a>⚠️ `PIN-2` Fast blow fuse · impl: easy (NET-5) · [📖](checks/pin/pin-2.md)

### 🚌 I2C - I2C
- <a id=\"i2c-1\"></a>🛑 `I2C-1` No pull-ups · impl: easy (NET-4) · [📖](checks/i2c/i2c-1.md)
- <a id=\"i2c-2\"></a>🛑 `I2C-2` Two pull-ups · impl: easy (NET-4) · [📖](checks/i2c/i2c-2.md)
- <a id=\"i2c-3\"></a>🛑 `I2C-3` Pull-up to nowhere · impl: hard (NET-4) · [📖](checks/i2c/i2c-3.md)
";

    const FEATURES: [&str; 3] = [
        "---\nid: NET-5\ntitle: Power structure\nstatus: wip\nsummary: Rails.\n---\n\nMissing: enables.\n",
        "---\nid: I2C-2\ntitle: Two pull-ups\nstatus: wip\nsummary: Two pull-ups on one bus.\n---\n\nMissing: pull-ups behind\na switch (`NET-10`).\n",
        "---\nid: I2C-1\ntitle: No pull-ups\nstatus: done\nsummary: No pull-ups.\n---\n",
    ];

    fn sources(cat: &Catalogue) -> Sources {
        Sources {
            registered: ["I2C-1", "I2C-2", "I2C-3"].map(str::to_owned).into(),
            tested: ["I2C-1", "I2C-2"].map(str::to_owned).into(),
            partial: partial(FEATURES, cat),
        }
    }

    #[test]
    fn statuses_from_registry_schematics_and_features() {
        let cat = Catalogue::parse(SMALL);
        let s = sources(&cat);
        assert_eq!(
            s.partial.into_iter().collect::<Vec<_>>(),
            [(
                "I2C-2".to_owned(),
                "pull-ups behind a switch (`NET-10`)".to_owned()
            )]
        );
        let s = sources(&cat);
        assert_eq!(s.status("I2C-1"), Status::Done);
        assert_eq!(s.status("I2C-2"), Status::InProgress);
        assert_eq!(s.status("I2C-3"), Status::InProgress);
        assert_eq!(s.status("PIN-1"), Status::Planned);
        assert_eq!(s.missing("I2C-1"), None);
        assert_eq!(
            s.missing("I2C-3").as_deref(),
            Some("a test schematic that shows what it finds.")
        );
    }

    #[test]
    fn counts_per_tier_and_category() {
        let cat = Catalogue::parse(SMALL);
        let s = sources(&cat);
        let text = section(&cat, &s);
        assert!(
            text.starts_with(
                "Of the 5 checks in the catalogue, better_erc runs 3. By status: 1 done, 2 in progress and 2 planned.\n"
            ),
            "{text}"
        );
        assert!(
            text.contains("| `easy` | v0.5 | 1 | 1 | 1 | 3 | 33 % |\n"),
            "{text}"
        );
        assert!(
            text.contains("| `mid` | v0.6 | 0 | 0 | 1 | 1 | 0 % |\n"),
            "{text}"
        );
        assert!(
            text.contains("| `hard` | v0.7 | 0 | 1 | 0 | 1 | 0 % |\n"),
            "{text}"
        );
        assert!(
            text.contains("| `judgement` | v0.7 | 0 | 0 | 0 | 0 | 0 % |\n"),
            "{text}"
        );
        assert!(
            text.contains("| all | | 1 | 2 | 2 | 5 | 20 % |\n"),
            "{text}"
        );
        assert!(
            text.contains("| [PIN - Power input](checks/pin/index.md) | 0 | 0 | 2 | 2 | 0 % |\n"),
            "{text}"
        );
        assert!(
            text.contains("| [I2C - I2C](checks/i2c/index.md) | 1 | 2 | 0 | 3 | 33 % |\n"),
            "{text}"
        );
    }

    #[test]
    fn marks_each_index_line_and_keeps_the_rest() {
        let cat = Catalogue::parse(SMALL);
        let marked = mark_lines(SMALL, &sources(&cat));
        assert!(marked.contains("- <a id=\"pin-1\" class=\"berc-planned\"></a>⚠️ `PIN-1` No reverse polarity protection · impl: mid (NET-5) · [📖](checks/pin/pin-1.md) <!-- CHK-59 -->\n"));
        assert!(marked.contains("- <a id=\"pin-2\" class=\"berc-planned\"></a>⚠️ `PIN-2`"));
        assert!(marked.contains("- <a id=\"i2c-1\" class=\"berc-done\"></a>🛑 `I2C-1`"));
        assert!(marked.contains("- <a id=\"i2c-3\" class=\"berc-in-progress\"></a>🛑 `I2C-3`"));
        assert!(marked.starts_with("# Catalogue\n\n### 🛡️ PIN - Power input\n"));
        assert_eq!(Catalogue::parse(&marked), cat);
        assert_eq!(mark_lines(&marked, &sources(&cat)), marked);
    }
}

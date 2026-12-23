//! The link of a board to one of another open project (APP-10): a form in the page's panel that writes the project file
//! of the project in front. [`EndsQuery`] reads the connectors and works out what the file would say; [`show`] draws.

use crate::session::{Query, Request, Session};
use better_erc::checks::Config;
use better_erc::checks::internals::{self, Spec, builtin};
use better_erc::checks::link::{LinkedDef, LinkedKind};
use better_erc::checks::project_file::edit::{Edit, Link};
use better_erc::model::{BoardId, Part, PartId, natural_cmp};
use better_erc::workspace::{ProjectInfo, ProjectName, Scope, Selection, Snapshot};
use egui::{Button, ComboBox, Id, Ui};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use ve_theme::{ActionButton, UiExt};

const TITLE: &str = "Link to another project";
const ABOUT: &str = "Plugs a connector of the project in front into one of another open project. The project file \
                     keeps the link, and the checks then see both boards as one system.";
const KICAD_PROJECT: &str = ".kicad_pro";
const CHOOSE: &str = "Choose";

/// What each open project can be linked by
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct EndsQuery;

/// The answer to [`EndsQuery`]: the loaded projects
type Ends = BTreeMap<ProjectName, End>;

/// A loaded project as an end of a link
#[derive(Clone, Debug, PartialEq)]
struct End {
    /// Of its own first board, the one that links start from and go to
    connectors: Vec<Connector>,
    /// How its project file would name each other loaded project, or why it cannot
    targets: BTreeMap<ProjectName, Result<Target, String>>,
}

/// A connector that a link can start from or go to
#[derive(Clone, Debug, PartialEq)]
struct Connector {
    designator: String,
    value: Option<String>,
    /// The internals it has already (`sensor:J1`)
    internals: Option<String>,
}

/// Another project as an entry of the project file
#[derive(Clone, Debug, PartialEq)]
struct Target {
    /// Of `[internals.NAME]`: that of the entry that is there, else a free one
    name: String,
    kind: LinkedKind,
    path: String,
    /// The other board's connectors that this board is plugged into, with the connector here
    taken: BTreeMap<String, String>,
}

impl Query for EndsQuery {
    type Answer = Ends;

    fn run(&self, on: &Selection) -> Ends {
        let loaded: Vec<(&Snapshot, Result<Place, String>)> = on
            .projects
            .iter()
            .map(|s| (&*s.snapshot, Place::of(&s.snapshot)))
            .collect();
        let ends = loaded.iter().map(|(host, from)| {
            let others = loaded.iter().filter(|(s, _)| s.project != host.project);
            let targets = others.map(|(far, to)| {
                let target = match (from, to) {
                    (Ok(from), Ok(to)) => Target::of((host, from), (far, to)),
                    (Err(why), _) | (_, Err(why)) => Err(why.clone()),
                };
                (far.project.clone(), target)
            });
            let end = End {
                targets: targets.collect(),
                connectors: connectors(host),
            };
            (host.project.clone(), end)
        });
        ends.collect()
    }
}

/// The internals a part names: the project file's over those of its symbol, as the checks take them
pub(super) fn internals_of<'a>(part: &'a Part, config: Option<&'a Config>) -> Option<&'a str> {
    let own = config.and_then(|c| c.parts.get(&part.designator)?.internals.as_deref());
    own.or_else(|| part.field(internals::FIELD))
        .filter(|text| !text.trim().is_empty())
}

fn config_of(snapshot: &Snapshot) -> Option<&Config> {
    snapshot.project_file.as_ref().map(|f| &f.config)
}

fn connectors(snapshot: &Snapshot) -> Vec<Connector> {
    let id = BoardId::from_index(0);
    let (Some(board), Some(circuit)) = (snapshot.design.boards.first(), snapshot.circuit(id))
    else {
        return Vec::new();
    };
    let config = config_of(snapshot);
    // The joined circuit does not class a connector that is plugged in as one
    let is_plugged = |part: PartId| {
        let mut links = snapshot.design.links.iter();
        links.any(|l| l.a == (id, part) || l.b == (id, part))
    };
    let is_connector = |part: PartId| {
        let joined = circuit.part(id, part);
        let is_class = |p: PartId| circuit.analyses.classes.get(p).is_connector();
        joined.is_some_and(is_class) || is_plugged(part)
    };
    let parts = board.parts.iter().enumerate();
    let mut out: Vec<Connector> = parts
        .filter(|(at, _)| {
            let part = PartId::from_index(*at);
            board.is_component(part) && is_connector(part)
        })
        .map(|(_, part)| Connector {
            designator: part.designator.clone(),
            value: part
                .field("Value")
                .filter(|v| !v.trim().is_empty() && *v != "~")
                .map(str::to_owned),
            internals: internals_of(part, config).map(str::to_owned),
        })
        .collect();
    out.sort_by(|a, b| natural_cmp(&a.designator, &b.designator));
    out
}

/// Where a design is on the disk
#[derive(Clone, Debug, PartialEq, Eq)]
struct Place {
    /// Without links and `..`
    dir: PathBuf,
    main: String,
    /// The file that `schematic` in a project file can name
    file: Result<String, String>,
    /// Whether `project` in a project file can name the directory: it reads the only KiCad project there
    is_only_project: bool,
}

impl Place {
    fn of(snapshot: &Snapshot) -> Result<Place, String> {
        let unreadable = |e: std::io::Error| {
            format!("The directory of {} cannot be read: {e}", snapshot.project)
        };
        let dir = snapshot.dir.canonicalize().map_err(unreadable)?;
        let main = snapshot.main.clone();
        let Some(stem) = main.strip_suffix(KICAD_PROJECT) else {
            return Ok(Place {
                dir,
                file: Ok(main.clone()),
                main,
                is_only_project: false,
            });
        };
        let sheet = format!("{stem}.kicad_sch");
        let file = match dir.join(&sheet).is_file() {
            true => Ok(sheet),
            false => Err(format!("{main} has no schematic {sheet} beside it")),
        };
        let mut projects = 0;
        for entry in dir.read_dir().map_err(unreadable)? {
            let name = entry.map_err(unreadable)?.file_name();
            projects += usize::from(name.to_string_lossy().ends_with(KICAD_PROJECT));
        }
        Ok(Place {
            dir,
            main,
            file,
            is_only_project: projects == 1,
        })
    }

    /// Whether an entry of the project file in `dir` names this design, by either key and by any path
    fn is_named_by(&self, dir: &Path, def: &LinkedDef) -> bool {
        // A path that leads nowhere names no design
        let Ok(named) = dir.join(&def.path).canonicalize() else {
            return false;
        };
        match def.kind {
            LinkedKind::Project => self.is_only_project && named == self.dir,
            LinkedKind::Schematic => {
                let file = self.file.as_ref().ok();
                let file = file.and_then(|f| self.dir.join(f).canonicalize().ok());
                file.is_some_and(|f| f == named)
            }
        }
    }

    /// The key and the path of a new entry for this design in the project file in `dir`; `None` without a path
    fn seen_from(&self, dir: &Path) -> Result<Option<(LinkedKind, String)>, String> {
        let Some(dir) = relative(dir, &self.dir) else {
            return Ok(None);
        };
        if self.is_only_project && !dir.is_empty() {
            return Ok(Some((LinkedKind::Project, dir)));
        }
        let file = self.file.clone()?;
        let path = match dir.is_empty() {
            true => file,
            false => format!("{dir}/{file}"),
        };
        Ok(Some((LinkedKind::Schematic, path)))
    }
}

impl Target {
    /// How the project file of `host` names the design `far`
    fn of(
        (host, from): (&Snapshot, &Place),
        (far, to): (&Snapshot, &Place),
    ) -> Result<Target, String> {
        if (&from.dir, &from.main) == (&to.dir, &to.main) {
            return Err(format!("{} is the same design", far.project));
        }
        let config = config_of(host);
        let there = config.and_then(|c| {
            let mut linked = c.linked.iter();
            linked.find(|(_, def)| to.is_named_by(&from.dir, def))
        });
        let (name, kind, path) = match there {
            Some((name, def)) => (name.clone(), def.kind, def.path.clone()),
            None => {
                let (kind, path) = to.seen_from(&from.dir)?.ok_or_else(|| {
                    format!(
                        "No relative path leads from {} to {}, and the project file takes no other",
                        host.project, far.project
                    )
                })?;
                let name = free_name(far.project.as_str(), |name| {
                    let is_used =
                        |c: &Config| c.internals.contains_key(name) || c.linked.contains_key(name);
                    builtin::get(name).is_some() || config.is_some_and(is_used)
                });
                (name, kind, path)
            }
        };
        // A part that names no connector meets the only one there
        let only = match connectors(far).as_slice() {
            [one] => Some(one.designator.clone()),
            _ => None,
        };
        let board = host.design.boards.first();
        let parts = board.map_or(&[][..], |b| b.parts.as_slice());
        let taken = parts.iter().filter_map(|part| {
            let spec = Spec::parse(internals_of(part, config)?)?;
            let is_there = spec.name == name && spec.instance.is_none();
            let header = spec.header.or_else(|| only.clone());
            Some((header.filter(|_| is_there)?, part.designator.clone()))
        });
        Ok(Target {
            taken: taken.collect(),
            name,
            kind,
            path,
        })
    }
}

/// The path from one directory to another with `/` between the parts, empty for the same one; `None` when there is none,
/// as between two drives. Both are absolute and without `..`.
fn relative(from: &Path, to: &Path) -> Option<String> {
    let from: Vec<Component<'_>> = from.components().collect();
    let to: Vec<Component<'_>> = to.components().collect();
    let same = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    if same == 0 {
        return None;
    }
    let up = from[same..].iter().map(|_| Some(".."));
    let down = to[same..].iter().map(|c| c.as_os_str().to_str());
    let parts: Option<Vec<&str>> = up.chain(down).collect();
    Some(parts?.join("/"))
}

/// A name for an entry of the project file after the project it links, the first that is not used
fn free_name(project: &str, is_used: impl Fn(&str) -> bool) -> String {
    let of = |c: char| match c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
        true => c,
        false => '-',
    };
    let mut base: String = project.chars().map(of).collect();
    if !base.contains(|c: char| c.is_ascii_alphanumeric()) {
        "board".clone_into(&mut base);
    }
    let mut name = base.clone();
    let mut number = 2;
    while is_used(&name) {
        name = format!("{base}-{number}");
        number += 1;
    }
    name
}

/// What the person chose, by name: a reload keeps what is still there
#[derive(Clone, Debug, Default)]
struct Chosen {
    far: Option<String>,
    here: Option<String>,
    there: Option<String>,
}

/// An entry of a list to choose from
struct Choice {
    name: String,
    text: String,
    why_off: Option<String>,
}

/// Draws the form for the project `host`, the one in front
pub(super) fn show(
    ui: &mut Ui,
    session: &Session,
    (projects, host): (&[ProjectInfo], Option<&ProjectName>),
    out: &mut Vec<Request>,
) {
    let gap = ui.tokens().space.m;
    ui.add_space(gap);
    ui.section_header(TITLE, ABOUT);
    let Some(host) = host else {
        ui.muted_label("Bring one project to the front to link it to another.");
        return;
    };
    let reply = session.ask(&Scope::Workspace, &EndsQuery);
    let ends = reply.value.as_deref();
    let id = Id::new(("link to another project", host));
    let mut chosen: Chosen = ui.ctx().data_mut(|d| d.get_temp(id)).unwrap_or_default();

    let others: Vec<Choice> = projects
        .iter()
        .filter(|p| p.name != *host)
        .map(|p| Choice {
            name: p.name.to_string(),
            text: p.name.to_string(),
            why_off: p
                .generation
                .is_none()
                .then(|| "The design is not loaded".to_owned()),
        })
        .collect();
    let far = choose(ui, "Other project", &others, &mut chosen.far);
    let from = ends.and_then(|e| e.get(host));
    let to = ends.and_then(|e| {
        e.iter()
            .find(|(name, _)| Some(name.as_str()) == far.as_deref())
    });
    let target = from.zip(to).and_then(|(f, (name, _))| f.targets.get(name));

    let here = connector_choices(from, |c| {
        let internals = c.internals.as_ref()?;
        Some(format!("{} is \"{internals}\" already", c.designator))
    });
    let there = connector_choices(to.map(|(_, end)| end), |c| {
        let Some(Ok(target)) = target else {
            return None;
        };
        let plugged = target.taken.get(&c.designator)?;
        Some(format!("{plugged} of {host} is plugged into it already"))
    });
    let here_text = format!("Connector of {host}");
    let from_part = choose(ui, &here_text, &here, &mut chosen.here);
    let there_text = match &far {
        Some(far) => format!("Connector of {far}"),
        None => "Connector of the other project".to_owned(),
    };
    let to_part = choose(ui, &there_text, &there, &mut chosen.there);
    ui.ctx().data_mut(|d| d.insert_temp(id, chosen));

    let no_connector = |of: &str, choices: &[Choice]| {
        let is_free = choices.iter().any(|c| c.why_off.is_none());
        match (choices.is_empty(), is_free) {
            (true, _) => format!("{of} has no connector"),
            (_, false) => format!("No connector of {of} is free"),
            (_, true) => format!("Choose a connector of {of}"),
        }
    };
    let link = if others.is_empty() {
        Err("Open the other design too: a link goes to an open project".to_owned())
    } else if let Some(far) = &far {
        match (&reply.error, target) {
            (Some(why), _) => Err(why.clone()),
            (None, None) => Err("The connectors are being read".to_owned()),
            (None, Some(Err(why))) => Err(why.clone()),
            (None, Some(Ok(target))) => match (from_part, to_part) {
                (None, _) => Err(no_connector(host.as_str(), &here)),
                (_, None) => Err(no_connector(far, &there)),
                (Some(from), Some(to)) => Ok(target.link(from, to)),
            },
        }
    } else {
        Err("Choose the other project".to_owned())
    };
    let gap = ui.tokens().space.s;
    ui.add_space(gap);
    let what = link.as_ref().map(written).unwrap_or_default();
    let button = ActionButton::new("Link boards", what).disabled_because(link.as_ref().err());
    if ui.add(button).clicked()
        && let Ok(link) = link
    {
        out.push(Request::Edit(host.clone(), vec![Edit::Link(link)]));
    }
}

impl Target {
    /// The link from the connector `here` to the connector `there` of this design
    fn link(&self, here: String, there: String) -> Link {
        Link {
            name: self.name.clone(),
            kind: self.kind,
            path: self.path.clone(),
            connectors: BTreeMap::from([(here, Some(there))]),
        }
    }
}

/// What the project file says with `link`
fn written(link: &Link) -> String {
    let mut text = format!(
        "Writes to the project file:\n[internals.{}] {} = \"{}\"",
        link.name,
        link.kind.key(),
        link.path
    );
    for (here, there) in &link.connectors {
        let there = there.as_deref().unwrap_or_default();
        text += &format!("\n[parts.{here}] internals = \"{}:{there}\"", link.name);
    }
    text
}

/// The connectors of a project to choose from; `why_taken` tells why one is not free
fn connector_choices(
    of: Option<&End>,
    why_taken: impl Fn(&Connector) -> Option<String>,
) -> Vec<Choice> {
    let connectors = of.map_or(&[][..], |e| e.connectors.as_slice());
    let choice = |c: &Connector| Choice {
        name: c.designator.clone(),
        text: match &c.value {
            Some(value) => format!("{} {value}", c.designator),
            None => c.designator.clone(),
        },
        why_off: match can_name(&c.designator) {
            true => why_taken(c),
            false => Some("The project file cannot name it: number the part first".to_owned()),
        },
    };
    connectors.iter().map(choice).collect()
}

/// Whether a link can name a connector by this designator
fn can_name(designator: &str) -> bool {
    Spec::parse(designator).is_some_and(|s| s.name == designator)
}

/// A list to choose from under its label; what counts is what was chosen while it is free, else the only free one
fn choose(
    ui: &mut Ui,
    label: &str,
    choices: &[Choice],
    chosen: &mut Option<String>,
) -> Option<String> {
    let label_response = ui.muted_label(label);
    let current = |chosen: Option<&str>| {
        let mut free = choices.iter().filter(|c| c.why_off.is_none());
        let named = free.clone().find(|c| Some(c.name.as_str()) == chosen);
        named.or_else(|| free.next().filter(|_| free.next().is_none()))
    };
    let shown = current(chosen.as_deref());
    let text = match (choices.is_empty(), shown) {
        (true, _) => "None",
        (_, Some(choice)) => choice.text.as_str(),
        (_, None) => CHOOSE,
    };
    let response = ui
        .add_enabled_ui(!choices.is_empty(), |ui| {
            let combo = ComboBox::from_id_salt(label)
                .width(ui.available_width())
                .truncate()
                .selected_text(text);
            let list = combo.show_ui(ui, |ui| {
                for choice in choices {
                    let is_shown = shown.is_some_and(|s| s.name == choice.name);
                    let row = Button::selectable(is_shown, &choice.text);
                    let row = ui.add_enabled(choice.why_off.is_none(), row);
                    if row.clicked() {
                        *chosen = Some(choice.name.clone());
                    }
                    if let Some(why) = &choice.why_off {
                        row.on_disabled_hover_text(why);
                    }
                }
            });
            list.response
        })
        .inner;
    response
        .labelled_by(label_response.id)
        .on_hover_text(text)
        .on_disabled_hover_text("There is nothing to choose from");
    current(chosen.as_deref()).map(|c| c.name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_goes_up_and_down() {
        let path = |from: &str, to: &str| relative(Path::new(from), Path::new(to));
        assert_eq!(path("/a/host", "/a/fan").as_deref(), Some("../fan"));
        assert_eq!(path("/a/host", "/a/host/boards").as_deref(), Some("boards"));
        assert_eq!(path("/a/b/c", "/a").as_deref(), Some("../.."));
        assert_eq!(path("/a", "/a").as_deref(), Some(""));
        assert_eq!(path("a", "b"), None);
    }

    #[test]
    fn a_name_is_one_the_project_file_takes_and_free() {
        assert_eq!(free_name("fan", |_| false), "fan");
        assert_eq!(free_name("fan board+", |_| false), "fan-board-");
        assert_eq!(free_name("плата", |_| false), "board");
        let used = ["fan", "fan-2"];
        assert_eq!(free_name("fan", |name| used.contains(&name)), "fan-3");
    }

    #[test]
    fn a_part_without_a_number_cannot_be_linked() {
        assert!(can_name("J1"));
        assert!(!can_name("J?"));
        assert!(!can_name("J1:2"));
        assert!(!can_name("J1@A"));
    }
}

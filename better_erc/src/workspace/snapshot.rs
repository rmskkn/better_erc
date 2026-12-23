//! [`Snapshot`]: one load of a project, whole and unchanging.

use super::inputs::Inputs;
use super::item::{Item, ItemRef};
use super::names::Names;
use super::{OpenSpec, ProjectName};
use crate::review::{self, Review, ReviewEdit, ReviewError, Reviews, Standing};
use erc_analysis::Interfaces;
use erc_analysis::class::PartClasses;
use erc_analysis::conduction::Conduction;
use erc_analysis::feed::Feeds;
use erc_analysis::i2c::I2cBuses;
use erc_analysis::i2c_address::{AddressInputs, I2cDevice};
use erc_analysis::passive_role::PassiveRoles;
use erc_analysis::passive_tech::PassiveTech;
use erc_analysis::pins::Pins;
use erc_analysis::power::Power;
use erc_analysis::power_states::{PowerState, PowerStates};
use erc_analysis::power_tree::PowerTree;
use erc_analysis::value::Values;
use erc_calc::ProjectFacts;
use erc_checks::project_file::edit::{Edit, EditError, Seen};
use erc_checks::project_file::{self, ProjectFile};
use erc_checks::{CheckError, CheckRun, Config, Ctx, Project};
use erc_model::part_data::McuPins;
use erc_model::system::SystemMap;
use erc_model::{Board, BoardId, Design, NetId, PartId, PinId, Subject, Time, VariantId, View};
use erc_parts::PartsLock;
use erc_parts::db::{BoardParts, ProjectParts};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

/// A project as one load read it: its boards, those linked to them, the check run and the analyses.
///
/// A reload gives another snapshot and leaves this one as it is, so a reader that holds one never sees half a change.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub project: ProjectName,
    /// Higher in a later snapshot, whatever the project
    pub generation: u64,
    /// The directory the design's files are relative to
    pub dir: PathBuf,
    /// The main file in `dir`
    pub main: String,
    /// The importer's name (`kicad`, `altium`)
    pub importer: &'static str,
    /// The project's own boards, then those linked to them, with the links
    pub design: Arc<Design>,
    /// How many of the boards are the project's own
    pub own_boards: usize,
    /// The check run, or why the checks could not run
    pub run: Result<Arc<CheckRun>, Arc<CheckError>>,
    /// What is analysed as one circuit: the linked boards together, else each board
    pub circuits: Vec<Circuit>,
    /// With links, each board analysed by itself: what a connector pin carries before it is plugged in
    pub(super) alone: Vec<Alone>,
    pub(super) names: Names,
    /// What the project file says; `None` without one
    pub project_file: Option<Arc<ProjectFile>>,
    /// The verdicts on its nets and parts, or why the review file cannot be used
    pub reviews: Result<Arc<Reviews>, Arc<ReviewError>>,
    /// The files it was read from
    pub(super) inputs: Inputs,
}

/// What the boards of a circuit are together
#[derive(Clone, Debug)]
pub struct Circuit {
    /// The system as one board when boards are linked, else the snapshot's design
    pub design: Arc<Design>,
    /// The circuit's board in `design`
    pub board: BoardId,
    /// The way back to the linked boards; `None` for a board by itself
    pub map: Option<Arc<SystemMap>>,
    pub variant: Option<VariantId>,
    pub analyses: Arc<Analyses>,
    /// Of each net, the boards' nets it joins, the one that names it first
    members: Vec<Vec<(BoardId, NetId)>>,
    nets: BTreeMap<(BoardId, NetId), NetId>,
    parts: BTreeMap<(BoardId, PartId), PartId>,
    pins: BTreeMap<(BoardId, PinId), PinId>,
}

/// The analyses of a circuit, with the ids of its board
#[derive(Clone, Debug)]
pub struct Analyses {
    pub classes: PartClasses,
    pub values: Values,
    pub power: Power,
    pub feeds: Feeds,
    /// The part files' entries for the board's parts
    pub part_data: BoardParts,
    /// The project's own part files
    pub part_files: ProjectParts,
    pub mcu: McuPins,
    pub pins: Pins,
    pub conduction: Conduction,
    pub passive_roles: PassiveRoles,
    pub passive_tech: PassiveTech,
    /// The parts snapshot of the project
    pub lock: Option<PartsLock>,
    /// What the project states for the calculations
    pub facts: ProjectFacts,
    pub power_tree: PowerTree,
    pub power_states: PowerStates,
    pub i2c: I2cBuses,
    /// The interfaces besides I2C
    pub interfaces: Interfaces,
    /// The parts whose I2C addresses the part data gives
    pub i2c_devices: Vec<I2cDevice>,
}

/// A linked board analysed without the others
#[derive(Clone, Debug)]
pub(super) struct Alone {
    pub classes: PartClasses,
    pub power: Power,
}

impl Snapshot {
    /// Checks and analyses an opened project; the generation is set when it is published
    pub(super) fn of(name: &ProjectName, project: Project, spec: &OpenSpec) -> Snapshot {
        let mut config = project.config(&spec.check.run.config);
        // The same steps a run takes, so that both see one design
        let run = config
            .read_paths(&project.dir)
            .map_err(CheckError::Setting)
            .and_then(|()| project.check(&spec.check));
        let variant = spec.check.run.variant.as_deref();
        let lock = spec
            .check
            .run
            .parts
            .clone()
            .or_else(|| project.parts.clone());
        let own_boards = project.imported.design.boards.len();
        let design = applied(&project.imported.design, &config);
        let circuits = circuits(&design, variant, &config, lock.as_deref());
        let alone = if design.links.is_empty() {
            Vec::new()
        } else {
            alone(&design, variant, &config, lock.as_deref())
        };
        let reviews = Reviews::load(&project.dir.join(review::file_name(&project.main)), name);
        Snapshot {
            project: name.clone(),
            generation: 0,
            names: Names::new(&design),
            own_boards,
            circuits,
            alone,
            design,
            run: run.map(Arc::new).map_err(Arc::new),
            dir: project.dir,
            main: project.main,
            importer: project.importer,
            project_file: project.file.map(Arc::new),
            reviews: reviews.map(Arc::new).map_err(Arc::new),
            inputs: Inputs::default(),
        }
    }

    /// Does `edits` to the project file, all of them or none, and gives its path; a design without one gets it. It
    /// reads and writes the disk: not for the thread of a UI. The snapshot stays as it is: hand the path to
    /// [`Workspace::files_changed`](super::Workspace::files_changed) for the next one.
    ///
    /// # Errors
    ///
    /// The file changed since this snapshot was read, or an edit cannot be done; the file is as it was.
    pub fn edit(&self, edits: &[Edit]) -> Result<PathBuf, EditError> {
        let seen = match &self.project_file {
            Some(file) => &file.seen,
            None => &Seen::Absent,
        };
        project_file::write(&self.dir, &self.main, seen, edits)
    }

    /// The review file, whether it is there or not
    pub fn review_path(&self) -> PathBuf {
        self.dir.join(review::file_name(&self.main))
    }

    /// Whether `item` has a verdict that holds. A net or part whose connections are others than those judged has lost
    /// its verdict.
    pub fn standing(&self, item: &ItemRef) -> Standing {
        let reviews = match &self.reviews {
            Ok(reviews) => reviews,
            Err(e) => return Standing::Unknown(e.to_string()),
        };
        match reviews.get(item) {
            None => Standing::Open,
            Some(r) if self.connections(item).as_ref() == Some(&r.connections) => {
                Standing::Given(r.clone())
            }
            Some(r) => Standing::Changed(r.clone()),
        }
    }

    /// The hash of the connections of a net or part of the project's own boards
    fn connections(&self, item: &ItemRef) -> Option<String> {
        let subject = self.resolve(item)?;
        let is_own = self.is_own(subject.board());
        is_own.then(|| review::connections(&self.design, subject))?
    }

    /// Does `edits` to the review file, all of them or none, and gives its path. A verdict given on `today` rests on
    /// the connections in this snapshot. Like [`Snapshot::edit`] it reads and writes the disk and leaves the snapshot
    /// as it is. Verdicts on other items written meanwhile stay.
    ///
    /// # Errors
    ///
    /// The review file cannot be used or written, or an item is no net or part of the project's own boards; the file
    /// is as it was.
    pub fn review(&self, edits: &[ReviewEdit], today: Time) -> Result<PathBuf, ReviewError> {
        let mut changes = Vec::with_capacity(edits.len());
        for edit in edits {
            changes.push(match edit {
                ReviewEdit::TakeBack(item) => (item.clone(), None),
                ReviewEdit::Give {
                    item,
                    verdict,
                    comment,
                    audience,
                } => {
                    let connections = self
                        .connections(item)
                        .ok_or_else(|| ReviewError::NoSuchItem(Box::new(item.clone())))?;
                    let review = Review {
                        item: item.clone(),
                        verdict: *verdict,
                        comment: comment.clone(),
                        audience: audience.clone(),
                        date: today,
                        connections,
                    };
                    (item.clone(), Some(review))
                }
            });
        }
        let path = self.review_path();
        review::write(&path, &self.project, &changes)?;
        Ok(path)
    }

    /// This load with the review file as it is now, for a change of nothing else
    pub(super) fn with_reviews_of_now(&self) -> Snapshot {
        let reviews = Reviews::load(&self.review_path(), &self.project);
        Snapshot {
            reviews: reviews.map(Arc::new).map_err(Arc::new),
            ..self.clone()
        }
    }

    /// Whether the board is the project's own, not one linked to it
    pub fn is_own(&self, board: BoardId) -> bool {
        board.index() < self.own_boards
    }

    /// Whether other boards are linked to the project's
    pub fn is_system(&self) -> bool {
        !self.design.links.is_empty()
    }

    /// The names of an item of [`Snapshot::design`]; `None` when the design has no such item
    pub fn item(&self, subject: Subject) -> Option<ItemRef> {
        let (board, item) = self.names.item(&self.design, subject)?;
        Some(ItemRef {
            project: self.project.clone(),
            board,
            item,
        })
    }

    /// The item of [`Snapshot::design`] that `item` names; `None` when it is of another project or gone
    pub fn resolve(&self, item: &ItemRef) -> Option<Subject> {
        if item.project != self.project {
            return None;
        }
        self.names.subject(&self.design, &item.board, &item.item)
    }

    /// The board that `item` is on
    pub fn board_of(&self, item: &ItemRef) -> Option<BoardId> {
        self.resolve(&ItemRef {
            item: Item::Board,
            ..item.clone()
        })
        .map(Subject::board)
    }

    /// The circuit a board is in
    pub fn circuit(&self, board: BoardId) -> Option<&Circuit> {
        self.circuits.iter().find(|c| c.has(board))
    }

    /// The names of the power states of every circuit, each once, everything on first
    pub fn power_states(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for state in self.circuits.iter().flat_map(Circuit::states) {
            if !out.contains(&state.name.as_str()) {
                out.push(&state.name);
            }
        }
        out
    }
}

impl Circuit {
    fn new(
        design: Arc<Design>,
        board: BoardId,
        map: Option<Arc<SystemMap>>,
        cx: &Ctx,
        boards: &Design,
    ) -> Circuit {
        let b = design.board(board);
        let back = |s: Subject| map.as_ref().map_or(s, |m| m.subject(s));
        let mut out = Circuit {
            variant: cx.variant,
            analyses: Arc::new(Analyses::of(cx)),
            members: Vec::with_capacity(b.nets.len()),
            nets: BTreeMap::new(),
            parts: BTreeMap::new(),
            pins: BTreeMap::new(),
            map: map.clone(),
            board,
            design: design.clone(),
        };
        for i in 0..b.parts.len() {
            let id = PartId::from_index(i);
            if let Subject::Part(on, part) = back(Subject::Part(board, id)) {
                out.parts.insert((on, part), id);
            }
        }
        for (i, net) in b.nets.iter().enumerate() {
            let id = NetId::from_index(i);
            let mut members = Vec::new();
            if let Subject::Net(on, first) = back(Subject::Net(board, id)) {
                members.push((on, first));
            }
            // The map names one member of a joined net; its pins lead to the others
            let mut others = BTreeSet::new();
            for pin in &net.pins {
                let Subject::Pin(on, was) = back(Subject::Pin(board, *pin)) else {
                    continue;
                };
                out.pins.insert((on, was), *pin);
                if let Some(net) = boards.board(on).pin(was).net {
                    others.insert((on, net));
                }
            }
            if let Some(first) = members.first() {
                others.remove(first);
            }
            members.extend(others);
            out.nets.extend(members.iter().map(|m| (*m, id)));
            out.members.push(members);
        }
        out
    }

    /// The board the analyses are of
    pub fn on(&self) -> &Board {
        self.design.board(self.board)
    }

    /// The board as the checked variant mounts it
    pub fn view(&self) -> View<'_> {
        self.on().view(self.variant)
    }

    /// Whether a board of the snapshot is in this circuit
    pub fn has(&self, board: BoardId) -> bool {
        self.map.is_some() || board == self.board
    }

    /// The board and item of the snapshot's design behind an item of this circuit
    pub fn origin(&self, subject: Subject) -> Subject {
        self.map.as_ref().map_or(subject, |m| m.subject(subject))
    }

    /// The nets of the boards that a net of the circuit joins, the one that names it first
    pub fn members(&self, net: NetId) -> &[(BoardId, NetId)] {
        self.members.get(net.index()).map_or(&[], Vec::as_slice)
    }

    /// The circuit's net that a board's net is part of
    pub fn net(&self, board: BoardId, net: NetId) -> Option<NetId> {
        self.nets.get(&(board, net)).copied()
    }

    /// The circuit's part for a board's part
    pub fn part(&self, board: BoardId, part: PartId) -> Option<PartId> {
        self.parts.get(&(board, part)).copied()
    }

    /// The circuit's pin for a board's connected pin
    pub fn pin(&self, board: BoardId, pin: PinId) -> Option<PinId> {
        self.pins.get(&(board, pin)).copied()
    }

    /// The power states, everything on first
    pub fn states(&self) -> &[PowerState] {
        &self.analyses.power_states.states
    }

    /// The state called `name`, or everything on when it is `None` or this circuit has no such state
    pub fn state(&self, name: Option<&str>) -> Option<&PowerState> {
        let states = self.states();
        name.and_then(|name| states.iter().find(|s| s.name == name))
            .or_else(|| states.first())
    }

    /// What a calculation reads, in the state [`Circuit::state`] gives for `state`
    pub fn calc(&self, state: Option<&str>) -> erc_calc::Circuit<'_> {
        let of = &*self.analyses;
        erc_calc::Circuit {
            view: self.view(),
            classes: &of.classes,
            values: &of.values,
            power: &of.power,
            feeds: &of.feeds,
            data: &of.part_data,
            part_files: &of.part_files,
            mcu: &of.mcu,
            pins: &of.pins,
            tree: &of.power_tree,
            conduction: &of.conduction,
            states: &of.power_states,
            state: self.state(state),
            roles: &of.passive_roles,
            tech: &of.passive_tech,
            lock: of.lock.as_ref(),
            project: &of.facts,
        }
    }
}

impl Analyses {
    fn of(cx: &Ctx) -> Analyses {
        let i2c_devices = AddressInputs {
            view: cx.view(),
            classes: cx.classes(),
            values: cx.values(),
            power: cx.power(),
            pins: cx.pins(),
            data: &cx.part_data().entries,
            i2c: cx.i2c(),
        }
        .devices();
        Analyses {
            classes: cx.classes().clone(),
            values: cx.values().clone(),
            power: cx.power().clone(),
            feeds: cx.feeds().clone(),
            part_data: cx.part_data().clone(),
            part_files: cx.config().part_files.clone(),
            mcu: cx.mcu_pins().clone(),
            pins: cx.pins().clone(),
            conduction: cx.conduction().clone(),
            passive_roles: cx.passive_roles().clone(),
            passive_tech: cx.passive_tech().clone(),
            lock: cx.parts().cloned(),
            facts: crate::calc::project_facts(cx),
            power_tree: cx.power_tree().clone(),
            power_states: cx.power_states().clone(),
            i2c: cx.i2c().clone(),
            interfaces: cx.interfaces().clone(),
            i2c_devices,
        }
    }
}

/// The circuits of an opened project without a run of the checks, for a command that shows only them
pub(crate) fn circuits_of(
    project: &Project,
    variant: Option<&str>,
    config: &Config,
) -> Vec<Circuit> {
    let design = applied(&project.imported.design, config);
    circuits(&design, variant, config, project.parts.as_deref())
}

/// The design with its linked boards, needles and internals, as the engine checks it
fn applied(design: &Design, config: &Config) -> Arc<Design> {
    let (linked, _) = erc_checks::link::apply(design, config);
    let (placed, _) = erc_checks::needles::apply(&linked, config);
    let (whole, _) = erc_checks::internals::apply(&placed, config);
    Arc::new(whole.into_owned())
}

/// A design with its links as one circuit, or each board as one
fn circuits(
    design: &Arc<Design>,
    variant: Option<&str>,
    config: &Config,
    lock: Option<&PartsLock>,
) -> Vec<Circuit> {
    let circuit = |of: &Arc<Design>, board: BoardId, map| {
        let variant = variant.and_then(|v| of.board(board).variant_by_name(v));
        let cx = Ctx::new(of, board, variant, config).with_parts(lock);
        Circuit::new(of.clone(), board, map, &cx, design)
    };
    if design.links.is_empty() {
        let boards = (0..design.boards.len()).map(BoardId::from_index);
        boards.map(|b| circuit(design, b, None)).collect()
    } else {
        let system = erc_model::system::flatten(design);
        let flat = Arc::new(system.design);
        vec![circuit(&flat, BoardId(0), Some(Arc::new(system.map)))]
    }
}

fn alone(
    design: &Design,
    variant: Option<&str>,
    config: &Config,
    lock: Option<&PartsLock>,
) -> Vec<Alone> {
    let boards = design.boards.iter().enumerate();
    boards
        .map(|(i, b)| {
            let variant = variant.and_then(|v| b.variant_by_name(v));
            let cx = Ctx::new(design, BoardId::from_index(i), variant, config).with_parts(lock);
            Alone {
                classes: cx.classes().clone(),
                power: cx.power().clone(),
            }
        })
        .collect()
}

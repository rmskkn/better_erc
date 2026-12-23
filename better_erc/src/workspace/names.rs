//! The names of a design's items and which of a name each is, to go between a [`Subject`] and an [`Item`].

use super::item::{Item, Nth};
use erc_model::layout::PadId;
use erc_model::{Board, BoardId, Design, LabelId, NetId, PartId, PinId, SheetId, Subject};
use std::collections::BTreeMap;

/// Items by name, those of one name in the order of the design
#[derive(Clone, Debug)]
struct Index<K> {
    by_name: BTreeMap<K, Vec<usize>>,
    /// Of each item, how many of its name come before it
    before: Vec<usize>,
}

impl<K: Ord> Index<K> {
    fn new(names: impl Iterator<Item = K>) -> Index<K> {
        let mut by_name: BTreeMap<K, Vec<usize>> = BTreeMap::new();
        let mut before = Vec::new();
        for (i, name) in names.enumerate() {
            let same = by_name.entry(name).or_default();
            before.push(same.len());
            same.push(i);
        }
        Index { by_name, before }
    }

    fn nth(&self, name: &str, item: usize) -> Option<Nth> {
        self.before.get(item).map(|n| Nth::at(name, *n))
    }

    fn find(&self, name: &K, nth: &Nth) -> Option<usize> {
        self.by_name.get(name)?.get(nth.index()).copied()
    }
}

/// The names on one board
#[derive(Clone, Debug)]
struct BoardNames {
    parts: Index<String>,
    nets: Index<String>,
    sheets: Index<String>,
    /// By sheet and text
    labels: Index<(SheetId, String)>,
    /// By the footprint's reference and the number
    pads: Index<(String, String)>,
    sheet_paths: Vec<String>,
}

impl BoardNames {
    fn new(b: &Board) -> BoardNames {
        let sheet_paths: Vec<String> = (0..b.sheets.len())
            .map(|i| b.sheet_path(SheetId::from_index(i)))
            .collect();
        let pads = b.layout.iter().flat_map(|l| {
            l.pads.iter().map(|pad| {
                let reference = l.footprint(pad.footprint).reference.clone();
                (reference, pad.number.clone())
            })
        });
        BoardNames {
            parts: Index::new(b.parts.iter().map(|p| p.designator.clone())),
            nets: Index::new(b.nets.iter().map(|n| n.name.clone())),
            sheets: Index::new(sheet_paths.iter().cloned()),
            labels: Index::new(b.labels.iter().map(|l| (l.sheet, l.text.clone()))),
            pads: Index::new(pads),
            sheet_paths,
        }
    }

    fn sheet(&self, sheet: SheetId) -> Option<Nth> {
        self.sheets
            .nth(self.sheet_paths.get(sheet.index())?, sheet.index())
    }
}

/// The names of every board of a design
#[derive(Clone, Debug)]
pub(super) struct Names {
    boards: Index<String>,
    of_board: Vec<BoardNames>,
}

impl Names {
    pub(super) fn new(design: &Design) -> Names {
        Names {
            boards: Index::new(design.boards.iter().map(|b| b.name.clone())),
            of_board: design.boards.iter().map(BoardNames::new).collect(),
        }
    }

    /// The names of `subject`; `None` when `design` has no such item
    pub(super) fn item(&self, design: &Design, subject: Subject) -> Option<(Nth, Item)> {
        let board_id = subject.board();
        let b = design.boards.get(board_id.index())?;
        let names = self.of_board.get(board_id.index())?;
        let part = |p: PartId| {
            names
                .parts
                .nth(&b.parts.get(p.index())?.designator, p.index())
        };
        let item = match subject {
            Subject::Board(_) => Item::Board,
            Subject::Part(_, p) => Item::Part(part(p)?),
            Subject::Pin(_, id) => {
                let pin = b.pins.get(id.index())?;
                let same = b.pins_by_number(pin.part, &pin.number);
                Item::Pin {
                    part: part(pin.part)?,
                    pin: Nth::at(&pin.number, same.take_while(|p| *p != id).count()),
                }
            }
            Subject::Net(_, n) => {
                Item::Net(names.nets.nth(&b.nets.get(n.index())?.name, n.index())?)
            }
            Subject::Sheet(_, s) => Item::Sheet(names.sheet(s)?),
            Subject::Label(_, l) => {
                let label = b.labels.get(l.index())?;
                Item::Label {
                    sheet: names.sheet(label.sheet)?,
                    label: names.labels.nth(&label.text, l.index())?,
                }
            }
            Subject::Pad(_, p) => {
                let layout = b.layout.as_ref()?;
                let pad = layout.pads.get(p.index())?;
                Item::Pad {
                    footprint: layout.footprint(pad.footprint).reference.clone(),
                    pad: names.pads.nth(&pad.number, p.index())?,
                }
            }
        };
        Some((self.boards.nth(&b.name, board_id.index())?, item))
    }

    pub(super) fn board(&self, board: &Nth) -> Option<BoardId> {
        self.boards
            .find(&board.name, board)
            .map(BoardId::from_index)
    }

    /// The item of these names; `None` when `design` has none
    pub(super) fn subject(&self, design: &Design, board: &Nth, item: &Item) -> Option<Subject> {
        let id = self.board(board)?;
        let b = design.boards.get(id.index())?;
        let names = self.of_board.get(id.index())?;
        let part = |n: &Nth| names.parts.find(&n.name, n).map(PartId::from_index);
        let sheet = |n: &Nth| names.sheets.find(&n.name, n).map(SheetId::from_index);
        Some(match item {
            Item::Board => Subject::Board(id),
            Item::Part(n) => Subject::Part(id, part(n)?),
            Item::Pin { part: of, pin } => {
                let found: Option<PinId> = b.pins_by_number(part(of)?, &pin.name).nth(pin.index());
                Subject::Pin(id, found?)
            }
            Item::Net(n) => Subject::Net(id, names.nets.find(&n.name, n).map(NetId::from_index)?),
            Item::Sheet(n) => Subject::Sheet(id, sheet(n)?),
            Item::Label { sheet: on, label } => {
                let key = (sheet(on)?, label.name.clone());
                let found = names.labels.find(&key, label);
                Subject::Label(id, found.map(LabelId::from_index)?)
            }
            Item::Pad { footprint, pad } => {
                let key = (footprint.clone(), pad.name.clone());
                Subject::Pad(id, names.pads.find(&key, pad).map(PadId::from_index)?)
            }
        })
    }
}

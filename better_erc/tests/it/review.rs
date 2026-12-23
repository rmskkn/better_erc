//! The review file (VIEW-17): verdicts by item that survive a reload, are lost when the item changes, and are written
//! without a check run.

use better_erc::model::Time;
use better_erc::review::{ReviewEdit, ReviewError, Standing, Verdict};
use better_erc::workspace::{
    Item, ItemRef, Nth, OpenSpec, ProjectName, Snapshot, Workspace, WorkspaceOptions,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Only a hang takes this long
const HANG: Duration = Duration::from_secs(120);

const RAIL: &str = "+3V3_OPA";

struct Opened {
    workspace: Workspace,
    name: ProjectName,
    schematic: PathBuf,
}

/// The project on `name` (`dir/name` with everything in `dir`), in a fresh directory
fn open(name: &str, test: &str) -> Opened {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
    let from = sources.join(name).with_extension("kicad_sch");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("review-{test}"));
    // Left by an earlier run
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let schematic = dir.join("board.kicad_sch");
    std::fs::copy(from, &schematic).unwrap();
    let (workspace, _) = Workspace::new(WorkspaceOptions {
        watch: false,
        ..WorkspaceOptions::default()
    });
    let name = workspace.open(OpenSpec::new(&schematic));
    Opened {
        workspace,
        name,
        schematic,
    }
}

impl Opened {
    fn now(&self) -> Arc<Snapshot> {
        assert!(self.workspace.wait_idle(HANG), "a load hangs");
        self.workspace.snapshot(&self.name).expect("it loads")
    }

    fn item(&self, item: Item) -> ItemRef {
        ItemRef {
            project: self.name.clone(),
            board: Nth::first("board"),
            item,
        }
    }

    fn net(&self) -> ItemRef {
        self.item(Item::Net(Nth::first(RAIL)))
    }

    fn part(&self) -> ItemRef {
        self.item(Item::Part(Nth::first("U4")))
    }

    fn write(&self, edits: &[ReviewEdit]) -> Arc<Snapshot> {
        let path = self.now().review(edits, day()).unwrap();
        self.workspace.files_changed(&[path]);
        self.now()
    }

    /// Changes the schematic and reads it again
    fn change(&self, from: &str, to: &str) -> Arc<Snapshot> {
        let text = std::fs::read_to_string(&self.schematic).unwrap();
        assert!(text.contains(from), "{from}");
        std::fs::write(&self.schematic, text.replace(from, to)).unwrap();
        self.workspace
            .files_changed(std::slice::from_ref(&self.schematic));
        self.now()
    }
}

fn day() -> Time {
    Time::parse("2026-12-23").unwrap()
}

fn give(item: ItemRef, verdict: Verdict) -> ReviewEdit {
    ReviewEdit::Give {
        item,
        verdict,
        comment: None,
        audience: None,
    }
}

fn verdict(standing: Standing) -> Verdict {
    match standing {
        Standing::Given(review) => review.verdict,
        other => panic!("no verdict holds: {other:?}"),
    }
}

#[test]
fn a_verdict_is_kept_beside_the_design_and_needs_no_check_run() {
    let project = open("rail-1_unpowered_pins", "kept");
    let before = project.now();
    assert_eq!(before.standing(&project.net()), Standing::Open);

    project.write(&[give(project.part(), Verdict::Approved)]);
    let first = project.now();
    let after = project.write(&[ReviewEdit::Give {
        item: project.net(),
        verdict: Verdict::Rejected,
        comment: Some("a \"load switch\"\nwith its discharge".into()),
        audience: Some("schematic".into()),
    }]);
    assert!(Arc::ptr_eq(
        first.run.as_ref().unwrap(),
        after.run.as_ref().unwrap()
    ));
    assert!(after.generation > first.generation);
    let Standing::Given(review) = after.standing(&project.net()) else {
        panic!("{:?}", after.standing(&project.net()));
    };
    assert_eq!(review.verdict, Verdict::Rejected);
    assert_eq!(
        review.comment.as_deref(),
        Some("a \"load switch\"\nwith its discharge")
    );
    assert_eq!(review.audience.as_deref(), Some("schematic"));
    assert_eq!(review.date, day());
    assert_eq!(verdict(after.standing(&project.part())), Verdict::Approved);

    let text = std::fs::read_to_string(after.review_path()).unwrap();
    assert!(text.contains("item = \"board/net:+3V3_OPA\""), "{text}");
    assert!(text.contains("date = 2026-12-23\n"), "{text}");
}

#[test]
fn a_changed_item_loses_its_verdict() {
    let project = open("rail-1_unpowered_pins", "changed");
    project.write(&[
        give(project.net(), Verdict::Approved),
        give(project.part(), Verdict::Approved),
    ]);
    // The part has another name now: the net connects other pins, and the part is gone
    let after = project.change("\"U4\"", "\"U44\"");
    assert!(matches!(
        after.standing(&project.net()),
        Standing::Changed(_)
    ));
    assert!(matches!(
        after.standing(&project.part()),
        Standing::Changed(_)
    ));
    let renamed = project.item(Item::Part(Nth::first("U44")));
    assert_eq!(after.standing(&renamed), Standing::Open);

    let back = project.change("\"U44\"", "\"U4\"");
    assert_eq!(verdict(back.standing(&project.net())), Verdict::Approved);
}

#[test]
fn verdicts_written_meanwhile_stay() {
    let project = open("rail-1_unpowered_pins", "meanwhile");
    let old = project.now();
    old.review(&[give(project.net(), Verdict::Approved)], day())
        .unwrap();
    let path = old
        .review(&[give(project.part(), Verdict::Rejected)], day())
        .unwrap();
    project.workspace.files_changed(&[path]);
    let now = project.now();
    assert_eq!(verdict(now.standing(&project.net())), Verdict::Approved);
    assert_eq!(verdict(now.standing(&project.part())), Verdict::Rejected);

    let now = project.write(&[ReviewEdit::TakeBack(project.net())]);
    assert_eq!(now.standing(&project.net()), Standing::Open);
    assert_eq!(verdict(now.standing(&project.part())), Verdict::Rejected);
}

#[test]
fn a_file_that_cannot_be_used_stays_as_it_is() {
    let project = open("rail-1_unpowered_pins", "unusable");
    let path = project.now().review_path();
    let text = "[[review]]\nitem = \"board/U4\"\nverdict = \"maybe\"\n";
    std::fs::write(&path, text).unwrap();
    project.workspace.files_changed(std::slice::from_ref(&path));
    let now = project.now();
    let Standing::Unknown(why) = now.standing(&project.net()) else {
        panic!("{:?}", now.standing(&project.net()));
    };
    assert!(
        why.contains("board.review.toml") && why.contains("maybe"),
        "{why}"
    );
    let refused = now.review(&[give(project.net(), Verdict::Approved)], day());
    assert!(matches!(refused, Err(ReviewError::Form { .. })));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn only_nets_and_parts_that_are_there_have_a_verdict() {
    let project = open("rail-1_unpowered_pins", "items");
    let now = project.now();
    for item in [Item::Board, Item::Net(Nth::first("no such net"))] {
        let refused = now.review(&[give(project.item(item), Verdict::Approved)], day());
        assert!(matches!(refused, Err(ReviewError::NoSuchItem(_))));
    }
    assert!(!now.review_path().exists());
}

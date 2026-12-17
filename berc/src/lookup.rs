//! `berc net` and `berc part`: where a signal goes, and what a part's pins are on (`TOOL-26`).

use crate::{ListFormat, complete, error, progress};
use better_erc::CheckError;
use better_erc::lookup::{self, LookupOptions};
use clap::ValueHint;
use clap_complete::engine::ArgValueCandidates;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

/// Exit codes and examples of `berc net`, under its --help
pub const NET_AFTER_HELP: &str = "Exit codes: 0 shown, 2 usage or read error, no net or several match the name.\n\n\
Examples:\n  berc net USB_VBUS_S\n  berc net /MCU/USB_VBUS_S hw/board --depth 2\n  berc net U301.PD2\n  \
berc net usb_vbus --findings\n  berc net HUB_EN --sch\n  berc net HUB_EN --sch=hub_en.svg --format json";

/// Exit codes and examples of `berc part`, under its --help
pub const PART_AFTER_HELP: &str = "Exit codes: 0 shown, 2 usage or read error, no part or several match the \
reference.\n\nExamples:\n  berc part U2101\n  berc part U301 hw/board --pins 'PA*'\n  berc part U301 --pins usart\n  \
berc part R303 --findings --format json";

/// What `berc net` takes
#[derive(clap::Args)]
pub struct NetArgs {
    /// The net: its full name (`/MCU/USB_VBUS_S`), a label drawn on any sheet or the last part of its name
    /// (`USB_VBUS_S`), or a pin as REF.PIN with the pin's number or name (`U301.55`, `U301.PD2`); case and then a
    /// part of the name are tried when nothing matches exactly
    #[arg(add = ArgValueCandidates::new(complete::net_names))]
    name: String,
    /// The design: a directory with one design in it, or a design file
    #[arg(value_hint = ValueHint::AnyPath, default_value = ".")]
    project: PathBuf,
    /// How many two-pin passives deep the tree goes; 0 shows no tree
    #[arg(long, value_name = "N", default_value_t = lookup::DEPTH_DEFAULT)]
    depth: usize,
    /// Write an SVG excerpt of the drawing: one crop of each sheet the net and the nets behind its passives are on,
    /// the net in orange; to FILE, else to `net-NAME.svg` in the current directory
    #[arg(long, value_name = "FILE", num_args = 0..=1, require_equals = true, value_hint = ValueHint::FilePath)]
    sch: Option<Option<PathBuf>>,
    #[command(flatten)]
    common: Common,
}

/// What `berc part` takes
#[derive(clap::Args)]
pub struct PartArgs {
    /// The part's reference (`U2101`); case is ignored when nothing matches exactly
    #[arg(add = ArgValueCandidates::new(complete::part_references))]
    reference: String,
    /// The design: a directory with one design in it, or a design file
    #[arg(value_hint = ValueHint::AnyPath, default_value = ".")]
    project: PathBuf,
    /// Only the pins whose number, name, alternate or net match: a glob with `*` and `?` (`PA*`), else the number
    /// exactly or a part of the rest (`usart`); case is ignored
    #[arg(long, value_name = "PATTERN")]
    pins: Option<String>,
    #[command(flatten)]
    common: Common,
}

/// The options both commands share
#[derive(clap::Args)]
struct Common {
    /// The variant whose fitted parts count (DNP is marked by it)
    #[arg(long, value_name = "V", add = ArgValueCandidates::new(complete::variants))]
    variant: Option<String>,
    /// Run the checks and add the findings that name it (slower: every check runs)
    #[arg(long)]
    findings: bool,
    /// Text for a person, JSON for a program
    #[arg(long, value_enum, default_value_t = ListFormat::Text)]
    format: ListFormat,
    /// The same as --format json
    #[arg(long, conflicts_with = "format")]
    json: bool,
}

impl Common {
    fn options(&self, depth: usize) -> LookupOptions {
        LookupOptions {
            variant: self.variant.clone(),
            depth,
            findings: self.findings,
        }
    }

    fn json(&self) -> bool {
        self.json || matches!(self.format, ListFormat::Json)
    }
}

/// `berc net`
pub fn net(args: &NetArgs) -> ExitCode {
    let opts = args.common.options(args.depth);
    let spinner = progress::Delayed::start();
    spinner.set(
        if opts.findings {
            "checking the design"
        } else {
            "reading the design"
        }
        .into(),
    );
    let found = lookup::net_drawn(&args.project, &args.name, &opts, args.sch.is_some());
    spinner.finish();
    match found {
        Ok((mut r, svg)) => {
            if let Some(file) = &args.sch {
                let Some(svg) = svg else {
                    return fail("the design has no drawing to excerpt");
                };
                let path = file.clone().unwrap_or_else(|| drawing_file(&r.net));
                if let Err(e) = std::fs::write(&path, svg) {
                    return fail(&format!("cannot write {}: {e}", path.display()));
                }
                r.drawing = Some(path.display().to_string());
            }
            show(
                args.common.json().then(|| serde_json::to_string_pretty(&r)),
                |c| r.render(c),
            )
        }
        Err(e) => fail(&e.to_string()),
    }
}

/// `net-NAME.svg` for the net's leaf name, with what a file name cannot hold replaced
fn drawing_file(net: &str) -> PathBuf {
    let leaf = net.rsplit('/').next().unwrap_or(net);
    let safe: String = leaf
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || "+-_.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    PathBuf::from(format!("net-{safe}.svg"))
}

/// `berc part`
pub fn part(args: &PartArgs) -> ExitCode {
    let opts = args.common.options(0);
    let spinner = progress::Delayed::start();
    spinner.set(
        if opts.findings {
            "checking the design"
        } else {
            "reading the design"
        }
        .into(),
    );
    let found = lookup::part(&args.project, &args.reference, args.pins.as_deref(), &opts);
    spinner.finish();
    match found {
        Ok(r) => show(
            args.common.json().then(|| serde_json::to_string_pretty(&r)),
            |c| r.render(c),
        ),
        Err(e) => fail(&e.to_string()),
    }
}

/// A report on stdout: JSON, or text coloured on a terminal (anstream drops the colour on a pipe or with NO_COLOR)
fn show(json: Option<serde_json::Result<String>>, text: impl Fn(bool) -> String) -> ExitCode {
    if let Some(json) = json {
        return match json {
            Ok(j) => {
                let _ = std::io::stdout().lock().write_all((j + "\n").as_bytes());
                ExitCode::SUCCESS
            }
            Err(e) => fail(&e.to_string()),
        };
    }
    let _ = anstream::stdout().write_all(text(true).as_bytes());
    ExitCode::SUCCESS
}

fn fail(msg: &str) -> ExitCode {
    error(msg);
    ExitCode::from(CheckError::EXIT_CODE)
}

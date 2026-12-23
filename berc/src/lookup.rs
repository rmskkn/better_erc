//! `berc net` and `berc part`: where a signal goes, and what a part's pins are on (`TOOL-26`); `berc parts list`: the
//! same for every part of many designs.

use crate::many::Jobs;
use crate::{ListFormat, complete, error, progress};
use better_erc::CheckError;
use better_erc::lookup::{self, DesignParts, LookupOptions, PartsReport};
use clap::ValueHint;
use clap_complete::engine::ArgValueCandidates;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

/// Exit codes and examples of `berc net`, under its --help
pub const NET_AFTER_HELP: &str = "Exit codes: 0 shown, 2 usage or read error, no net or several match the name.\n\n\
Examples:\n  berc net USB_VBUS_S\n  berc net /MCU/USB_VBUS_S hw/board --depth 2\n  berc net U301.PD2\n  \
berc net usb_vbus --findings\n  berc net HUB_EN --sch --depth 2\n  berc net HUB_EN --format json";

/// Exit codes and examples of `berc part`, under its --help
pub const PART_AFTER_HELP: &str = "Exit codes: 0 shown, 2 usage or read error, no part or several match the \
reference.\n\nExamples:\n  berc part U2101\n  berc part U301 hw/board --pins 'PA*'\n  berc part U301 --pins usart\n  \
berc part R303 --findings --format json";

/// Exit codes and examples of `berc parts list`, under its --help
pub const PARTS_LIST_AFTER_HELP: &str = "Exit codes: 0 listed, 2 usage error, or a design that could not be read \
(the others are still listed).\n\nExamples:\n  berc parts list hw/board\n  \
berc parts list hw/*/*.kicad_pro --format json > parts.json\n  \
berc parts list --format json | jq '.designs[].parts[] | select(.class == \"MCU\") | .mpns'";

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
    /// Draw the net top to bottom in place of the pin list and the tree: the net as a vertical line, each pin and
    /// passive on a row of its own, the net behind a passive as a short branch, rails and grounds as end symbols
    #[arg(long)]
    sch: bool,
    /// Draw with plain ASCII instead of box-drawing characters
    #[arg(long, requires = "sch")]
    ascii: bool,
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

/// What `berc parts list` takes
#[derive(clap::Args)]
pub struct PartsListArgs {
    /// The designs: each a directory with one design in it, or a design file
    #[arg(value_hint = ValueHint::AnyPath, default_value = ".")]
    projects: Vec<PathBuf>,
    /// The variant whose fitted parts count (DNP is marked by it)
    #[arg(long, value_name = "V", add = ArgValueCandidates::new(complete::variants))]
    variant: Option<String>,
    #[command(flatten)]
    jobs: Jobs,
    /// Text: one line per part; JSON: each part with its pins
    #[arg(long, value_enum, default_value_t = ListFormat::Text)]
    format: ListFormat,
}

/// The options `berc net` and `berc part` share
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
    let found = lookup::net(&args.project, &args.name, &opts);
    spinner.finish();
    match found {
        Ok(r) => show(
            args.common.json().then(|| serde_json::to_string_pretty(&r)),
            |c| {
                if args.sch {
                    r.render_drawn(c, args.ascii)
                } else {
                    r.render(c)
                }
            },
        ),
        Err(e) => fail(&e.to_string()),
    }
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

/// `berc parts list`
pub fn parts_list(args: &PartsListArgs) -> ExitCode {
    let opts = LookupOptions {
        variant: args.variant.clone(),
        ..LookupOptions::default()
    };
    let spinner = progress::Delayed::start();
    spinner.set(format!("reading {} designs", args.projects.len()));
    let designs = args.jobs.map(&args.projects, &spinner, |path| {
        DesignParts::of(path, &opts)
    });
    spinner.finish();
    let report = PartsReport::new(designs);
    let json = matches!(args.format, ListFormat::Json);
    let shown = show(
        json.then(|| serde_json::to_string_pretty(&report)),
        |colour| report.render(colour),
    );
    // The text names them itself
    if json {
        for d in &report.designs {
            if let Some(e) = &d.error {
                error(&format!("{}: {e}", d.path.display()));
            }
        }
    }
    if report.is_complete() {
        shown
    } else {
        ExitCode::from(CheckError::EXIT_CODE)
    }
}

/// A report on stdout: JSON, or text coloured on a terminal (anstream drops the colour on a pipe or with NO_COLOR)
pub fn show(json: Option<serde_json::Result<String>>, text: impl Fn(bool) -> String) -> ExitCode {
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

pub fn fail(msg: &str) -> ExitCode {
    error(msg);
    ExitCode::from(CheckError::EXIT_CODE)
}

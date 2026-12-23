//! `berc calc`: what the circuits of a design do, in figures.

use crate::lookup::{fail, show};
use crate::{complete, progress};
use better_erc::calc::{self, CalcOptions, CalcReport, Unknowns};
use clap::{ValueEnum, ValueHint};
use clap_complete::engine::ArgValueCandidates;
use std::path::PathBuf;
use std::process::ExitCode;

/// Exit codes and examples, under the --help
pub const AFTER_HELP: &str = "Exit codes: 0 shown (also when there is no such circuit), 2 usage or read error, or a \
name the design does not have.\n\nExamples:\n  berc calc\n  berc calc --list\n  \
berc calc hw/board --only divider --part R12\n  berc calc --only divider --set top=5.25 --net VBUS_SENSE\n  \
berc calc --state sleep --format md > calculations.md\n  \
berc calc --format json | jq '.sections[].entries[] | {title, figures}'";

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum CalcFormat {
    /// For a terminal
    Text,
    /// For a program, schema 1: numbers in base units
    Json,
    /// Markdown, for a design document
    Md,
}

/// What `berc calc` takes
#[derive(clap::Args)]
pub struct CalcArgs {
    /// The design: a directory with one design in it, or a design file
    #[arg(value_hint = ValueHint::AnyPath, default_value = ".")]
    project: PathBuf,
    /// List the calculations with their inputs and read no design
    #[arg(long, conflicts_with_all = ["project", "only", "part", "net", "state", "variant", "set", "all"])]
    list: bool,
    /// Only this calculation; give it again for more
    #[arg(long, value_name = "NAME", add = ArgValueCandidates::new(complete::calculations))]
    only: Vec<String>,
    /// Only circuits with this part, by its reference
    #[arg(long, value_name = "R", add = ArgValueCandidates::new(complete::part_references))]
    part: Option<String>,
    /// Only circuits with this net, by its full name or its last part
    #[arg(long, value_name = "N", add = ArgValueCandidates::new(complete::net_names))]
    net: Option<String>,
    /// The power state the figures hold in; without it everything is on
    #[arg(long, value_name = "S", add = ArgValueCandidates::new(complete::power_states))]
    state: Option<String>,
    /// The variant whose fitted parts count
    #[arg(long, value_name = "V", add = ArgValueCandidates::new(complete::variants))]
    variant: Option<String>,
    /// An input of the one calculation in --only; --list shows them
    #[arg(long, value_name = "KEY=VALUE", value_parser = parse_input,
          add = ArgValueCandidates::new(complete::calculation_inputs))]
    set: Vec<(String, String)>,
    /// Show the circuits without a known figure too, not only their number and what they lack. --part and --net do so
    /// by themselves, and JSON always has them.
    #[arg(long)]
    all: bool,
    /// How to show them
    #[arg(long, value_enum, default_value_t = CalcFormat::Text)]
    format: CalcFormat,
}

fn parse_input(text: &str) -> Result<(String, String), String> {
    match text.split_once('=') {
        Some((key, value)) if !key.is_empty() => Ok((key.to_owned(), value.to_owned())),
        _ => Err("an input is KEY=VALUE".to_owned()),
    }
}

/// `berc calc`
pub fn calc(args: CalcArgs) -> ExitCode {
    let format = args.format;
    if args.list {
        return list(format);
    }
    let unknowns = match args.all || args.part.is_some() || args.net.is_some() {
        true => Unknowns::Shown,
        false => Unknowns::Folded,
    };
    let opts = CalcOptions {
        variant: args.variant,
        only: args.only,
        part: args.part,
        net: args.net,
        state: args.state,
        given: args.set.into_iter().collect(),
    };
    let spinner = progress::Delayed::start();
    spinner.set("reading the design".into());
    let report = calc::run(&args.project, &opts);
    spinner.finish();
    match report {
        Ok(report) => print(&report, unknowns, format),
        Err(e) => fail(&e.to_string()),
    }
}

fn print(report: &CalcReport, unknowns: Unknowns, format: CalcFormat) -> ExitCode {
    let json = (format == CalcFormat::Json).then(|| serde_json::to_string_pretty(report));
    show(json, |colour| match format {
        CalcFormat::Md => report.markdown(unknowns),
        CalcFormat::Text | CalcFormat::Json => report.render(unknowns, colour),
    })
}

fn list(format: CalcFormat) -> ExitCode {
    let calcs = calc::calculations();
    let json = (format == CalcFormat::Json).then(|| serde_json::to_string_pretty(calcs));
    show(json, |colour| match format {
        CalcFormat::Md => calc::markdown_list(calcs),
        CalcFormat::Text | CalcFormat::Json => calc::render_list(calcs, colour),
    })
}

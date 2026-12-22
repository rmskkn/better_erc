//! `berc checks compare`: the findings of another berc version against this one's, over many designs.

use crate::many::Jobs;
use crate::{ListFormat, VERSION, complete, error, open_options, progress};
use better_erc::diff::findings::{DesignFindings, Findings, FindingsDiff};
use better_erc::{CheckError, CheckOptions, RunOptions};
use clap::ValueHint;
use clap_complete::engine::ArgValueCandidates;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

/// Exit codes and examples of `berc checks compare`, under its --help
pub const COMPARE_AFTER_HELP: &str = "Exit codes: 0 the same findings on every design, 1 findings gone or added, \
2 usage error, or a design that one of the versions could not check (the others are still compared).\n\n\
Examples:\n  berc checks compare --against ~/old/berc hw/board\n  \
berc checks compare --against ~/old/berc hw/*/*.kicad_pro --format json\n  \
berc checks compare --against ~/old/berc hw/a hw/b --only I2C,BOM-5";

/// What `berc checks compare` takes
#[derive(clap::Args)]
pub struct CompareArgs {
    /// The designs: each a directory with one design in it, or a design file
    #[arg(value_hint = ValueHint::AnyPath, default_value = ".")]
    projects: Vec<PathBuf>,
    /// The berc binary to compare with, usually an older version: a path, or a name on PATH
    #[arg(long, value_name = "BERC", value_hint = ValueHint::ExecutablePath)]
    against: PathBuf,
    /// Check this variant instead of the base design
    #[arg(long, value_name = "V", add = ArgValueCandidates::new(complete::variants))]
    variant: Option<String>,
    /// Compare only the findings of these check ids and categories, comma-separated (`I2C,BOM-5`); every check
    /// still runs
    #[arg(long, value_name = "CAT,ID", value_delimiter = ',',
          add = ArgValueCandidates::new(complete::check_ids_and_categories))]
    only: Vec<String>,
    #[command(flatten)]
    jobs: Jobs,
    #[arg(long, value_enum, default_value_t = ListFormat::Text)]
    format: ListFormat,
}

/// `berc checks compare`
pub fn compare(args: &CompareArgs) -> ExitCode {
    if let Some(id) = args.only.iter().find(|o| !in_catalogue(o)) {
        error(&format!("--only {id}: no check or category of that name"));
        return ExitCode::from(CheckError::EXIT_CODE);
    }
    let old = match version(&args.against) {
        Ok(v) => v,
        Err(e) => {
            error(&format!("--against {}: {e}", args.against.display()));
            return ExitCode::from(CheckError::EXIT_CODE);
        }
    };
    let spinner = progress::Delayed::start();
    spinner.set(format!("checking {} designs", args.projects.len()));
    let designs = args
        .jobs
        .map(&args.projects, &spinner, |path| design(path, args));
    spinner.finish();
    let diff = FindingsDiff::new(old, format!("berc {VERSION}"), designs);
    match args.format {
        ListFormat::Text => {
            let _ = anstream::stdout()
                .lock()
                .write_all(diff.render(true).as_bytes());
        }
        ListFormat::Json => {
            let json = serde_json::to_string_pretty(&diff).expect("a comparison serialises");
            let _ = writeln!(std::io::stdout().lock(), "{json}");
            // The text names them itself
            for d in &diff.designs {
                if let Some(e) = &d.error {
                    error(&format!("{}: {e}", d.path.display()));
                }
            }
        }
    }
    if !diff.is_complete() {
        ExitCode::from(CheckError::EXIT_CODE)
    } else if diff.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Whether `--only` names a check of the catalogue, planned ones included, or a category
fn in_catalogue(name: &str) -> bool {
    let catalogue = better_erc::checks::catalogue::catalogue();
    catalogue.entry(name).is_some() || catalogue.categories.iter().any(|c| c.id == name)
}

/// The findings of both versions on one design, compared
fn design(path: &Path, args: &CompareArgs) -> DesignFindings {
    let sides = old_findings(path, args)
        .map_err(|e| format!("old: {e}"))
        .and_then(|old| {
            let new = new_findings(path, args).map_err(|e| format!("new: {e}"))?;
            Ok((old, new))
        });
    match sides {
        Ok((mut old, mut new)) => {
            // Both sides run every check: a check that takes over another's finding does so on both
            old.keep(&args.only);
            new.keep(&args.only);
            DesignFindings::of(path.to_path_buf(), &old, &new)
        }
        Err(e) => DesignFindings::failed(path.to_path_buf(), e),
    }
}

/// This version's findings, as `berc check` gives them
fn new_findings(path: &Path, args: &CompareArgs) -> Result<Findings, CheckError> {
    let opts = CheckOptions {
        run: RunOptions {
            variant: args.variant.clone(),
            ..RunOptions::default()
        },
        today: better_erc::checks::project::today(),
        ..CheckOptions::default()
    };
    let open = open_options(&opts.run.config);
    let run = better_erc::check_path(path, &open, &opts, &mut |_| {})?;
    Ok(Findings::of(&run.report))
}

/// The other version's findings, from its JSON report
fn old_findings(path: &Path, args: &CompareArgs) -> Result<Findings, String> {
    let mut command = other_berc(&args.against);
    command.args(["check", "--format", "json"]);
    if let Some(v) = &args.variant {
        command.arg("--variant").arg(v);
    }
    let out = command
        .arg("--")
        .arg(path)
        .output()
        .map_err(|e| e.to_string())?;
    // 1 says that there are findings; anything higher that there is no report to compare
    if !matches!(out.status.code(), Some(0 | 1)) {
        return Err(failure(&out));
    }
    let text = String::from_utf8(out.stdout).map_err(|e| format!("its report: {e}"))?;
    Findings::from_json(&text).map_err(|e| format!("its report: {e}"))
}

/// The version line of another berc, `berc 0.12.0 (a96fb016, commit ...)`
fn version(berc: &Path) -> Result<String, String> {
    let out = other_berc(berc)
        .arg("--version")
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(failure(&out));
    }
    let line = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if line.starts_with("berc ") {
        Ok(line)
    } else {
        Err(format!("not a berc: its --version says {line:?}"))
    }
}

/// A run of another berc that neither reads this terminal nor counts in the usage record
fn other_berc(berc: &Path) -> Command {
    let mut command = Command::new(berc);
    command
        .stdin(Stdio::null())
        .env("BERC_USAGE", "off")
        .env_remove("COMPLETE");
    command
}

/// Why a run failed: its error message, else its exit status
fn failure(out: &std::process::Output) -> String {
    let stderr = String::from_utf8_lossy(&out.stderr);
    let message = stderr.trim();
    if message.is_empty() {
        return out.status.to_string();
    }
    message
        .strip_prefix("berc: error: ")
        .unwrap_or(message)
        .to_owned()
}

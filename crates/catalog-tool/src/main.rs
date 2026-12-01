mod cli_kinds;
mod cli_overlay;

use std::path::PathBuf;
use std::process::ExitCode;

use catalog_tool::{
    ReportMode, classes, coverage, endpoints, iam_policy, manifest, package, parent, plans, smithy,
};

const USAGE: &str = "usage:\n  catalog-tool parent-candidates [--root <dir>] [--write | --check]\n  catalog-tool package --destination <zip path> [--root <dir>]\n  catalog-tool manifest [--root <dir>] [--check | --write]\n  catalog-tool models <report|fields|compile|endpoints> [--source <dir>] [--root <dir>] [--check | --write]\n  catalog-tool classes [--source <dir>] [--root <dir>] [--check | --write]\n  catalog-tool plans [--source <dir>] [--root <dir>] [--check | --write]\n  catalog-tool overlay [--source <dir>] [--root <dir>] [--check | --write]\n  catalog-tool overlays generate [--service <name>]... [--source <dir>] [--root <dir>] [--check | --write]\n  catalog-tool kinds generate [--source <dir>] [--root <dir>] [--check | --write]\n  catalog-tool relations remap [--source <dir>] [--root <dir>] [--check | --write]\n  catalog-tool iam-policy --partition <aws-partition> --account <12-digit-account> [--root <dir>] [--check | --write]\n  catalog-tool iam-reference --date YYYY-MM-DD [--root <dir>]\n  catalog-tool coverage [--root <dir>] [--check | --write]\n  catalog-tool availability --date YYYY-MM-DD [--profile <name>] [--source <dir>] [--root <dir>] [--check | --write]";

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: Vec<String>) -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = arguments.iter();
    match arguments.next().map(String::as_str) {
        Some("parent-candidates") => parent_arguments(&mut arguments),
        Some("package") => package_arguments(&mut arguments),
        Some("manifest") => manifest_arguments(&mut arguments),
        Some("models") => models_arguments(&mut arguments),
        Some("classes") => classes_arguments(&mut arguments),
        Some("plans") => plans_arguments(&mut arguments),
        Some("overlay") => cli_overlay::overlay(&mut arguments),
        Some("overlays") => cli_overlay::overlays(&mut arguments),
        Some("kinds") => cli_kinds::kinds(&mut arguments),
        Some("relations") => relations_arguments(&mut arguments),
        Some("iam-policy") => iam_policy_arguments(&mut arguments),
        Some("iam-reference") => iam_reference_arguments(&mut arguments),
        Some("availability") => availability_arguments(&mut arguments),
        Some("coverage") => coverage_arguments(&mut arguments),
        _ => Err(USAGE.into()),
    }
}

fn iam_policy_arguments(
    arguments: &mut std::slice::Iter<'_, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut root = default_root();
    let mut mode = ReportMode::Print;
    let mut partition = None;
    let mut account = None;
    while let Some(flag) = arguments.next() {
        match flag.as_str() {
            "--root" => root = PathBuf::from(next_value(arguments, "--root")?),
            "--partition" => {
                partition =
                    Some(next_value(arguments, "--partition")?.parse::<iam_policy::Partition>()?)
            }
            "--account" => {
                account =
                    Some(next_value(arguments, "--account")?.parse::<iam_policy::AccountId>()?)
            }
            "--write" => mode = ReportMode::Write,
            "--check" => mode = ReportMode::Check,
            other => return Err(format!("unexpected {other}; {USAGE}").into()),
        }
    }
    let partition = partition.ok_or("--partition is required")?;
    let account = account.ok_or("--account is required")?;
    iam_policy::run_scoped(&root, mode, partition, &account)?;
    Ok(())
}

fn iam_reference_arguments(
    arguments: &mut std::slice::Iter<'_, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut root = default_root();
    let mut date = None;
    while let Some(flag) = arguments.next() {
        match flag.as_str() {
            "--root" => root = PathBuf::from(next_value(arguments, "--root")?),
            "--date" => date = Some(next_value(arguments, "--date")?),
            other => {
                return Err(format!(
                    "unexpected {other}; iam-reference --date YYYY-MM-DD [--root <dir>]"
                )
                .into());
            }
        }
    }
    Ok(iam_policy::refresh(
        &root,
        date.ok_or("iam-reference requires --date YYYY-MM-DD")?,
    )?)
}

fn parent_arguments(
    arguments: &mut std::slice::Iter<'_, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut root = default_root();
    let mut write = false;
    let mut check = false;
    while let Some(flag) = arguments.next() {
        match flag.as_str() {
            "--root" => root = PathBuf::from(next_value(arguments, "--root")?),
            "--write" => write = true,
            "--check" => check = true,
            other => return Err(format!("unexpected {other}; {USAGE}").into()),
        }
    }
    parent::run(&root, write, check)
}

fn package_arguments(
    arguments: &mut std::slice::Iter<'_, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut root = default_root();
    let mut destination = None;
    while let Some(flag) = arguments.next() {
        match flag.as_str() {
            "--root" => root = PathBuf::from(next_value(arguments, "--root")?),
            "--destination" | "--output" => {
                destination = Some(PathBuf::from(next_value(arguments, "--destination")?));
            }
            other => return Err(format!("unexpected {other}; {USAGE}").into()),
        }
    }
    let destination = destination.ok_or_else(|| format!("--destination is required; {USAGE}"))?;
    package::run(&root, &destination)
}

fn manifest_arguments(
    arguments: &mut std::slice::Iter<'_, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut root = default_root();
    let mut mode = ReportMode::Print;
    while let Some(flag) = arguments.next() {
        match flag.as_str() {
            "--root" => root = PathBuf::from(next_value(arguments, "--root")?),
            "--write" => mode = ReportMode::Write,
            "--check" => mode = ReportMode::Check,
            other => return Err(format!("unexpected {other}; {USAGE}").into()),
        }
    }
    Ok(manifest::run(&root, mode)?)
}

fn coverage_arguments(
    arguments: &mut std::slice::Iter<'_, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut root = default_root();
    let mut mode = ReportMode::Print;
    while let Some(flag) = arguments.next() {
        match flag.as_str() {
            "--root" => root = PathBuf::from(next_value(arguments, "--root")?),
            "--write" => mode = ReportMode::Write,
            "--check" => mode = ReportMode::Check,
            other => return Err(format!("unexpected {other}; {USAGE}").into()),
        }
    }
    Ok(coverage::run(&root, mode)?)
}

fn availability_arguments(
    arguments: &mut std::slice::Iter<'_, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut options = AvailabilityOptions::default();
    arguments
        .try_for_each(|argument| parse_availability_argument(&mut options, argument.as_str()))?;
    if options.pending.is_some() {
        return Err(format!("availability flag requires a value; {USAGE}").into());
    }
    let root = options.root.map_or_else(default_root, PathBuf::from);
    let source = options
        .source
        .map_or_else(|| root.join(".local/aws-models"), PathBuf::from);
    let snapshot_date = options
        .date
        .ok_or_else(|| format!("availability requires --date; {USAGE}"))?;
    let mode = match options.mode {
        Some(mode) => mode,
        None => ReportMode::Print,
    };
    Ok(catalog_tool::availability::run(
        &root,
        &source,
        snapshot_date,
        options.profile,
        mode,
    )?)
}

#[derive(Default)]
struct AvailabilityOptions<'a> {
    root: Option<&'a str>,
    source: Option<&'a str>,
    date: Option<&'a str>,
    profile: Option<&'a str>,
    mode: Option<ReportMode>,
    pending: Option<PendingAvailabilityFlag>,
}

#[derive(Clone, Copy)]
enum PendingAvailabilityFlag {
    Root,
    Source,
    Date,
    Profile,
}

fn parse_availability_argument<'a>(
    options: &mut AvailabilityOptions<'a>,
    argument: &'a str,
) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(flag) = options.pending.take() {
        if argument.starts_with("--") {
            return Err(format!("availability flag requires a value; {USAGE}").into());
        }
        match flag {
            PendingAvailabilityFlag::Root => options.root = Some(argument),
            PendingAvailabilityFlag::Source => options.source = Some(argument),
            PendingAvailabilityFlag::Date => options.date = Some(argument),
            PendingAvailabilityFlag::Profile => options.profile = Some(argument),
        }
        return Ok(());
    }
    match argument {
        "--root" if options.root.is_none() => {
            options.pending = Some(PendingAvailabilityFlag::Root);
        }
        "--source" if options.source.is_none() => {
            options.pending = Some(PendingAvailabilityFlag::Source);
        }
        "--date" if options.date.is_none() => {
            options.pending = Some(PendingAvailabilityFlag::Date);
        }
        "--profile" if options.profile.is_none() => {
            options.pending = Some(PendingAvailabilityFlag::Profile);
        }
        "--write" if options.mode.is_none() => options.mode = Some(ReportMode::Write),
        "--check" if options.mode.is_none() => options.mode = Some(ReportMode::Check),
        other => return Err(format!("unexpected or repeated {other}; {USAGE}").into()),
    }
    Ok(())
}

fn default_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn models_arguments(
    arguments: &mut std::slice::Iter<'_, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let subcommand = arguments
        .next()
        .map(String::as_str)
        .ok_or_else(|| format!("expected 'report' subcommand; {USAGE}"))?;
    let inputs = report_inputs(arguments)?;
    run_models(
        subcommand,
        &inputs.root,
        &inputs.source,
        inputs.mode,
        inputs.pending_report,
    )
}

fn classes_arguments(
    arguments: &mut std::slice::Iter<'_, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let inputs = report_inputs(arguments)?;
    Ok(classes::run(&inputs.root, &inputs.source, inputs.mode)?)
}

fn plans_arguments(
    arguments: &mut std::slice::Iter<'_, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let inputs = report_inputs(arguments)?;
    Ok(plans::run(&inputs.root, &inputs.source, inputs.mode)?)
}

fn relations_arguments(
    arguments: &mut std::slice::Iter<'_, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    if arguments.next().map(String::as_str) != Some("remap") {
        return Err(format!("expected 'remap' subcommand; {USAGE}").into());
    }
    let inputs = report_inputs(arguments)?;
    Ok(catalog_tool::relations::run(
        &inputs.root,
        &inputs.source,
        inputs.mode,
    )?)
}

struct ReportInputs {
    root: PathBuf,
    source: PathBuf,
    mode: ReportMode,
    pending_report: Option<String>,
}

fn report_inputs(
    arguments: &mut std::slice::Iter<'_, String>,
) -> Result<ReportInputs, Box<dyn std::error::Error>> {
    let flags = parse_models_flags(arguments)?;
    let root = flags.root.map_or_else(default_root, PathBuf::from);
    let source = flags
        .source
        .map_or_else(|| root.join(".local/aws-models"), PathBuf::from);
    let mode = match flags.mode {
        Some(mode) => mode,
        None => ReportMode::Print,
    };
    let pending_report = flags.pending_report.map(ToOwned::to_owned);
    Ok(ReportInputs {
        root,
        source,
        mode,
        pending_report,
    })
}

fn run_models(
    command: &str,
    root: &std::path::Path,
    source: &std::path::Path,
    mode: ReportMode,
    pending_report: Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    match command {
        "report" => Ok(smithy::run(root, source, mode)?),
        "fields" => Ok(smithy::fields(root, source, mode)?),
        "endpoints" => Ok(endpoints::run(root, source, mode)?),
        "compile" => Ok(smithy::compile(root, source, mode, pending_report)?),
        other => Err(format!("unexpected '{other}'; {USAGE}").into()),
    }
}

#[derive(Default)]
struct ModelsFlags<'a> {
    root: Option<&'a str>,
    source: Option<&'a str>,
    mode: Option<ReportMode>,
    awaiting: Option<&'a str>,
    pending_report: Option<&'a str>,
}

fn parse_models_flags<'a>(
    arguments: &mut std::slice::Iter<'a, String>,
) -> Result<ModelsFlags<'a>, Box<dyn std::error::Error>> {
    let flags = arguments.try_fold(ModelsFlags::default(), |flags, arg| {
        parse_models_flag(flags, arg)
    })?;
    if let Some(flag) = flags.awaiting {
        return Err(format!("{flag} requires a value; {USAGE}").into());
    }
    Ok(flags)
}

fn parse_models_flag<'a>(
    mut flags: ModelsFlags<'a>,
    value: &'a str,
) -> Result<ModelsFlags<'a>, Box<dyn std::error::Error>> {
    if let Some(flag) = flags.awaiting.take() {
        if value.starts_with("--") {
            return Err(format!("{flag} requires a value; {USAGE}").into());
        }
        match flag {
            "--root" => flags.root = Some(value),
            "--pending-report" => flags.pending_report = Some(value),
            _ => flags.source = Some(value),
        }
    } else {
        apply_models_flag(&mut flags, value)?;
    }
    Ok(flags)
}

fn apply_models_flag(
    flags: &mut ModelsFlags<'_>,
    value: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    match value {
        "--root" if flags.root.is_none() => flags.awaiting = Some("--root"),
        "--source" if flags.source.is_none() => flags.awaiting = Some("--source"),
        "--pending-report" if flags.pending_report.is_none() => {
            flags.awaiting = Some("--pending-report");
        }
        "--check" | "--write" if flags.mode.is_none() => {
            flags.mode = Some(if value == "--check" {
                ReportMode::Check
            } else {
                ReportMode::Write
            });
        }
        "--root" | "--source" | "--check" | "--write" => {
            return Err(format!("repeated or conflicting flag {value}; {USAGE}").into());
        }
        _ => return Err(format!("unexpected '{value}'; {USAGE}").into()),
    }
    Ok(())
}

fn next_value<'a>(
    arguments: &mut std::slice::Iter<'a, String>,
    flag: &str,
) -> Result<&'a str, Box<dyn std::error::Error>> {
    arguments
        .next()
        .map(String::as_str)
        .ok_or_else(|| format!("{flag} requires a value; {USAGE}").into())
}

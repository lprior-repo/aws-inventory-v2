use std::path::PathBuf;

use inventory_harness::HarnessError;
#[cfg(unix)]
use inventory_harness::install;

use super::{Command, cli_command::USAGE, workspace_root};

pub(super) type SeedDraftOptions = (String, PathBuf, Option<PathBuf>);

pub(super) fn parse_seed_draft(arguments: &[String]) -> Result<SeedDraftOptions, HarnessError> {
    let options = options(arguments, &["--service", "--catalog", "--output"])?;
    let service = options
        .text("--service")
        .filter(|value| !value.is_empty())
        .ok_or_else(|| HarnessError::invalid("seed draft requires --service <name>"))?;
    let catalog = options.get_or("--catalog", || {
        workspace_root().join("catalog/aws-api.catalog")
    });
    Ok((service, catalog, options.get("--output")))
}

pub(super) fn parse(arguments: &[String]) -> Result<Command, HarnessError> {
    #[cfg(unix)]
    {
        parse_unix(arguments)
    }
    #[cfg(not(unix))]
    {
        parse_windows(arguments)
    }
}

#[cfg(unix)]
fn parse_unix(arguments: &[String]) -> Result<Command, HarnessError> {
    match arguments.first().map(String::as_str) {
        Some("head-to-head") => {
            inventory_harness::head_to_head::Args::parse(arguments_from(arguments, 1))
                .map(Command::HeadToHead)
        }
        Some("install") => parse_install(arguments_from(arguments, 1)),
        Some("install-graph") => parse_install_graph(arguments_from(arguments, 1)),
        Some("catalog") if arguments.get(1).map(String::as_str) == Some("bootstrap") => {
            let options = options(arguments_from(arguments, 2), &["--root"])?;
            Ok(Command::CatalogBootstrap {
                root: options.get_or("--root", workspace_root),
            })
        }
        Some("catalog") if arguments.get(1).map(String::as_str) == Some("universal") => {
            parse_universal(arguments_from(arguments, 2))
        }
        Some("seed") if arguments.get(1).map(String::as_str) == Some("s3") => {
            parse_seed_s3(arguments_from(arguments, 2))
        }
        Some("seed") if arguments.get(1).map(String::as_str) == Some("cloud-control") => {
            parse_seed_cloud_control(arguments_from(arguments, 2))
        }
        _ => Err(HarnessError::invalid(USAGE)),
    }
}

#[cfg(not(unix))]
fn parse_windows(arguments: &[String]) -> Result<Command, HarnessError> {
    match arguments.first().map(String::as_str) {
        Some("install") => Err(HarnessError::invalid("install command requires Unix")),
        Some("install-graph") => Err(HarnessError::invalid("install-graph command requires Unix")),
        Some("catalog") if arguments.get(1).map(String::as_str) == Some("bootstrap") => {
            let options = options(arguments_from(arguments, 2), &["--root"])?;
            Ok(Command::CatalogBootstrap {
                root: options.get_or("--root", workspace_root),
            })
        }
        Some("catalog") if arguments.get(1).map(String::as_str) == Some("universal") => {
            parse_universal(arguments_from(arguments, 2))
        }
        Some("seed") if arguments.get(1).map(String::as_str) == Some("s3") => {
            parse_seed_s3(arguments_from(arguments, 2))
        }
        Some("seed") if arguments.get(1).map(String::as_str) == Some("cloud-control") => {
            parse_seed_cloud_control(arguments_from(arguments, 2))
        }
        _ => Err(HarnessError::invalid(USAGE)),
    }
}

#[cfg(unix)]
fn parse_install(arguments: &[String]) -> Result<Command, HarnessError> {
    let destination = arguments
        .first()
        .filter(|value| !value.starts_with("--"))
        .map(PathBuf::from)
        .ok_or_else(|| HarnessError::invalid(USAGE))?;
    let options = options(arguments_from(arguments, 1), &["--root"])?;
    Ok(Command::Install {
        destination,
        root: options.get_or("--root", workspace_root),
    })
}

#[cfg(unix)]
fn parse_install_graph(arguments: &[String]) -> Result<Command, HarnessError> {
    let destination = arguments
        .first()
        .filter(|value| !value.starts_with("--"))
        .map(PathBuf::from)
        .ok_or_else(|| HarnessError::invalid(USAGE))?;
    let jobs = match arguments.get(1..) {
        Some([flag, value]) if flag == "--jobs" => value
            .parse::<usize>()
            .ok()
            .filter(|jobs| install::graph::valid_jobs(*jobs))
            .ok_or_else(|| HarnessError::invalid("build jobs must be 1..8"))?,
        None | Some([]) => install::graph::DEFAULT_JOBS,
        _ => return Err(HarnessError::invalid(USAGE)),
    };
    Ok(Command::InstallGraph { destination, jobs })
}

fn parse_universal(arguments: &[String]) -> Result<Command, HarnessError> {
    let mut root = None;
    let mut check = false;
    let mut remaining = arguments.iter();
    while let Some(flag) = remaining.next() {
        match flag.as_str() {
            "--check" => check = true,
            "--root" => {
                let value = remaining.next().ok_or_else(|| {
                    HarnessError::invalid(format!("--root requires a value; {USAGE}"))
                })?;
                root = Some(PathBuf::from(value));
            }
            other => {
                return Err(HarnessError::invalid(format!(
                    "unexpected {other}; {USAGE}"
                )));
            }
        }
    }
    Ok(Command::CatalogUniversal {
        root: match root {
            Some(path) => path,
            None => workspace_root(),
        },
        check,
    })
}

fn parse_seed_s3(arguments: &[String]) -> Result<Command, HarnessError> {
    let options = options(arguments, &["--bucket"])?;
    let bucket = options
        .text("--bucket")
        .filter(|name| !name.is_empty())
        .ok_or_else(|| HarnessError::invalid(USAGE))?;
    Ok(Command::SeedS3 { bucket })
}

fn parse_seed_cloud_control(arguments: &[String]) -> Result<Command, HarnessError> {
    let options = options(arguments, &["--prefix", "--count"])?;
    let prefix = options
        .text("--prefix")
        .filter(|value| !value.is_empty())
        .ok_or_else(|| HarnessError::invalid(USAGE))?;
    let count = options
        .text("--count")
        .and_then(|value| value.parse::<usize>().ok())
        .ok_or_else(|| HarnessError::invalid(USAGE))?;
    Ok(Command::SeedCloudControl { prefix, count })
}

const VERIFY_CLOUD_CONTROL_FLAGS: &[&str] = &[
    "--database",
    "--endpoint",
    "--ca-bundle",
    "--region",
    "--account",
    "--report",
    "--root",
    "--universal",
    "--differences",
    "--seeds",
    "--oracle",
];

pub(super) fn parse_verify_cloud_control(
    arguments: &[String],
) -> Result<inventory_harness::verify::cloud_control::Args, HarnessError> {
    let options = options(arguments, VERIFY_CLOUD_CONTROL_FLAGS)?;
    let root = options.get_or("--root", workspace_root);
    let required = |name| {
        options
            .text(name)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| HarnessError::invalid(format!("verify cloud-control requires {name}")))
    };
    Ok(inventory_harness::verify::cloud_control::Args {
        database: required("--database")?,
        endpoint: required("--endpoint")?,
        ca_bundle: options.value("--ca-bundle")?,
        region: required("--region")?,
        account: options.text("--account"),
        report: options.value("--report")?,
        catalog: root.join("catalog/aws-api.catalog"),
        universal: options.get_or("--universal", || {
            root.join("catalog/cloudcontrol-universal.json")
        }),
        differences: options.get_or("--differences", || {
            root.join("catalog/cloudcontrol-differences.tsv")
        }),
        seeds: options.get_or("--seeds", || root.join("crates/harness/seeds")),
        oracle: options.get("--oracle"),
    })
}

struct Options {
    pairs: Vec<(String, String)>,
}

impl Options {
    fn get(&self, flag: &str) -> Option<PathBuf> {
        self.lookup(flag).map(PathBuf::from)
    }

    fn get_or(&self, flag: &str, fallback: impl FnOnce() -> PathBuf) -> PathBuf {
        match self.get(flag) {
            Some(path) => path,
            None => fallback(),
        }
    }

    fn text(&self, flag: &str) -> Option<String> {
        self.lookup(flag).map(str::to_owned)
    }

    fn lookup(&self, flag: &str) -> Option<&str> {
        self.pairs
            .iter()
            .find(|(name, _)| name == flag)
            .map(|(_, value)| value.as_str())
    }

    fn value(&self, flag: &str) -> Result<PathBuf, HarnessError> {
        self.get(flag).ok_or_else(|| HarnessError::invalid(USAGE))
    }
}

fn arguments_from(arguments: &[String], start: usize) -> &[String] {
    match arguments.get(start..) {
        Some(remaining) => remaining,
        None => &[],
    }
}

fn options(arguments: &[String], allowed: &[&str]) -> Result<Options, HarnessError> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    let mut remaining = arguments.iter();
    while let Some(flag) = remaining.next() {
        let repeated = pairs.iter().any(|(name, _)| name == flag);
        if repeated || !allowed.contains(&flag.as_str()) {
            return Err(HarnessError::invalid(format!("unexpected {flag}; {USAGE}")));
        }
        let value = remaining
            .next()
            .ok_or_else(|| HarnessError::invalid(format!("{flag} requires a value")))?;
        pairs.push((flag.clone(), value.clone()));
    }
    Ok(Options { pairs })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn given_verify_parser_flags_when_usage_is_read_then_all_flags_are_documented()
    -> Result<(), Box<dyn std::error::Error>> {
        let line = USAGE
            .lines()
            .find(|line| line.contains("inventory-harness verify cloud-control "))
            .ok_or("missing Cloud Control usage")?;
        let documented: BTreeSet<_> = line
            .split_whitespace()
            .map(|word| word.trim_matches(['[', ']']))
            .filter(|word| word.starts_with("--"))
            .collect();
        let accepted: BTreeSet<_> = VERIFY_CLOUD_CONTROL_FLAGS.iter().copied().collect();
        assert_eq!(documented, accepted);
        Ok(())
    }
}

#[cfg(test)]
mod seed_draft_tests {
    use super::*;

    #[test]
    fn given_draft_options_when_parsed_then_service_catalog_and_output_are_preserved()
    -> Result<(), Box<dyn std::error::Error>> {
        let arguments = [
            "--service",
            "sns",
            "--catalog",
            "/tmp/model.catalog",
            "--output",
            "/tmp/sns.toml",
        ]
        .map(String::from);
        let (service, catalog, output) = parse_seed_draft(&arguments)?;
        assert_eq!(service, "sns");
        assert_eq!(catalog, PathBuf::from("/tmp/model.catalog"));
        assert_eq!(output, Some(PathBuf::from("/tmp/sns.toml")));
        let (parsed_service, parsed_catalog, parsed_output) =
            parse_seed_draft(&["--service".into(), "ec2".into()])?;
        assert_eq!(parsed_service, "ec2");
        assert_eq!(
            parsed_catalog,
            workspace_root().join("catalog/aws-api.catalog")
        );
        assert_eq!(parsed_output, None);
        let error = parse_seed_draft(&[]).err().ok_or("expected an error")?;
        assert_eq!(error.to_string(), "seed draft requires --service <name>");
        Ok(())
    }

    #[test]
    fn given_empty_service_or_unknown_flag_when_parsed_then_exact_errors_are_returned()
    -> Result<(), Box<dyn std::error::Error>> {
        let error = parse_seed_draft(&["--service".into(), String::new()])
            .err()
            .ok_or("expected an error")?;
        assert_eq!(error.to_string(), "seed draft requires --service <name>");
        let parsed_error = parse_seed_draft(&["--unknown".into(), "value".into()])
            .err()
            .ok_or("expected an error")?;
        assert_eq!(
            parsed_error.to_string(),
            format!("unexpected --unknown; {USAGE}")
        );
        Ok(())
    }
}

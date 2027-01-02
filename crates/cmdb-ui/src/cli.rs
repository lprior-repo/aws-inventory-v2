use crate::worker::{PortableConfig, WorkerConfig, parse_lod_config};
use std::{path::PathBuf, sync::OnceLock};

pub const USAGE: &str = "\
usage: cmdb-ui [--database URL | --database-env NAME | --snapshot PATH --catalog PATH] [--frame-harness SECONDS] [--graph-url URL --graph-name NAME] [--linux-backend=BACKEND]

Options:
  --database URL           PostgreSQL URL: postgres:// or postgresql://
  --database-env NAME      Read the PostgreSQL URL from an environment variable
  --snapshot PATH          Offline native v2 records export; requires --catalog
  --catalog PATH           Reviewed AWS catalog matching the portable snapshot
  --frame-harness SECONDS  Scripted frame capture (1..600 seconds); reports and exits
  --graph-url URL          FalkorDB endpoint; use with --graph-name
  --graph-name NAME        FalkorDB graph name; use with --graph-url
  --linux-backend=BACKEND  Force the Linux display backend (value must follow '=')
  --hot                    Makepad hot reload (development)
  --stdin-loop             Makepad hosted-child mode (started by a Makepad host)
  -h, --help               Print this usage and exit

Environment:
  CMDB_UI_RECORDS deployed-only (default), checks (diagnostics), or all (raw inventory)
  CMDB_UI_START_VIEW overview, inventory, estate, or estate-12k (sample requires all)
  CMDB_UI_LOD DEPTH:NODES:EDGES  Override graph neighbourhood depth (1..3), node cap, and edge cap at startup
";

const DATABASE_URL_REQUIRED: &str =
    "--database requires a PostgreSQL URL (postgres:// or postgresql://)";

#[derive(Debug, PartialEq)]
pub enum Command {
    Help,
    Run(WorkerConfig),
}

static STARTUP: OnceLock<WorkerConfig> = OnceLock::new();

pub fn from_process_args() -> Result<Command, String> {
    let arguments: Vec<String> = std::env::args().skip(1).take(65).collect();
    let lod = std::env::var("CMDB_UI_LOD").ok();
    with_lod(parse(&arguments)?, lod.as_deref())
}

pub fn with_lod(command: Command, lod: Option<&str>) -> Result<Command, String> {
    match (command, lod) {
        (Command::Run(config), Some(value)) => Ok(Command::Run(WorkerConfig {
            graph_limits: parse_lod_config(value).map_err(|error| error.to_string())?,
            ..config
        })),
        (matched_command, _) => Ok(matched_command),
    }
}

pub fn set_startup_config(config: WorkerConfig) {
    STARTUP.get_or_init(|| config);
}

pub fn startup_config() -> WorkerConfig {
    match STARTUP.get() {
        Some(config) => config.clone(),
        None => WorkerConfig::default(),
    }
}

pub fn parse(arguments: &[String]) -> Result<Command, String> {
    parse_with_env(arguments, |name| std::env::var(name).ok())
}

fn parse_with_env(
    arguments: &[String],
    read_env: impl Fn(&str) -> Option<String>,
) -> Result<Command, String> {
    if arguments
        .iter()
        .any(|argument| argument == "-h" || argument == "--help")
    {
        return Ok(Command::Help);
    }
    let mut config = WorkerConfig::default();
    parse_arguments(arguments, &mut config, read_env)?;
    if config.portable.is_some() && (config.graph_url.is_some() || config.graph_name.is_some()) {
        return Err("portable snapshots do not use --graph-url or --graph-name".to_owned());
    }
    if config.frame_harness.is_some() && config.database.is_none() {
        return Err("--frame-harness requires --database or --database-env".to_owned());
    }
    Ok(Command::Run(config))
}

fn parse_arguments(
    arguments: &[String],
    config: &mut WorkerConfig,
    read_env: impl Fn(&str) -> Option<String>,
) -> Result<(), String> {
    if arguments.len() > 64 {
        return Err("at most 64 command-line arguments are accepted".to_owned());
    }
    let mut arguments_iter = arguments.iter();
    let mut snapshot = None;
    let mut catalog = None;
    for _ in 0..64 {
        let Some(flag) = arguments_iter.next() else {
            break;
        };
        let mut value = || {
            arguments_iter
                .next()
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        match flag.as_str() {
            "--hot" | "--stdin-loop" => {}
            matched_flag if matched_flag.starts_with("--linux-backend=") => {}
            "--database" => {
                check_database_target(config).map_err(|error| error.to_string())?;
                config.database = Some(database_url(value()?).map_err(|error| error.to_string())?);
            }
            "--database-env" => {
                check_database_target(config).map_err(|error| error.to_string())?;
                config.database = Some(
                    database_env_target(value()?, &read_env).map_err(|error| error.to_string())?,
                );
            }
            "--snapshot" => {
                set_once(&mut snapshot, "specify only one --snapshot", || {
                    value().map(PathBuf::from)
                })?;
            }
            "--catalog" => {
                set_once(&mut catalog, "specify only one --catalog", || {
                    value().map(PathBuf::from)
                })?;
            }
            "--graph-url" => config.graph_url = Some(value()?.to_owned()),
            "--graph-name" => config.graph_name = Some(value()?.to_owned()),
            "--frame-harness" => {
                config.frame_harness = Some(crate::frame_harness::FrameConfig::parse(value()?)?);
            }
            _ => return Err(unknown_argument(flag)),
        }
    }
    match (snapshot, catalog) {
        (Some(input), Some(present_catalog)) => {
            if config.database.is_some() {
                return Err("specify only one inventory source".to_owned());
            }
            config.portable = Some(PortableConfig {
                input,
                catalog: present_catalog,
            });
        }
        (None, None) => {}
        _ => return Err("--snapshot and --catalog must be specified together".to_owned()),
    }
    Ok(())
}

fn database_env_target(
    name: &str,
    read_env: &impl Fn(&str) -> Option<String>,
) -> Result<String, DatabaseError> {
    let target = read_env(name).ok_or(DatabaseError::EnvUnreadable)?;
    if !inventory_read::model::is_postgres_url(&target) {
        return Err(DatabaseError::EnvNotPostgres);
    }
    Ok(target)
}

enum DatabaseError {
    DuplicateTarget,
    InvalidUrl,
    EnvUnreadable,
    EnvNotPostgres,
}

impl std::fmt::Display for DatabaseError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::DuplicateTarget => {
                "specify only one database target with --database or --database-env"
            }
            Self::InvalidUrl => DATABASE_URL_REQUIRED,
            Self::EnvUnreadable => "--database-env requires a readable environment variable",
            Self::EnvNotPostgres => {
                "--database-env requires a PostgreSQL URL in the environment variable"
            }
        })
    }
}

fn set_once<E: From<&'static str>>(
    slot: &mut Option<PathBuf>,
    duplicate: &'static str,
    value: impl FnOnce() -> Result<PathBuf, E>,
) -> Result<(), E> {
    if slot.is_some() {
        return Err(E::from(duplicate));
    }
    *slot = Some(value()?);
    Ok(())
}

fn check_database_target(config: &WorkerConfig) -> Result<(), DatabaseError> {
    if config.database.is_some() {
        return Err(DatabaseError::DuplicateTarget);
    }
    Ok(())
}

fn database_url(value: &str) -> Result<String, DatabaseError> {
    if inventory_read::model::is_postgres_url(value) {
        Ok(value.to_owned())
    } else {
        Err(DatabaseError::InvalidUrl)
    }
}

fn unknown_argument(flag: &str) -> String {
    let contains_postgres_url = flag.match_indices("://").any(|(scheme_end, _)| {
        [8, 10].into_iter().any(|scheme_len| {
            scheme_end
                .checked_sub(scheme_len)
                .and_then(|start| flag.get(start..))
                .is_some_and(inventory_read::model::is_postgres_url)
        })
    });
    if contains_postgres_url {
        "unknown argument [PostgreSQL URL redacted]".to_owned()
    } else {
        format!("unknown argument {flag}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn given_help_flag_when_parsed_then_help_wins_anywhere() {
        assert_eq!(parse(&args(&["--help"])), Ok(Command::Help));
        assert_eq!(parse(&args(&["-h"])), Ok(Command::Help));
        assert_eq!(
            parse(&args(&[
                "--database",
                "postgres://localhost/inventory",
                "--help"
            ])),
            Ok(Command::Help)
        );
    }

    #[test]
    fn given_no_arguments_when_parsed_then_run_with_default_config() {
        assert_eq!(parse(&[]), Ok(Command::Run(WorkerConfig::default())));
    }

    #[test]
    fn given_connection_flags_when_parsed_then_config_carries_them() {
        let command = parse(&args(&[
            "--database",
            "postgres://localhost/inventory",
            "--graph-url",
            "redis://127.0.0.1:6379",
            "--graph-name",
            "cmdb",
            "--hot",
            "--stdin-loop",
        ]));
        assert_eq!(
            command,
            Ok(Command::Run(WorkerConfig {
                database: Some("postgres://localhost/inventory".to_owned()),
                graph_url: Some("redis://127.0.0.1:6379".to_owned()),
                graph_name: Some("cmdb".to_owned()),
                ..WorkerConfig::default()
            }))
        );
    }

    #[test]
    fn database_environment_target_uses_the_named_value_and_redacts_invalid_values() {
        let arguments = args(&[
            "--database-env",
            "INVENTORY_DATABASE_URL",
            "--frame-harness",
            "1",
        ]);
        let url = "postgres://reader:secret@localhost/inventory";
        let command = parse_with_env(&arguments, |name| {
            assert_eq!(name, "INVENTORY_DATABASE_URL");
            Some(url.to_owned())
        });
        assert!(
            matches!(command, Ok(Command::Run(config)) if config.database.as_deref() == Some(url))
        );
        assert_eq!(
            parse_with_env(&arguments, |_| Some("secret".to_owned())),
            Err("--database-env requires a PostgreSQL URL in the environment variable".to_owned())
        );
        assert_eq!(
            parse_with_env(&arguments, |_| None),
            Err("--database-env requires a readable environment variable".to_owned())
        );
    }

    #[test]
    fn database_target_rejects_conflicting_flags_in_either_order() {
        let direct = ["--database", "postgres://localhost/inventory"];
        let environment = ["--database-env", "INVENTORY_DATABASE_URL"];
        for values in [[direct, environment], [environment, direct]] {
            let arguments = args(&values.concat());
            assert_eq!(
                parse_with_env(&arguments, |_| Some(direct[1].to_owned())),
                Err(
                    "specify only one database target with --database or --database-env".to_owned()
                )
            );
        }
    }

    #[test]
    fn portable_snapshot_requires_catalog_and_excludes_network_sources() {
        let command = parse(&args(&[
            "--snapshot",
            "estate.cborseq",
            "--catalog",
            "aws.catalog",
        ]));
        assert_eq!(
            command,
            Ok(Command::Run(WorkerConfig {
                portable: Some(PortableConfig {
                    input: PathBuf::from("estate.cborseq"),
                    catalog: PathBuf::from("aws.catalog"),
                }),
                ..WorkerConfig::default()
            }))
        );
        assert_eq!(
            parse(&args(&["--snapshot", "estate.cborseq"])),
            Err("--snapshot and --catalog must be specified together".to_owned())
        );
        assert_eq!(
            parse(&args(&[
                "--database",
                "postgres://localhost/inventory",
                "--snapshot",
                "estate.cborseq",
                "--catalog",
                "aws.catalog",
            ])),
            Err("specify only one inventory source".to_owned())
        );
        for flag in ["--graph-url", "--graph-name"] {
            assert_eq!(
                parse(&args(&[
                    "--snapshot",
                    "estate.cborseq",
                    "--catalog",
                    "aws.catalog",
                    flag,
                    "offline-must-not-connect",
                ])),
                Err("portable snapshots do not use --graph-url or --graph-name".to_owned())
            );
        }
    }

    #[test]
    fn given_linux_backend_equals_value_when_parsed_then_passed_through() {
        assert_eq!(
            parse(&args(&[
                "--linux-backend=x11",
                "--database",
                "postgres://localhost/inventory",
            ])),
            Ok(Command::Run(WorkerConfig {
                database: Some("postgres://localhost/inventory".to_owned()),
                ..WorkerConfig::default()
            }))
        );
    }

    #[test]
    fn given_space_separated_linux_backend_when_parsed_then_unknown_argument() {
        assert_eq!(
            parse(&args(&["--linux-backend", "x11"])),
            Err("unknown argument --linux-backend".to_owned())
        );
    }

    #[test]
    fn given_unknown_flag_when_parsed_then_error_names_it() {
        assert_eq!(
            parse(&args(&["--bogus"])),
            Err("unknown argument --bogus".to_owned())
        );
        assert_eq!(
            parse(&args(&["--bogus", "value"])),
            Err("unknown argument --bogus".to_owned())
        );
    }

    #[test]
    fn given_value_flag_without_value_when_parsed_then_error_names_it() {
        assert_eq!(
            parse(&args(&["--database"])),
            Err("missing value for --database".to_owned())
        );
    }

    #[test]
    fn given_non_postgres_target_when_parsed_then_it_is_rejected_without_echo() {
        for target in [
            "/srv/inventory.db",
            "mysql://reader:secret-password@localhost/inventory",
        ] {
            assert_eq!(
                parse(&args(&["--database", target])).err(),
                Some(DATABASE_URL_REQUIRED.to_owned())
            );
        }
    }

    #[test]
    fn given_usage_when_read_then_every_supported_flag_is_listed() {
        for flag in [
            "--database",
            "--database-env",
            "--snapshot",
            "--catalog",
            "--graph-url",
            "--graph-name",
            "--linux-backend=",
            "--hot",
            "--stdin-loop",
            "--help",
            "-h",
            "CMDB_UI_LOD",
        ] {
            assert!(USAGE.contains(flag), "usage lacks {flag}");
        }
    }
}

#[cfg(test)]
mod lod_tests {
    use super::*;

    #[test]
    fn given_lod_outside_the_allowed_range_when_applied_at_startup_then_the_range_is_named()
    -> Result<(), Box<dyn std::error::Error>> {
        let Err(error) = with_lod(Command::Run(WorkerConfig::default()), Some("4:200:500")) else {
            return Err("an out-of-range depth must be refused at startup".into());
        };
        assert_eq!(error, "CMDB_UI_LOD depth must be between 1 and 3, got: 4");
        Ok(())
    }

    #[test]
    fn given_valid_lod_when_applied_then_limits_replace_defaults()
    -> Result<(), Box<dyn std::error::Error>> {
        let run = Command::Run(WorkerConfig::default());
        let Command::Run(config) = with_lod(run, Some("3:10:20"))? else {
            return Err("valid lod must yield a run command".into());
        };
        assert_eq!(
            (
                config.graph_limits.depth,
                config.graph_limits.nodes,
                config.graph_limits.edges
            ),
            (3, 10, 20)
        );
        Ok(())
    }

    #[test]
    fn given_help_when_lod_is_invalid_then_help_still_wins() {
        assert_eq!(with_lod(Command::Help, Some("bad")), Ok(Command::Help));
    }
}

#[cfg(test)]
mod frame_harness_tests;

#[cfg(test)]
mod postgres_tests {
    use super::*;

    #[test]
    fn postgres_given_url_when_parsing_database_then_target_is_retained_and_debug_is_redacted()
    -> Result<(), String> {
        let target = "postgres://reader:secret-password@localhost/inventory";
        let Command::Run(config) = parse(&["--database".to_owned(), target.to_owned()])? else {
            return Err("expected run command".into());
        };
        assert_eq!(config.database.as_deref(), Some(target));
        assert!(!format!("{config:?}").contains("secret-password"));
        Ok(())
    }

    #[test]
    fn postgres_given_url_in_unknown_argument_when_parsing_then_password_is_not_echoed()
    -> Result<(), String> {
        for flag in [
            "postgres://reader:secret-password@localhost/inventory",
            "--database=postgresql://reader:secret-password@localhost/inventory",
            "POSTGRES://reader:secret-password@localhost/inventory",
            "--database=PoStGrEsQl://reader:secret-password@localhost/inventory",
            "-postgres://reader:secret-password@localhost/inventory",
            "--dbpostgres://reader:secret-password@localhost/inventory",
        ] {
            let error = parse(&[flag.to_owned()])
                .err()
                .ok_or("expected unknown argument")?;
            assert_eq!(error, "unknown argument [PostgreSQL URL redacted]");
        }
        Ok(())
    }
}

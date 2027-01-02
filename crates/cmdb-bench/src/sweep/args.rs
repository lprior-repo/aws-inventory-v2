use crate::error::{BenchResult, text};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Profile {
    Thin,
    Full,
    Proxy,
}
impl Profile {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Thin => "thin",
            Self::Full => "full",
            Self::Proxy => "proxy",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ProxySpec {
    pub latency_ms: u64,
    pub rps: u32,
}
#[derive(Debug)]
pub(crate) struct SweepArgs {
    pub collector: PathBuf,
    pub database_only: bool,
    pub profile: Profile,
    pub performance_gate: bool,
    pub runs: usize,
    pub require_under_ms: Option<std::num::NonZeroU64>,
    pub proxy: Option<ProxySpec>,
    pub out: Option<PathBuf>,
    pub catalog: PathBuf,
    pub work: Option<PathBuf>,
    pub server: String,
    pub volume: String,
    pub build: String,
    pub services: Vec<String>,
    pub idle_timeout_ms: Option<u64>,
    pub pool_idle_per_host: Option<usize>,
}

pub(crate) fn parse_proxy(spec: &str) -> BenchResult<ProxySpec> {
    let pairs = spec
        .split(',')
        .map(|part| part.split_once('=').ok_or("proxy part lacks '='"))
        .collect::<Result<Vec<_>, _>>()?;
    if pairs.len() != 2 {
        return Err("proxy needs exactly latency_ms and rps".into());
    }
    let get = |key| {
        pairs
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| *value)
            .ok_or_else(|| text(format!("proxy key {key} missing")))
    };
    let latency_ms = get("latency_ms")?.parse::<u64>().map_err(text)?;
    let rps = get("rps")?.parse::<u32>().map_err(text)?;
    if latency_ms > 60_000 || rps == 0 || rps > 100_000 {
        return Err("proxy requires latency_ms <= 60000 and rps in 1..=100000".into());
    }
    Ok(ProxySpec { latency_ms, rps })
}

pub(crate) fn parse(args: &mut impl Iterator<Item = String>) -> BenchResult<SweepArgs> {
    let (words, database_only) = split_database_only(args)?;
    let (mut options, services) = options(&words)?;
    let collector = options
        .remove("--collector")
        .ok_or("missing --collector")?
        .into();
    let profile = parse_profile(options.remove("--profile").ok_or("missing --profile")?)?;
    let runs = options
        .remove("--runs")
        .map_or(Ok(3), |text| text.parse::<usize>())
        .map_err(text)?;
    if !(1..=100).contains(&runs) {
        return Err("--runs must be in 1..=100".into());
    }
    let settings = parse_settings(&mut options, profile)?;
    let require_under_ms = options
        .remove("--require-under-ms")
        .map(str::parse::<std::num::NonZeroU64>)
        .transpose()
        .map_err(|_| "--require-under-ms requires a positive millisecond budget")?;
    if database_only && require_under_ms.is_none() {
        return Err("--database-only requires --require-under-ms for a full account sweep".into());
    }
    if require_under_ms.is_some()
        && (profile != Profile::Full || !services.is_empty() || settings.proxy.is_some())
    {
        return Err(
            "--require-under-ms needs a full sweep without service filters or a proxy".into(),
        );
    }
    let performance_gate = match options.remove("--gate") {
        None => false,
        Some("performance")
            if profile == Profile::Full && services.is_empty() && settings.proxy.is_some() =>
        {
            true
        }
        _ => {
            return Err(
                "--gate performance requires --profile full, --proxy and no --service filter"
                    .into(),
            );
        }
    };
    if require_under_ms.is_some() && performance_gate {
        return Err("--require-under-ms and --gate performance cannot be combined".into());
    }
    let out = options.remove("--out").map(PathBuf::from);
    let work = options.remove("--work").map(PathBuf::from);
    let catalog = options.remove("--catalog").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog"),
        PathBuf::from,
    );
    let server = choice(
        options.remove("--server"),
        &["container", "native", "managed"],
    )?;
    let volume = choice(
        options.remove("--volume"),
        &["named", "bind", "native-disk"],
    )?;
    let build = choice(options.remove("--build"), &["release", "debug"])?;
    if !options.is_empty() {
        return Err(format!("unknown options: {options:?}").into());
    }
    Ok(SweepArgs {
        collector,
        database_only,
        profile,
        performance_gate,
        runs,
        require_under_ms,
        proxy: settings.proxy,
        out,
        catalog,
        work,
        server,
        volume,
        build,
        services,
        idle_timeout_ms: settings.idle_timeout_ms,
        pool_idle_per_host: settings.pool_idle_per_host,
    })
}

fn split_database_only(args: impl Iterator<Item = String>) -> BenchResult<(Vec<String>, bool)> {
    let mut words = Vec::new();
    let mut database_only = false;
    for word in args {
        if word == "--database-only" {
            database_only = take_database_only(&words, database_only)?;
        } else {
            words.push(word);
        }
    }
    Ok((words, database_only))
}

fn take_database_only(words: &[String], database_only: bool) -> BenchResult<bool> {
    if database_only || !words.len().is_multiple_of(2) {
        return Err("unexpected or repeated --database-only".into());
    }
    Ok(true)
}

struct Settings {
    proxy: Option<ProxySpec>,
    idle_timeout_ms: Option<u64>,
    pool_idle_per_host: Option<usize>,
}

fn parse_settings(
    options: &mut std::collections::BTreeMap<&str, &str>,
    profile: Profile,
) -> BenchResult<Settings> {
    let idle_timeout_ms = options
        .remove("--idle-timeout-ms")
        .map(str::parse::<u64>)
        .transpose()
        .map_err(text)?;
    if idle_timeout_ms.is_some_and(|value| !(1..=90_000).contains(&value)) {
        return Err("--idle-timeout-ms must be in 1..=90000".into());
    }
    let pool_idle_per_host = options
        .remove("--pool-idle-per-host")
        .map(str::parse::<usize>)
        .transpose()
        .map_err(text)?;
    if pool_idle_per_host.is_some_and(|value| value == 0) {
        return Err("--pool-idle-per-host must be positive".into());
    }
    let proxy = options
        .remove("--proxy")
        .map(parse_proxy)
        .transpose()?
        .or_else(|| {
            (profile == Profile::Proxy).then_some(ProxySpec {
                latency_ms: 50,
                rps: 20,
            })
        });
    Ok(Settings {
        proxy,
        idle_timeout_ms,
        pool_idle_per_host,
    })
}

pub(crate) fn collector_options(args: &SweepArgs) -> Vec<String> {
    [
        (
            "--idle-timeout-ms",
            args.idle_timeout_ms.map(|value| value.to_string()),
        ),
        (
            "--pool-idle-per-host",
            args.pool_idle_per_host.map(|value| value.to_string()),
        ),
    ]
    .into_iter()
    .filter_map(|(name, value)| value.map(|item_value| [name.to_owned(), item_value]))
    .flatten()
    .collect()
}

pub(crate) fn setting_text<T: ToString>(value: Option<T>) -> String {
    value.map_or_else(|| "default".into(), |item_value| item_value.to_string())
}

const CLEARED_ENVIRONMENT: [&str; 2] = [
    "INVENTORY_SWEEP_IDLE_TIMEOUT_MS",
    "INVENTORY_SWEEP_POOL_IDLE_PER_HOST",
];
const RECORDED_ENVIRONMENT: [(&str, &str); 1] =
    [("postgres_copy_min_rows", "INVENTORY_POSTGRES_COPY_MIN_ROWS")];

pub(crate) fn region_filter(args: &SweepArgs) -> Option<&'static str> {
    (args.require_under_ms.is_none() && !args.performance_gate).then_some("us-east-1")
}

pub(crate) fn apply_collector_options(command: &mut tokio::process::Command, args: &SweepArgs) {
    if let Some(region) = region_filter(args) {
        command.args(["--region", region]);
    }
    CLEARED_ENVIRONMENT.iter().for_each(|name| {
        command.env_remove(name);
    });
    command.args(collector_options(args));
}

pub(crate) fn environment_headers(read: impl Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    RECORDED_ENVIRONMENT
        .iter()
        .map(|(header, name)| {
            (
                (*header).to_owned(),
                match read(name) {
                    Some(value) => value,
                    None => "unset".into(),
                },
            )
        })
        .collect()
}

fn parse_profile(text: &str) -> BenchResult<Profile> {
    match text {
        "thin" => Ok(Profile::Thin),
        "full" => Ok(Profile::Full),
        "proxy" => Ok(Profile::Proxy),
        _ => Err("--profile must be thin, full or proxy".into()),
    }
}
fn options(words: &[String]) -> BenchResult<(std::collections::BTreeMap<&str, &str>, Vec<String>)> {
    let mut options = std::collections::BTreeMap::new();
    let services = words.chunks(2).try_fold(Vec::new(), |mut services, pair| {
        let [flag, value] = pair else {
            return Err("flag missing value".to_string());
        };
        if value.is_empty() || value.starts_with("--") {
            return Err(format!("{flag} missing value"));
        }
        if flag == "--service" {
            services.push(value.clone());
        } else if options.insert(flag.as_str(), value.as_str()).is_some() {
            return Err(format!("{flag} repeated"));
        }
        Ok(services)
    })?;
    Ok((options, services))
}
fn choice(value: Option<&str>, allowed: &[&str]) -> BenchResult<String> {
    match value {
        None => Ok("unstated".into()),
        Some(matched_value) if allowed.contains(&matched_value) => Ok(matched_value.into()),
        Some(present_value) => Err(format!("{present_value} must be one of {allowed:?}").into()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn performance_gate_requires_unfiltered_full_proxy_runs() -> BenchResult {
        let gated = |profile, extra: &[&str]| {
            parse(
                &mut [
                    "--collector",
                    "c",
                    "--profile",
                    profile,
                    "--gate",
                    "performance",
                ]
                .into_iter()
                .chain(extra.iter().copied())
                .map(str::to_owned),
            )
        };
        let proxy = ["--proxy", "rps=3000,latency_ms=0"];
        let full = gated("full", &proxy)?;
        assert!(full.performance_gate);
        assert_eq!(full.collector, PathBuf::from("c"));
        assert!(full.out.is_none() && full.work.is_none());
        assert!(full.catalog.ends_with("catalog/aws-api.catalog"));
        assert_eq!(setting_text(full.pool_idle_per_host), "default");
        assert!(gated("thin", &proxy).is_err());
        assert!(gated("proxy", &proxy).is_err());
        assert!(gated("full", &[]).is_err());
        assert!(
            gated(
                "full",
                &["--proxy", "rps=3000,latency_ms=0", "--service", "s3"]
            )
            .is_err()
        );
        Ok(())
    }
    #[test]
    fn account_budget_requires_full_unfiltered_workload() -> BenchResult {
        let run = |profile, limit, extra: &[&str]| {
            let mut words = vec![
                "--collector",
                "c",
                "--profile",
                profile,
                "--require-under-ms",
                limit,
            ];
            words.extend_from_slice(extra);
            parse(&mut words.into_iter().map(String::from))
        };
        assert_eq!(
            run("full", "12000", &[])?
                .require_under_ms
                .map(std::num::NonZeroU64::get),
            Some(12_000)
        );
        for (profile, extra) in [
            ("thin", &[][..]),
            ("proxy", &[][..]),
            ("full", &["--service", "s3"][..]),
        ] {
            assert_eq!(
                run(profile, "12000", extra)
                    .err()
                    .map(|error| error.to_string())
                    .as_deref(),
                Some("--require-under-ms needs a full sweep without service filters or a proxy")
            );
        }
        assert_eq!(
            run("full", "0", &[])
                .err()
                .map(|error| error.to_string())
                .as_deref(),
            Some("--require-under-ms requires a positive millisecond budget")
        );
        Ok(())
    }

    #[test]
    fn database_only_requires_account_budget_and_keeps_all_region_discovery() -> BenchResult {
        let read = |extra: &[&str]| {
            parse(
                &mut ["--collector", "c", "--profile", "full"]
                    .into_iter()
                    .chain(extra.iter().copied())
                    .map(String::from),
            )
        };
        assert!(!read(&[])?.database_only);
        assert!(read(&["--database-only"]).is_err());
        let args = read(&["--database-only", "--require-under-ms", "12000"])?;
        assert!(args.database_only);
        assert_eq!(region_filter(&args), None);
        assert!(
            read(&[
                "--database-only",
                "--require-under-ms",
                "12000",
                "--service",
                "s3"
            ])
            .is_err()
        );
        assert!(
            read(&[
                "--database-only",
                "--require-under-ms",
                "12000",
                "--database-only"
            ])
            .is_err()
        );
        assert!(
            read(&[
                "--require-under-ms",
                "12000",
                "--gate",
                "performance",
                "--proxy",
                "rps=3000,latency_ms=0"
            ])
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn strict_runs_discover_all_enabled_regions_and_diagnostics_keep_fixture_region() -> BenchResult
    {
        let ordinary = parse(
            &mut ["--collector", "c", "--profile", "full"]
                .map(String::from)
                .into_iter(),
        )?;
        let budget = parse(
            &mut [
                "--collector",
                "c",
                "--profile",
                "full",
                "--require-under-ms",
                "12000",
            ]
            .map(String::from)
            .into_iter(),
        )?;
        let performance = parse(
            &mut [
                "--collector",
                "c",
                "--profile",
                "full",
                "--proxy",
                "rps=3000,latency_ms=0",
                "--gate",
                "performance",
            ]
            .map(String::from)
            .into_iter(),
        )?;
        assert!(performance.performance_gate);
        assert_eq!(region_filter(&ordinary), Some("us-east-1"));
        assert_eq!(region_filter(&budget), None);
        assert_eq!(region_filter(&performance), None);

        for (args, expected) in [
            (&ordinary, &["--region", "us-east-1"][..]),
            (&budget, &[][..]),
            (&performance, &[][..]),
        ] {
            let mut command = tokio::process::Command::new("c");
            apply_collector_options(&mut command, args);
            assert_eq!(command.as_std().get_args().collect::<Vec<_>>(), expected);
        }
        Ok(())
    }
    #[test]
    fn runs_are_positive_and_bounded() {
        ["0", "101", "x"].iter().for_each(|runs| {
            assert!(
                parse(
                    &mut ["--collector", "c", "--profile", "thin", "--runs", runs]
                        .map(str::to_owned)
                        .into_iter()
                )
                .is_err()
            );
        });
    }
    #[test]
    fn proxy_keys_and_bounds() -> BenchResult {
        assert_eq!(
            parse_proxy("rps=20,latency_ms=50")?,
            ProxySpec {
                latency_ms: 50,
                rps: 20,
            }
        );
        [
            "rps=0,latency_ms=1",
            "rps=20",
            "rps=1,rps=2",
            "rps=1,latency_ms=60001",
            "x=1,rps=2",
        ]
        .iter()
        .for_each(|text| assert!(parse_proxy(text).is_err()));
        Ok(())
    }
    #[test]
    fn sweep_choices_services_and_argument_shape_are_checked() -> BenchResult {
        let parse_words = |extra: &[&str]| {
            parse(
                &mut ["--collector", "collector", "--profile", "thin"]
                    .into_iter()
                    .chain(extra.iter().copied())
                    .map(str::to_owned),
            )
        };
        ["1", "100"].iter().try_for_each(|bound| {
            let parsed = parse_words(&["--runs", bound])?;
            assert_eq!(parsed.runs.to_string(), *bound);
            Ok::<_, crate::error::BenchError>(())
        })?;
        let parsed = parse_words(&[
            "--server",
            "native",
            "--volume",
            "native-disk",
            "--build",
            "debug",
            "--service",
            "s3",
            "--service",
            "ec2",
        ])?;
        assert_eq!(parsed.server, "native");
        assert_eq!(parsed.volume, "native-disk");
        assert_eq!(parsed.build, "debug");
        assert_eq!(parsed.services, ["s3", "ec2"]);
        [
            ["--server", "wrong"],
            ["--volume", "wrong"],
            ["--build", "wrong"],
            ["--unknown", "x"],
        ]
        .iter()
        .for_each(|words| assert!(parse_words(words).is_err()));
        assert!(parse_words(&["--runs"]).is_err());
        assert!(
            parse(
                &mut ["--collector", "c", "--profile", "wrong"]
                    .map(str::to_owned)
                    .into_iter()
            )
            .is_err()
        );
        assert_eq!(
            parse(
                &mut ["--collector", "c", "--profile", "full"]
                    .map(str::to_owned)
                    .into_iter()
            )?
            .profile,
            Profile::Full
        );
        Ok(())
    }
    #[test]
    fn proxy_profile_defaults_to_fifty_ms_and_twenty_rps() -> BenchResult {
        let parsed = parse(
            &mut ["--collector", "c", "--profile", "proxy"]
                .map(str::to_owned)
                .into_iter(),
        )?;
        assert_eq!(parsed.profile.name(), "proxy");
        assert_eq!(
            parsed.proxy,
            Some(ProxySpec {
                latency_ms: 50,
                rps: 20,
            })
        );
        Ok(())
    }
    #[test]
    fn transport_options_parse_and_forward_to_collector() -> BenchResult {
        let parsed = parse(
            &mut [
                "--collector",
                "c",
                "--profile",
                "proxy",
                "--idle-timeout-ms",
                "90000",
                "--pool-idle-per-host",
                "32",
            ]
            .map(str::to_owned)
            .into_iter(),
        )?;
        assert_eq!(parsed.idle_timeout_ms, Some(90_000));
        assert_eq!(parsed.pool_idle_per_host, Some(32));
        assert_eq!(
            collector_options(&parsed),
            ["--idle-timeout-ms", "90000", "--pool-idle-per-host", "32"]
        );
        Ok(())
    }

    #[test]
    fn omitted_transport_options_leave_collector_defaults() -> BenchResult {
        let parsed = parse(
            &mut ["--collector", "c", "--profile", "thin"]
                .map(str::to_owned)
                .into_iter(),
        )?;
        assert_eq!(collector_options(&parsed), [""; 0]);
        Ok(())
    }

    #[test]
    fn pool_override_clears_inherited_transport_settings() -> BenchResult {
        let pool_only = parse(
            &mut [
                "--collector",
                "c",
                "--profile",
                "thin",
                "--pool-idle-per-host",
                "2",
            ]
            .map(str::to_owned)
            .into_iter(),
        )?;
        assert_eq!(collector_options(&pool_only), ["--pool-idle-per-host", "2"]);
        let mut command = tokio::process::Command::new("c");
        apply_collector_options(&mut command, &pool_only);
        let removed = command
            .as_std()
            .get_envs()
            .filter(|(_, value)| value.is_none())
            .filter_map(|(name, _)| name.to_str())
            .collect::<Vec<_>>();
        assert_eq!(
            removed,
            [
                "INVENTORY_SWEEP_IDLE_TIMEOUT_MS",
                "INVENTORY_SWEEP_POOL_IDLE_PER_HOST"
            ]
        );
        Ok(())
    }

    #[test]
    fn environment_headers_report_set_and_unset_values() {
        assert_eq!(
            environment_headers(|name| {
                (name == "INVENTORY_POSTGRES_COPY_MIN_ROWS").then(|| "64".to_owned())
            }),
            [("postgres_copy_min_rows".to_owned(), "64".to_owned())]
        );
    }

    #[test]
    fn invalid_transport_options_fail() {
        [
            ["--idle-timeout-ms", "90001", "--runs", "1"],
            ["--pool-idle-per-host", "0", "--runs", "1"],
        ]
        .iter()
        .for_each(|options| {
            assert!(
                parse(
                    &mut ["--collector", "c", "--profile", "thin"]
                        .into_iter()
                        .chain(options.iter().copied())
                        .map(str::to_owned)
                )
                .is_err()
            )
        });
    }
}

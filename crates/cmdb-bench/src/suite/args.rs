use super::{Profile, SuiteResult};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, path::PathBuf};

pub(super) const USAGE: &str = "cmdb-bench suite list|run [--profile smoke|standard|full|soak] [--family cpu,network,database|all] [--filter TEXT] [--shard-index N --shard-count N] [--seed N] [--samples 1..100] [--warmup 0..10] [--workers 1..128] [--timeout-secs 1..3600] [--catalog PATH] [--out DIRECTORY] | suite compare --baseline REPORT --candidate REPORT [--baseline-manifest PATH] [--max-regression-percent 0..1000] [--min-absolute-ns N] [--min-samples 3..100] [--advisory] [--out DIRECTORY] | suite postgres-settings | suite postgres-fixture -- PROGRAM [ARG ...]";

#[derive(Debug)]
pub(crate) enum Command {
    Help,
    List(Options),
    Run(Options),
    Worker(WorkerOptions),
    Compare(CompareOptions),
    PostgresSettings,
    PostgresFixture(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Options {
    pub profile: Profile,
    pub families: BTreeSet<String>,
    pub filter: Option<String>,
    pub shard_index: usize,
    pub shard_count: usize,
    pub seed: u64,
    pub samples: usize,
    pub warmup: usize,
    pub workers: usize,
    pub timeout_secs: u64,
    pub catalog: PathBuf,
    pub out: PathBuf,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            profile: Profile::Smoke,
            families: ["cpu", "network"].map(str::to_owned).into(),
            filter: None,
            shard_index: 0,
            shard_count: 1,
            seed: 7_231_907,
            samples: 5,
            warmup: 1,
            workers: 4,
            timeout_secs: 300,
            catalog: PathBuf::from("catalog/aws-api.catalog"),
            out: PathBuf::from("target/performance-suite"),
        }
    }
}

#[derive(Debug)]
pub(crate) struct WorkerOptions {
    pub request: PathBuf,
    pub response: PathBuf,
}

#[derive(Clone, Debug)]
pub(crate) struct CompareOptions {
    pub baseline: PathBuf,
    pub baseline_manifest: Option<PathBuf>,
    pub candidate: PathBuf,
    pub percent: u64,
    pub min_absolute_ns: u64,
    pub min_samples: usize,
    pub advisory: bool,
    pub out: Option<PathBuf>,
}

pub(crate) fn parse(mut args: impl Iterator<Item = String>) -> SuiteResult<Command> {
    match args.next().as_deref() {
        None | Some("--help" | "help") if args.next().is_none() => Ok(Command::Help),
        Some("list") => Ok(Command::List(options(args)?)),
        Some("run") => Ok(Command::Run(options(args)?)),
        Some("compare") => Ok(Command::Compare(compare(args)?)),
        Some("worker") => Ok(Command::Worker(worker(args)?)),
        Some("postgres-settings") if args.next().is_none() => Ok(Command::PostgresSettings),
        Some("postgres-fixture") => {
            let values: Vec<_> = args.take(257).collect();
            if values.len() < 2
                || values.len() > 256
                || values.first().map(String::as_str) != Some("--")
            {
                return Err("usage: cmdb-bench suite postgres-fixture -- PROGRAM [ARG ...]".into());
            }
            Ok(Command::PostgresFixture(values))
        }
        _ => Err(USAGE.into()),
    }
}

fn options(args: impl Iterator<Item = String>) -> SuiteResult<Options> {
    let mut options = Options::default();
    let mut timeout_explicit = false;
    for (flag, value) in pairs(args)? {
        match flag.as_str() {
            "--profile" => options.profile = profile(&value)?,
            "--family" => options.families = families(&value)?,
            "--filter" => options.filter = Some(value),
            "--seed" => options.seed = value.parse()?,
            "--shard-index" => options.shard_index = value.parse()?,
            "--shard-count" => options.shard_count = value.parse()?,
            "--samples" => options.samples = value.parse()?,
            "--warmup" => options.warmup = value.parse()?,
            "--workers" => options.workers = value.parse()?,
            "--timeout-secs" => {
                options.timeout_secs = value.parse()?;
                timeout_explicit = true;
            }
            "--catalog" => options.catalog = value.into(),
            "--out" => options.out = value.into(),
            _ => return Err(format!("unknown argument {flag}; {USAGE}").into()),
        }
    }
    if options.profile == Profile::Soak && !timeout_explicit {
        options.timeout_secs = 3_600;
    }
    validate(&options)?;
    Ok(options)
}

pub(super) fn validate(options: &Options) -> SuiteResult {
    if !(1..=100).contains(&options.samples)
        || options.warmup > 10
        || !(1..=128).contains(&options.workers)
        || !(1..=3600).contains(&options.timeout_secs)
        || !(1..=1024).contains(&options.shard_count)
        || options.shard_index >= options.shard_count
        || options.families.is_empty()
    {
        return Err(format!("out-of-range suite configuration; {USAGE}").into());
    }
    if options
        .families
        .iter()
        .any(|name| !matches!(name.as_str(), "cpu" | "network" | "database"))
    {
        return Err("unknown benchmark family".into());
    }
    Ok(())
}

fn profile(value: &str) -> SuiteResult<Profile> {
    match value {
        "smoke" => Ok(Profile::Smoke),
        "standard" => Ok(Profile::Standard),
        "full" => Ok(Profile::Full),
        "soak" => Ok(Profile::Soak),
        _ => Err("profile must be smoke, standard, full or soak".into()),
    }
}

fn families(value: &str) -> SuiteResult<BTreeSet<String>> {
    if value == "all" {
        return Ok(["cpu", "network", "database"].map(str::to_owned).into());
    }
    let mut result = BTreeSet::new();
    for name in value.split(',') {
        if !matches!(name, "cpu" | "network" | "database") || !result.insert(name.to_owned()) {
            return Err("family must contain distinct cpu,network,database names or all".into());
        }
    }
    Ok(result)
}

fn pairs(args: impl Iterator<Item = String>) -> SuiteResult<Vec<(String, String)>> {
    let values: Vec<_> = args.take(65).collect();
    if values.len() > 64 || !values.len().is_multiple_of(2) {
        return Err(format!("expected at most 32 option/value pairs; {USAGE}").into());
    }
    let mut seen = BTreeSet::new();
    values
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[flag, value]| {
            if !seen.insert(flag.clone()) || value.is_empty() {
                return Err(format!("duplicate flag or empty value: {flag}").into());
            }
            Ok((flag.clone(), value.clone()))
        })
        .collect()
}

fn worker(args: impl Iterator<Item = String>) -> SuiteResult<WorkerOptions> {
    let mut request = None;
    let mut response = None;
    for (flag, value) in pairs(args)? {
        match flag.as_str() {
            "--request" => request = Some(value.into()),
            "--response" => response = Some(value.into()),
            _ => return Err("invalid internal worker argument".into()),
        }
    }
    Ok(WorkerOptions {
        request: request.ok_or("worker requires --request")?,
        response: response.ok_or("worker requires --response")?,
    })
}

fn compare(args: impl Iterator<Item = String>) -> SuiteResult<CompareOptions> {
    let mut values: Vec<_> = args.take(65).collect();
    let advisory_count = values.iter().filter(|word| *word == "--advisory").count();
    if advisory_count > 1 {
        return Err("duplicate --advisory".into());
    }
    values.retain(|word| word != "--advisory");
    let mut result = CompareOptions {
        baseline: PathBuf::new(),
        baseline_manifest: None,
        candidate: PathBuf::new(),
        percent: 10,
        min_absolute_ns: 10_000,
        min_samples: 5,
        advisory: advisory_count == 1,
        out: None,
    };
    for (flag, value) in pairs(values.into_iter())? {
        match flag.as_str() {
            "--baseline" => result.baseline = value.into(),
            "--baseline-manifest" => result.baseline_manifest = Some(value.into()),
            "--candidate" => result.candidate = value.into(),
            "--max-regression-percent" => result.percent = value.parse()?,
            "--min-absolute-ns" => result.min_absolute_ns = value.parse()?,
            "--min-samples" => result.min_samples = value.parse()?,
            "--out" => result.out = Some(value.into()),
            _ => return Err(format!("unknown compare argument {flag}").into()),
        }
    }
    if result.baseline.as_os_str().is_empty()
        || result.candidate.as_os_str().is_empty()
        || result.percent > 1000
        || !(3..=100).contains(&result.min_samples)
    {
        return Err(format!("invalid comparison arguments; {USAGE}").into());
    }
    Ok(result)
}

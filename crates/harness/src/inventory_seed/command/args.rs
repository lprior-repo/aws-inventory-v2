use super::SeedError;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub struct SeedRunArgs {
    pub seeds: PathBuf,
    pub catalog: PathBuf,
    pub endpoint: String,
    pub ca_bundle: PathBuf,
    pub region: String,
    pub services: Vec<String>,
    pub oracle: PathBuf,
    pub matrix: PathBuf,
    pub concurrency: usize,
}

impl SeedRunArgs {
    pub fn parse(arguments: &[String]) -> Result<Self, SeedError> {
        validate_arguments(arguments)?;
        let (options, services) = options(arguments)?;
        let args = Self {
            seeds: required(&options, "--seeds")?.into(),
            catalog: required(&options, "--catalog")?.into(),
            endpoint: required(&options, "--endpoint")?,
            ca_bundle: required(&options, "--ca-bundle")?.into(),
            region: required(&options, "--region")?,
            oracle: required(&options, "--oracle")?.into(),
            matrix: required(&options, "--matrix")?.into(),
            concurrency: concurrency(&options)?,
            services,
        };
        validate_paths(&args)?;
        Ok(args)
    }
}

type Options = (BTreeMap<String, String>, Vec<String>);
fn options(arguments: &[String]) -> Result<Options, SeedError> {
    arguments
        .as_chunks::<2>()
        .0
        .iter()
        .try_fold((BTreeMap::new(), Vec::new()), option)
}

fn option((mut options, mut services): Options, pair: &[String; 2]) -> Result<Options, SeedError> {
    let [flag, value] = pair;
    if value.is_empty() || value.len() > 4096 {
        return Err(SeedError::Invalid(
            "seed option value is empty or oversized",
        ));
    }
    if flag == "--service" {
        services.push(value.clone());
    } else if !known(flag) || options.insert(flag.clone(), value.clone()).is_some() {
        return Err(SeedError::Message(format!(
            "unknown or repeated seed flag: {flag}"
        )));
    }
    Ok((options, services))
}

fn known(flag: &str) -> bool {
    matches!(
        flag,
        "--seeds"
            | "--catalog"
            | "--endpoint"
            | "--ca-bundle"
            | "--region"
            | "--oracle"
            | "--matrix"
            | "--concurrency"
    )
}

fn required(options: &BTreeMap<String, String>, name: &str) -> Result<String, SeedError> {
    options
        .get(name)
        .cloned()
        .ok_or_else(|| SeedError::Message(format!("seed run requires {name}")))
}

fn validate_arguments(arguments: &[String]) -> Result<(), SeedError> {
    if arguments.len() > 128 || !arguments.len().is_multiple_of(2) {
        return Err(SeedError::Invalid(
            "seed run requires at most 64 flag/value pairs",
        ));
    }
    Ok(())
}

pub(super) fn validate_paths(args: &SeedRunArgs) -> Result<(), SeedError> {
    for path in [&args.oracle, &args.matrix] {
        match std::fs::symlink_metadata(path) {
            Ok(meta) if !meta.is_file() => {
                return Err(SeedError::Invalid("seed output must be a regular file"));
            }
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    reject_same_file(&args.oracle, &args.matrix)?;
    reject_same_file(&args.oracle, &args.catalog)?;
    reject_same_file(&args.matrix, &args.catalog)?;
    Ok(())
}

fn reject_same_file(left: &Path, right: &Path) -> Result<(), SeedError> {
    if left == right || same_object(left, right) || same_resolved_location(left, right) {
        return Err(SeedError::Invalid(
            "seed report paths must differ from each other and the catalog",
        ));
    }
    Ok(())
}

fn same_object(left: &Path, right: &Path) -> bool {
    same_file::is_same_file(left, right).unwrap_or(false)
}

fn same_resolved_location(left: &Path, right: &Path) -> bool {
    let left_parent = parent_directory(left);
    let right_parent = parent_directory(right);
    match (
        std::fs::canonicalize(left_parent),
        std::fs::canonicalize(right_parent),
    ) {
        (Ok(a), Ok(b)) => a == b && left.file_name() == right.file_name(),
        _ => false,
    }
}

fn parent_directory(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

fn concurrency(options: &BTreeMap<String, String>) -> Result<usize, SeedError> {
    let value = options
        .get("--concurrency")
        .map_or(Ok(1), |value| value.parse::<usize>())
        .map_err(|_| SeedError::Invalid("seed concurrency must be an integer"))?;
    if !(1..=64).contains(&value) {
        return Err(SeedError::Invalid(
            "seed concurrency must be between 1 and 64",
        ));
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::{SeedError, SeedRunArgs};
    #[cfg(unix)]
    use std::os::unix::fs::symlink;
    use std::{fs, path::Path};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn parse_run(
        directory: &Path,
        catalog: &str,
        oracle: &str,
        matrix: &str,
    ) -> Result<SeedRunArgs, SeedError> {
        SeedRunArgs::parse(&[
            "--seeds".into(),
            directory.join("seeds").display().to_string(),
            "--catalog".into(),
            catalog.to_owned(),
            "--endpoint".into(),
            "https://127.0.0.1:9".into(),
            "--ca-bundle".into(),
            directory.join("ca.pem").display().to_string(),
            "--region".into(),
            "us-east-1".into(),
            "--oracle".into(),
            oracle.to_owned(),
            "--matrix".into(),
            matrix.to_owned(),
        ])
    }

    fn paths(directory: &Path) -> (String, String, String) {
        (
            directory.join("catalog.json").display().to_string(),
            directory.join("oracle.tsv").display().to_string(),
            directory.join("matrix.tsv").display().to_string(),
        )
    }

    #[cfg(unix)]
    #[test]
    fn given_oracle_symlinked_to_catalog_when_run_args_parse_then_rejected_and_catalog_unchanged()
    -> TestResult {
        let directory = tempfile::tempdir()?;
        fs::write(directory.path().join("catalog.json"), b"catalog-bytes")?;
        symlink(
            directory.path().join("catalog.json"),
            directory.path().join("oracle.tsv"),
        )?;
        let (catalog, oracle, matrix) = paths(directory.path());
        assert!(parse_run(directory.path(), &catalog, &oracle, &matrix).is_err());
        assert_eq!(
            fs::read(directory.path().join("catalog.json"))?,
            b"catalog-bytes"
        );
        Ok(())
    }

    #[test]
    fn given_oracle_hardlinked_to_catalog_when_run_args_parse_then_rejected_and_both_unchanged()
    -> TestResult {
        let directory = tempfile::tempdir()?;
        fs::write(directory.path().join("catalog.json"), b"catalog-bytes")?;
        fs::hard_link(
            directory.path().join("catalog.json"),
            directory.path().join("oracle.tsv"),
        )?;
        let (catalog, oracle, matrix) = paths(directory.path());
        assert!(parse_run(directory.path(), &catalog, &oracle, &matrix).is_err());
        assert_eq!(
            fs::read(directory.path().join("catalog.json"))?,
            b"catalog-bytes"
        );
        assert_eq!(
            fs::read(directory.path().join("oracle.tsv"))?,
            b"catalog-bytes"
        );
        Ok(())
    }

    #[test]
    fn given_oracle_and_matrix_hardlinked_to_one_report_when_parse_then_rejected_and_report_unchanged()
    -> TestResult {
        let directory = tempfile::tempdir()?;
        fs::write(directory.path().join("report.tsv"), b"report-bytes")?;
        fs::hard_link(
            directory.path().join("report.tsv"),
            directory.path().join("oracle.tsv"),
        )?;
        fs::hard_link(
            directory.path().join("report.tsv"),
            directory.path().join("matrix.tsv"),
        )?;
        let (catalog, oracle, matrix) = paths(directory.path());
        assert!(parse_run(directory.path(), &catalog, &oracle, &matrix).is_err());
        assert_eq!(
            fs::read(directory.path().join("report.tsv"))?,
            b"report-bytes"
        );
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn given_oracle_symlinked_to_existing_matrix_report_when_parse_then_rejected_and_report_unchanged()
    -> TestResult {
        let directory = tempfile::tempdir()?;
        fs::write(directory.path().join("matrix.tsv"), b"matrix-bytes")?;
        symlink(
            directory.path().join("matrix.tsv"),
            directory.path().join("oracle.tsv"),
        )?;
        let (catalog, oracle, matrix) = paths(directory.path());
        assert!(parse_run(directory.path(), &catalog, &oracle, &matrix).is_err());
        assert_eq!(
            fs::read(directory.path().join("matrix.tsv"))?,
            b"matrix-bytes"
        );
        Ok(())
    }

    #[test]
    fn given_oracle_and_matrix_alias_one_nonexistent_file_when_parse_then_rejected() -> TestResult {
        let directory = tempfile::tempdir()?;
        fs::create_dir(directory.path().join("out"))?;
        fs::write(directory.path().join("catalog.json"), b"catalog-bytes")?;
        let oracle = directory
            .path()
            .join("out/report.tsv")
            .display()
            .to_string();
        let matrix = directory
            .path()
            .join("out/./report.tsv")
            .display()
            .to_string();
        let catalog = directory.path().join("catalog.json").display().to_string();
        assert!(parse_run(directory.path(), &catalog, &oracle, &matrix).is_err());
        Ok(())
    }

    #[test]
    fn given_distinct_run_paths_when_parse_then_accepted() -> TestResult {
        let directory = tempfile::tempdir()?;
        fs::write(directory.path().join("catalog.json"), b"catalog-bytes")?;
        let (catalog, oracle, matrix) = paths(directory.path());
        let args = parse_run(directory.path(), &catalog, &oracle, &matrix)?;
        assert_eq!(args.catalog, Path::new(&catalog));
        assert_eq!(args.oracle, Path::new(&oracle));
        assert_eq!(args.matrix, Path::new(&matrix));
        Ok(())
    }
}

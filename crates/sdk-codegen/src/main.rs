use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_sdk_codegen::model::discover_all;
use inventory_sdk_codegen::{CodegenError, GeneratedFile, dispatch};
use std::env;
use std::error::Error;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("sdk-codegen: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let args = Arguments::parse(env::args().skip(1))?;
    if args.manifest_only {
        let bytes = fs::read(&args.catalog)?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        write_files(&args.output, vec![coverage_file(&catalog)])?;
        return Ok(());
    }
    let registry = args.registry.as_deref().ok_or("--registry is required")?;
    let (digest, inventory, harness) = discover_all(&args.catalog, &args.models, registry)?;
    let inventory = dispatch::generate(&inventory, digest)?;
    let harness = dispatch::generate_harness(&harness, digest)?;
    write_files(&args.output, inventory)?;
    write_files(&args.output, harness)?;
    Ok(())
}

struct Arguments {
    catalog: PathBuf,
    models: PathBuf,
    registry: Option<PathBuf>,
    output: PathBuf,
    manifest_only: bool,
}

impl Arguments {
    fn parse(args: impl Iterator<Item = String>) -> Result<Self, Box<dyn Error>> {
        let mut catalog = None;
        let mut models = None;
        let mut registry = None;
        let mut output = None;
        let mut manifest_only = false;
        let mut args = args;
        while let Some(argument) = args.next() {
            match argument.as_str() {
                "--catalog" => catalog = Some(next_path(&mut args, "--catalog")?),
                "--models" => models = Some(next_path(&mut args, "--models")?),
                "--registry" => registry = Some(next_path(&mut args, "--registry")?),
                "--out" => output = Some(next_path(&mut args, "--out")?),
                "--manifest-only" => manifest_only = true,
                _ => return Err(format!("unknown argument {argument}").into()),
            }
        }
        Ok(Self {
            catalog: catalog.ok_or("--catalog is required")?,
            models: models.ok_or("--models is required")?,
            registry,
            output: output.ok_or("--out is required")?,
            manifest_only,
        })
    }
}

fn next_path(
    args: &mut impl Iterator<Item = String>,
    flag: &str,
) -> Result<PathBuf, Box<dyn Error>> {
    args.next()
        .map(PathBuf::from)
        .ok_or_else(|| format!("{flag} requires a path").into())
}

fn coverage_file(catalog: &RuntimeCatalog<'_>) -> GeneratedFile {
    let mut pairs = catalog
        .plans()
        .iter()
        .map(|plan| (plan.service_name(), plan.operation_name()))
        .collect::<Vec<_>>();
    pairs.sort_unstable();
    let contents = pairs
        .into_iter()
        .map(|(service, operation)| format!("{service}\t{operation}\n"))
        .collect();
    GeneratedFile {
        path: PathBuf::from("coverage.tsv"),
        contents,
    }
}

fn write_files(output: &Path, generated: Vec<GeneratedFile>) -> Result<(), Box<dyn Error>> {
    for file in generated {
        validate_relative_path(&file.path)?;
        let path = output.join(&file.path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, file.contents)?;
    }
    Ok(())
}

fn validate_relative_path(path: &Path) -> Result<(), CodegenError> {
    if path.as_os_str().is_empty()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(CodegenError::InvalidModel {
            service: "generator output".to_owned(),
            detail: format!(
                "generated path is not a safe relative path: {}",
                path.display()
            ),
        });
    }
    Ok(())
}

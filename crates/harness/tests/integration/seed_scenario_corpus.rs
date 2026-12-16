use std::{
    collections::BTreeSet,
    error::Error,
    fs,
    path::{Path, PathBuf},
};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;
type Pair = (String, String);

#[test]
fn given_seed_scenarios_when_catalog_coverage_is_checked_then_operations_and_mutations_are_real()
-> TestResult {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let catalog_bytes = fs::read(manifest.join("../../catalog/aws-api.catalog"))?;
    let catalog = inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let corpus = scenario_operations()?;
    let approved = seed_only_operations()?;
    for pair @ (service, operation) in &corpus {
        if catalog.lookup(service, operation).is_none()
            && !(approved.contains(pair)
                && inventory_wire::supports(catalog.catalog(), service, operation))
        {
            return Err(format!(
                "scenario operation is neither a catalog read nor an approved seed operation: {service}.{operation}"
            )
            .into());
        }
    }
    if let Some((service, operation)) = approved.difference(&corpus).next() {
        return Err(format!(
            "approved seed operation is absent from scenarios: {service}.{operation}"
        )
        .into());
    }
    Ok(())
}

fn scenario_operations() -> TestResult<BTreeSet<Pair>> {
    let mut operations = BTreeSet::new();
    for file in scenario_files()? {
        let source = fs::read_to_string(file)?;
        let scenario = inventory_harness::inventory_seed::load(&source)?;
        operations.extend(
            scenario
                .steps()
                .iter()
                .map(|step| (step.service.clone(), step.operation.clone())),
        );
    }
    Ok(operations)
}

fn seed_only_operations() -> TestResult<BTreeSet<Pair>> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(manifest.join("src/inventory_seed/seed-only.tsv"))?
        .lines()
        .map(|line| {
            let mut columns = line.split('\t');
            let service = columns.next().ok_or("seed service is missing")?;
            let operation = columns.next().ok_or("seed operation is missing")?;
            if columns.next().is_some() {
                return Err("seed row has an unexpected column count".into());
            }
            Ok((service.to_owned(), operation.to_owned()))
        })
        .collect()
}

fn scenario_files() -> TestResult<Vec<PathBuf>> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut pending = vec![manifest.join("seeds")];
    let mut files = Vec::new();
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory)? {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "toml")
            {
                files.push(path);
            }
        }
    }
    files.push(manifest.join("src/inventory_seed/scenario/default.toml"));
    files.sort();
    Ok(files)
}

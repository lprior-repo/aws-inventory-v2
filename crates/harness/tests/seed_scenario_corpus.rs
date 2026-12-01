use std::{
    collections::BTreeSet,
    error::Error,
    fs,
    path::{Path, PathBuf},
};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;
type Pair = (String, String);

#[test]
fn given_all_seed_scenarios_when_sdk_coverage_is_compared_then_manifests_match() -> TestResult {
    let mut corpus = BTreeSet::new();
    for file in scenario_files()? {
        let source = fs::read_to_string(file)?;
        let scenario = inventory_harness::inventory_seed::load(&source)?;
        for step in scenario.steps() {
            corpus.insert((step.service.clone(), step.operation.clone()));
        }
    }
    let production = manifest_pairs(inventory_sdk_services::DISPATCH_MANIFEST)?;
    let harness = manifest_pairs(inventory_sdk_services_harness::DISPATCH_MANIFEST)?;
    let expected_harness = corpus
        .into_iter()
        .filter(|pair| !production.contains(pair))
        .collect::<BTreeSet<_>>();
    assert_eq!(
        harness, expected_harness,
        "harness dispatch manifest must exactly equal scenario operations not covered by production"
    );
    Ok(())
}

fn manifest_pairs(manifest: &str) -> TestResult<BTreeSet<Pair>> {
    let mut lines = manifest.lines();
    let header = lines.next().ok_or("dispatch manifest is empty")?;
    if header != "service\toperation\tsdk_crate\tsdk_operation\taccepted_aliases" {
        return Err("dispatch manifest header is unexpected".into());
    }
    lines
        .map(|line| {
            let mut columns = line.split('\t');
            let service = columns.next().ok_or("dispatch service is missing")?;
            let operation = columns.next().ok_or("dispatch operation is missing")?;
            if columns.count() != 3 {
                return Err("dispatch manifest row has an unexpected column count".into());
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

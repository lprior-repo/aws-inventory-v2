use crate::model::{
    CodegenError, OperationSelection, ServiceModel, build_model, invalid, io_error, read, read_json,
};
use crate::sdk_source::sdk_operations;
use inventory_core::catalog::Service;
use inventory_core::catalog::runtime::{CallablePlan, PlanPurpose, RuntimeCatalog, RuntimeProtocol, TagPlan};
use std::fs;
use std::path::{Path, PathBuf};
type DiscoveryResult = Result<([u8; 32], Vec<ServiceModel>, Vec<ServiceModel>), CodegenError>;

#[derive(Clone, Debug)]
pub(crate) struct SdkInstall {
    pub(crate) package: String,
    pub(crate) crate_name: String,
    pub(crate) version: String,
    pub(crate) path: PathBuf,
}

#[derive(Clone, Debug)]
struct PublishedSdk {
    package: String,
    version: String,
}

pub fn discover(
    catalog_path: &Path,
    models_dir: &Path,
    registry_dir: &Path,
) -> Result<Vec<ServiceModel>, CodegenError> {
    let catalog_bytes = read(catalog_path)?;
    let runtime = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let installs = sdk_installs(registry_dir)?;
    let published = published_sdks()?;
    discover_runtime(&runtime, models_dir, &published, &installs)
}

pub fn discover_all(
    catalog_path: &Path,
    models_dir: &Path,
    registry_dir: &Path,
) -> DiscoveryResult {
    discover_models(catalog_path, models_dir, registry_dir, true, true)
}

pub fn discover_harness(
    catalog_path: &Path,
    models_dir: &Path,
    registry_dir: &Path,
) -> Result<([u8; 32], Vec<ServiceModel>), CodegenError> {
    let (digest, _, harness) =
        discover_models(catalog_path, models_dir, registry_dir, false, true)?;
    Ok((digest, harness))
}

fn discover_models(
    catalog_path: &Path,
    models_dir: &Path,
    registry_dir: &Path,
    include_inventory: bool,
    include_harness: bool,
) -> DiscoveryResult {
    let catalog_bytes = read(catalog_path)?;
    let runtime = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let digest = runtime.catalog().field_registry_digest();
    let installs = sdk_installs(registry_dir)?;
    let published = published_sdks()?;
    let seeds = if include_harness {
        seed_selection(&runtime)?
    } else {
        std::collections::BTreeMap::new()
    };
    let (inventory, harness) = discover_catalog(
        &runtime,
        models_dir,
        &published,
        &installs,
        &seeds,
        include_inventory,
        include_harness,
    )?;
    let inventory_count = inventory
        .iter()
        .flat_map(|service| service.operations.iter())
        .count();
    if include_inventory && inventory_count != runtime.plans().len() {
        return Err(invalid(
            "catalog",
            "generated operation count differs from callable plans",
        ));
    }
    let expected_harness = seeds
        .iter()
        .flat_map(|(service, operations)| {
            operations
                .iter()
                .map(move |operation| (service.clone(), operation.clone()))
        })
        .collect::<std::collections::BTreeSet<_>>();
    let generated_harness = harness
        .iter()
        .flat_map(|service| {
            service
                .operations
                .iter()
                .map(move |operation| (service.catalog_name.clone(), operation.operation.clone()))
        })
        .collect::<std::collections::BTreeSet<_>>();
    if include_harness && generated_harness != expected_harness {
        return Err(invalid(
            "harness",
            "generated model pairs differ from checked scenario corpus",
        ));
    }
    Ok((digest, inventory, harness))
}

fn discover_catalog(
    runtime: &RuntimeCatalog<'_>,
    models_dir: &Path,
    published: &std::collections::BTreeMap<String, PublishedSdk>,
    installs: &[SdkInstall],
    seeds: &std::collections::BTreeMap<String, Vec<String>>,
    include_inventory: bool,
    include_harness: bool,
) -> Result<(Vec<ServiceModel>, Vec<ServiceModel>), CodegenError> {
    let groups = runtime.plans().iter().fold(
        std::collections::BTreeMap::<&str, Vec<&CallablePlan<'_>>>::new(),
        |mut groups, plan| {
            groups.entry(plan.service_name()).or_default().push(plan);
            groups
        },
    );
    let no_plans: &[&CallablePlan<'_>] = &[];
    let no_seed_names: &[String] = &[];
    let (inventory, harness) = runtime.catalog().services()?.try_fold(
        (
            std::collections::BTreeMap::new(),
            std::collections::BTreeMap::new(),
        ),
        |(mut inventory, mut harness), item| -> Result<_, CodegenError> {
            let service = item?;
            let name = service.name()?.to_owned();
            let plans = groups.get(name.as_str()).map_or(no_plans, Vec::as_slice);
            let inventory_selections = if include_inventory {
                plans
                    .iter()
                    .map(|plan| selection_for_plan(plan, Some(plan.excluded_members())))
                    .collect::<Result<Vec<_>, _>>()?
            } else {
                Vec::new()
            };
            let seed_names = seeds.get(&name).map_or(no_seed_names, Vec::as_slice);
            let harness_selections = if include_harness {
                select_seed_operations(service, seed_names)?
            } else {
                Vec::new()
            };
            let (production, seed) = build_service_models(
                service,
                &inventory_selections,
                &harness_selections,
                models_dir,
                published,
                installs,
            )?;
            if let Some(model) = production
                && inventory.insert(name.clone(), model).is_some()
            {
                return Err(invalid(&name, "duplicate catalog service model"));
            }
            if let Some(model) = seed
                && harness.insert(name.clone(), model).is_some()
            {
                return Err(invalid(&name, "duplicate seed service model"));
            }
            Ok((inventory, harness))
        },
    )?;
    Ok((
        inventory.into_values().collect(),
        harness.into_values().collect(),
    ))
}

fn select_seed_operations<'a>(
    service: Service<'a>,
    names: &[String],
) -> Result<Vec<OperationSelection<'a>>, CodegenError> {
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let requested = names
        .iter()
        .map(String::as_str)
        .collect::<std::collections::BTreeSet<_>>();
    let selections = service.operations()?.try_fold(
        Vec::new(),
        |mut selections, item| -> Result<_, CodegenError> {
            let operation = item?;
            if requested.contains(operation.name()?) {
                selections.push(OperationSelection {
                    operation,
                    excluded_members: None,
                    snapshot_source_ids: Vec::new(),
                    completion_flag_id: None,
                    wire_protocol: None,
                });
            }
            Ok(selections)
        },
    )?;
    let selected = selections
        .iter()
        .map(|selection| selection.operation.name())
        .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
    if let Some(name) = names.iter().find(|name| !selected.contains(name.as_str())) {
        return Err(invalid(
            service.name()?,
            &format!("seed operation {name} is absent from catalog"),
        ));
    }
    Ok(selections)
}

fn seed_selection(
    runtime: &RuntimeCatalog<'_>,
) -> Result<std::collections::BTreeMap<String, Vec<String>>, CodegenError> {
    let approved = runtime.plans().iter().try_fold(
        std::collections::BTreeSet::new(),
        |mut pairs, plan| -> Result<_, CodegenError> {
            pairs.insert((
                plan.service_name().to_owned(),
                plan.operation().name()?.to_owned(),
            ));
            Ok(pairs)
        },
    )?;
    let crates_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or_else(|| {
            invalid(
                "harness",
                "SDK generator is not under the workspace crates directory",
            )
        })?;
    let harness_dir = crates_dir.join("harness");
    let mut paths = scenario_files(&harness_dir.join("seeds"))?
        .into_iter()
        .chain(std::iter::once(
            harness_dir.join("src/inventory_seed/scenario/default.toml"),
        ));
    let seeded = paths.try_fold(
        std::collections::BTreeSet::new(),
        |mut pairs, path| -> Result<_, CodegenError> {
            pairs.extend(scenario_pairs(&path)?);
            Ok(pairs)
        },
    )?;
    Ok(seeded.difference(&approved).cloned().fold(
        std::collections::BTreeMap::<String, Vec<String>>::new(),
        |mut selection, (service, operation)| {
            selection.entry(service).or_default().push(operation);
            selection
        },
    ))
}

fn scenario_files(root: &Path) -> Result<Vec<PathBuf>, CodegenError> {
    fs::read_dir(root)
        .map_err(|source| io_error(root, source))?
        .map(|entry| {
            entry
                .map(|entry| entry.path())
                .map_err(|source| io_error(root, source))
        })
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .try_fold(
            std::collections::BTreeSet::new(),
            |mut files, path| -> Result<_, CodegenError> {
                if path.is_dir() {
                    files.extend(scenario_files(&path)?);
                } else if path.extension().and_then(|value| value.to_str()) == Some("toml") {
                    files.insert(path);
                }
                Ok(files)
            },
        )
        .map(|files| files.into_iter().collect())
}

fn scenario_pairs(
    path: &Path,
) -> Result<std::collections::BTreeSet<(String, String)>, CodegenError> {
    let content = fs::read_to_string(path).map_err(|source| io_error(path, source))?;
    let document =
        toml::from_str::<toml::Value>(&content).map_err(|source| CodegenError::Toml {
            path: path.to_owned(),
            source,
        })?;
    let default_service = document.get("service").and_then(toml::Value::as_str);
    let steps = document
        .get("step")
        .and_then(toml::Value::as_array)
        .ok_or_else(|| invalid(&path.display().to_string(), "missing scenario steps"))?;
    steps.iter().try_fold(
        std::collections::BTreeSet::new(),
        |mut pairs, step| -> Result<_, CodegenError> {
            let service = step
                .get("service")
                .and_then(toml::Value::as_str)
                .or(default_service)
                .ok_or_else(|| invalid(&path.display().to_string(), "step has no service"))?;
            let operation = step
                .get("operation")
                .and_then(toml::Value::as_str)
                .ok_or_else(|| invalid(&path.display().to_string(), "step has no operation"))?;
            pairs.insert((service.to_owned(), operation.to_owned()));
            Ok(pairs)
        },
    )
}

fn discover_runtime(
    runtime: &RuntimeCatalog<'_>,
    models_dir: &Path,
    published: &std::collections::BTreeMap<String, PublishedSdk>,
    installs: &[SdkInstall],
) -> Result<Vec<ServiceModel>, CodegenError> {
    let groups = runtime.plans().iter().fold(
        std::collections::BTreeMap::<&str, Vec<&CallablePlan<'_>>>::new(),
        |mut groups, plan| {
            groups.entry(plan.service_name()).or_default().push(plan);
            groups
        },
    );
    groups
        .into_values()
        .map(|plans| {
            let plan = plans
                .first()
                .ok_or_else(|| invalid("catalog", "empty callable plan group"))?;
            let selections = plans
                .iter()
                .map(|plan| selection_for_plan(plan, Some(plan.excluded_members())))
                .collect::<Result<Vec<_>, _>>()?;
            build_service(plan.service(), &selections, models_dir, published, installs)
        })
        .collect()
}
fn selection_for_plan<'a>(
    plan: &CallablePlan<'a>,
    excluded_members: Option<inventory_core::record::MemberExclusions>,
) -> Result<OperationSelection<'a>, CodegenError> {
    let mut snapshot_ids = plan
        .resource_emissions()
        .iter()
        .filter_map(|emission| emission.tags().and_then(tag_root_id))
        .chain(match plan.purpose() {
            PlanPurpose::TagEndpoint(endpoint) => tag_root_id(&endpoint.tags),
            _ => None,
        })
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let mut completion_flag_id = plan
        .pagination()
        .truncated_path
        .as_ref()
        .and_then(|path| path.first().map(|id| id.value()));
    let wire_protocol = match plan.protocol() {
        RuntimeProtocol::AwsJson10 | RuntimeProtocol::AwsJson11 | RuntimeProtocol::RestJson1 => {
            Some("Json")
        }
        RuntimeProtocol::AwsQuery | RuntimeProtocol::Ec2Query => Some("QueryXml"),
        RuntimeProtocol::RestXml => Some("Xml"),
        RuntimeProtocol::RpcV2Cbor => None,
    };
    if wire_protocol.is_none() {
        snapshot_ids.clear();
        completion_flag_id = None;
    }
    Ok(OperationSelection {
        operation: plan.operation(),
        excluded_members,
        snapshot_source_ids: snapshot_ids,
        completion_flag_id,
        wire_protocol,
    })
}

fn tag_root_id(tags: &TagPlan) -> Option<u32> {
    match tags {
        TagPlan::List { path, .. } | TagPlan::Map { path } => {
            path.first().map(|id| id.value())
        }
        _ => None,
    }
}

fn published_sdks() -> Result<std::collections::BTreeMap<String, PublishedSdk>, CodegenError> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("published.tsv");
    let content = fs::read_to_string(&path).map_err(|source| io_error(&path, source))?;
    content
        .lines()
        .filter(|line| !line.trim().is_empty())
        .try_fold(std::collections::BTreeMap::new(), |mut entries, line| {
            let (service, remaining) = line
                .split_once('\t')
                .ok_or_else(|| invalid(path.to_string_lossy().as_ref(), "missing service"))?;
            let (package, version) = remaining
                .split_once('\t')
                .ok_or_else(|| invalid(service, "missing SDK version"))?;
            if service.is_empty()
                || package.is_empty()
                || version.is_empty()
                || version.contains('\t')
            {
                return Err(invalid(service, "malformed published SDK row"));
            }
            let published = PublishedSdk {
                package: package.to_owned(),
                version: version.to_owned(),
            };
            if entries.insert(service.to_owned(), published).is_some() {
                return Err(invalid(service, "duplicate published SDK mapping"));
            }
            Ok(entries)
        })
}

fn build_service(
    service: Service<'_>,
    selections: &[OperationSelection<'_>],
    models_dir: &Path,
    published: &std::collections::BTreeMap<String, PublishedSdk>,
    installs: &[SdkInstall],
) -> Result<ServiceModel, CodegenError> {
    build_service_models(service, selections, &[], models_dir, published, installs)?
        .0
        .ok_or_else(|| invalid("catalog", "cannot build an empty service model"))
}

fn build_service_models(
    service: Service<'_>,
    inventory: &[OperationSelection<'_>],
    harness: &[OperationSelection<'_>],
    models_dir: &Path,
    published: &std::collections::BTreeMap<String, PublishedSdk>,
    installs: &[SdkInstall],
) -> Result<(Option<ServiceModel>, Option<ServiceModel>), CodegenError> {
    if inventory.is_empty() && harness.is_empty() {
        return Ok((None, None));
    }
    let name = service.name()?.to_owned();
    let sdk = published
        .get(&name)
        .ok_or_else(|| invalid(&name, "published SDK mapping is missing"))?;
    let install = sdk_install(&name, sdk, installs)?;
    let model_path = model_path(models_dir, &name, service.version()?)?;
    let model = read_json(&model_path)?;
    let source = sdk_operations(&install.path)?;
    let build = |selections: &[OperationSelection<'_>]| {
        if selections.is_empty() {
            Ok(None)
        } else {
            build_model(service, selections, &install, &model, &model_path, &source).map(Some)
        }
    };
    Ok((build(inventory)?, build(harness)?))
}

fn sdk_install(
    service: &str,
    sdk: &PublishedSdk,
    installs: &[SdkInstall],
) -> Result<SdkInstall, CodegenError> {
    installs
        .iter()
        .find(|install| install.package == sdk.package && install.version == sdk.version)
        .cloned()
        .ok_or_else(|| CodegenError::MissingSdkCrate {
            service: service.to_owned(),
            package: format!("{}={}", sdk.package, sdk.version),
        })
}
fn model_path(models: &Path, service: &str, version: &str) -> Result<PathBuf, CodegenError> {
    let path = models
        .join(service)
        .join("service")
        .join(version)
        .join(format!("{service}-{version}.json"));
    if path.is_file() {
        Ok(path)
    } else {
        Err(CodegenError::MissingModel {
            service: service.to_owned(),
            path,
        })
    }
}

fn sdk_installs(registry: &Path) -> Result<Vec<SdkInstall>, CodegenError> {
    let paths = package_dirs(registry)?
        .into_iter()
        .chain(
            registry
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("aws-sdk-"))
                .then(|| registry.to_owned()),
        )
        .collect::<std::collections::BTreeSet<_>>();
    paths
        .into_iter()
        .map(|path| {
            let directory = path
                .file_name()
                .and_then(|name| name.to_str())
                .map_or("SDK crate", |name| name);
            let manifest = path.join("Cargo.toml");
            let contents =
                fs::read_to_string(&manifest).map_err(|source| io_error(&manifest, source))?;
            let package = package_name(&contents)
                .ok_or_else(|| invalid(directory, "Cargo.toml has no package name"))?;
            let version = package_version(&contents)
                .ok_or_else(|| invalid(&package, "Cargo.toml has no package version"))?;
            Ok(SdkInstall {
                crate_name: package.replace('-', "_"),
                package,
                version,
                path,
            })
        })
        .collect()
}

fn package_dirs(root: &Path) -> Result<Vec<PathBuf>, CodegenError> {
    let entries = fs::read_dir(root)
        .map_err(|source| io_error(root, source))?
        .map(|item| {
            item.map(|entry| entry.path())
                .map_err(|source| io_error(root, source))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(entries
        .into_iter()
        .filter(|path| {
            path.is_dir()
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("aws-sdk-"))
        })
        .collect())
}

fn package_name(manifest: &str) -> Option<String> {
    package_field(manifest, "name")
}

fn package_version(manifest: &str) -> Option<String> {
    package_field(manifest, "version")
}

fn package_field(manifest: &str, key: &str) -> Option<String> {
    let source = manifest.split_once("[package]")?.1;
    let package = source
        .split_once('[')
        .map_or(source, |(package, _)| package);
    package.lines().find_map(|line| {
        let (field, value) = line.trim().split_once('=')?;
        (field.trim() == key).then(|| value.trim().trim_matches('"').to_owned())
    })
}

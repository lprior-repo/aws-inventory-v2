mod cargo;
mod manifest;
mod service;

use std::path::PathBuf;

use crate::GeneratedFile;
use crate::model::{CodegenError, ServiceModel};

const SERVICES_PER_GROUP: usize = 5;

#[derive(Clone, Copy)]
struct GenerationTarget {
    root_path: &'static str,
    root_package: &'static str,
    group_package_prefix: &'static str,
    group_crate_prefix: &'static str,
}

const PRODUCTION_TARGET: GenerationTarget = GenerationTarget {
    root_path: "crates/sdk-services",
    root_package: "inventory-sdk-services",
    group_package_prefix: "inventory-sdk-services-group",
    group_crate_prefix: "inventory_sdk_services_group",
};

const HARNESS_TARGET: GenerationTarget = GenerationTarget {
    root_path: "crates/sdk-services-harness",
    root_package: "inventory-sdk-services-harness",
    group_package_prefix: "inventory-sdk-services-harness-group",
    group_crate_prefix: "inventory_sdk_services_harness_group",
};

pub fn generate(
    services: &[ServiceModel],
    field_registry_digest: [u8; 32],
) -> Result<Vec<GeneratedFile>, CodegenError> {
    generate_for_target(services, field_registry_digest, PRODUCTION_TARGET)
}

pub fn generate_harness(
    services: &[ServiceModel],
    field_registry_digest: [u8; 32],
) -> Result<Vec<GeneratedFile>, CodegenError> {
    generate_for_target(services, field_registry_digest, HARNESS_TARGET)
}

fn generate_for_target(
    services: &[ServiceModel],
    field_registry_digest: [u8; 32],
    target: GenerationTarget,
) -> Result<Vec<GeneratedFile>, CodegenError> {
    validate_services(services)?;
    let ordered =
        services
            .iter()
            .try_fold(std::collections::BTreeMap::new(), |mut ordered, service| {
                if ordered
                    .insert(service.catalog_name.as_str(), service)
                    .is_some()
                {
                    Err(CodegenError::InvalidModel {
                        service: service.catalog_name.clone(),
                        detail: "duplicate service in dispatch input".to_owned(),
                    })
                } else {
                    Ok(ordered)
                }
            })?;
    let sorted = ordered.into_values().collect::<Vec<_>>();
    let groups = sorted
        .chunks(SERVICES_PER_GROUP)
        .enumerate()
        .map(|(index, group)| {
            let group_name = format!("{}-{index:02}", target.group_package_prefix);
            group_files(&group_name, group)
        })
        .collect::<Result<Vec<_>, CodegenError>>()?;
    Ok(groups
        .into_iter()
        .flatten()
        .chain([
            GeneratedFile {
                path: PathBuf::from(format!("{}/Cargo.toml", target.root_path)),
                contents: cargo::services_manifest(
                    sorted.len(),
                    target.root_package,
                    target.group_package_prefix,
                ),
            },
            GeneratedFile {
                path: PathBuf::from(format!("{}/src/lib.rs", target.root_path)),
                contents: service::root_source(
                    &sorted,
                    field_registry_digest,
                    target.group_crate_prefix,
                ),
            },
            GeneratedFile {
                path: PathBuf::from(format!("{}/dispatch-manifest.tsv", target.root_path)),
                contents: manifest::render(&sorted)?,
            },
        ])
        .collect())
}

fn validate_services(services: &[ServiceModel]) -> Result<(), CodegenError> {
    let mut module_names = std::collections::BTreeSet::new();
    services.iter().try_for_each(|service| {
        if module_names.insert(service.sdk_module.as_str()) {
            Ok(())
        } else {
            Err(CodegenError::InvalidModel {
                service: service.catalog_name.clone(),
                detail: format!("duplicate service module {:?}", service.sdk_module),
            })
        }
    })
}

fn group_files(
    group_name: &str,
    services: &[&ServiceModel],
) -> Result<Vec<GeneratedFile>, CodegenError> {
    let group_path = format!("crates/{group_name}");
    let generated_services = services
        .iter()
        .map(|service| service::service_files(service, &group_path))
        .collect::<Result<Vec<_>, CodegenError>>()?
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    Ok(vec![
        GeneratedFile {
            path: PathBuf::from(format!("{group_path}/Cargo.toml")),
            contents: cargo::group_manifest(group_name, services)?,
        },
        GeneratedFile {
            path: PathBuf::from(format!("{group_path}/src/lib.rs")),
            contents: service::group_source(services),
        },
    ]
    .into_iter()
    .chain(generated_services)
    .collect())
}

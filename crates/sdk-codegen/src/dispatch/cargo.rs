use std::collections::BTreeMap;

use crate::model::{CodegenError, ServiceModel};

pub(super) fn services_manifest(
    service_count: usize,
    root_package: &str,
    group_package_prefix: &str,
) -> String {
    let group_count = service_count.div_ceil(5);
    let mut manifest = format!(
        "[package]\nname = \"{root_package}\"\nversion.workspace = true\nedition.workspace = true\nlicense.workspace = true\nrust-version.workspace = true\n\n[dependencies]\ninventory-core.workspace = true\ninventory-sdk-runtime = {{ path = \"../sdk-runtime\" }}\n"
    );
    (0..group_count).for_each(|index| {
        let package = format!("{group_package_prefix}-{index:02}");
        manifest.push_str(&format!("{package} = {{ path = \"../{package}\" }}\n"));
    });
    manifest.push_str("\n[lints]\nworkspace = true\n");
    manifest
}

pub(super) fn group_manifest(
    group_name: &str,
    services: &[&ServiceModel],
) -> Result<String, CodegenError> {
    let versions = services.iter().try_fold(
        BTreeMap::<String, String>::new(),
        |mut versions, service| {
            let version =
                service
                    .sdk_version
                    .as_deref()
                    .ok_or_else(|| CodegenError::InvalidModel {
                        service: service.catalog_name.clone(),
                        detail: "exact AWS SDK version is required for dispatch generation"
                            .to_owned(),
                    })?;
            let requirement = format!("={version}");
            match versions.get(&service.sdk_package) {
                Some(existing) if existing != &requirement => Err(CodegenError::InvalidModel {
                    service: service.catalog_name.clone(),
                    detail: format!(
                        "conflicting dependency versions for {}",
                        service.sdk_package
                    ),
                }),
                Some(_) => Ok(versions),
                None => {
                    versions.insert(service.sdk_package.clone(), requirement);
                    Ok(versions)
                }
            }
        },
    )?;
    let mut manifest = format!(
        "[package]\nname = \"{group_name}\"\nversion.workspace = true\nedition.workspace = true\nlicense.workspace = true\nrust-version.workspace = true\n\n[dependencies]\ninventory-core.workspace = true\ninventory-sdk-runtime = {{ path = \"../sdk-runtime\" }}\naws-smithy-types = \"1\"\nnum-traits = \"0.2\"\n"
    );
    versions.iter().for_each(|(package, version)| {
        manifest.push_str(&format!(
            "{package} = {{ version = \"{version}\", default-features = false, features = [\"rt-tokio\", \"rustls\"] }}\n"
        ));
    });
    manifest.push_str("\n[lints]\nworkspace = true\n");
    Ok(manifest)
}

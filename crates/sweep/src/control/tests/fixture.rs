#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use super::*;
use catalog_tool::{endpoints, kind_map, overlay, runtime_catalog, smithy};
use std::path::Path;

const SERVICES: &[(&str, &str, &[&str])] = &[
    ("sts", "2011-06-15", &["GetCallerIdentity"]),
    ("ec2", "2016-11-15", &["DescribeRegions"]),
    ("sqs", "2012-11-05", &["ListQueues"]),
];

fn selected_policy(
    embedded: &[overlay::ServiceOverlay],
    service: &str,
    operations: &[&str],
) -> TestResult<overlay::ServiceOverlay> {
    let source = embedded
        .iter()
        .find(|policy| policy.service() == service)
        .ok_or("generated service policy absent")?;
    let selected = operations
        .iter()
        .map(|operation| {
            let key = overlay::OperationName::new(operation)?;
            Ok((
                *operation,
                source
                    .operations()
                    .get(&key)
                    .ok_or("generated operation policy absent")?
                    .clone(),
            ))
        })
        .collect::<TestResult<Vec<_>>>()?;
    Ok(overlay::ServiceOverlay::new(service, selected)?)
}

pub(super) fn catalog(root: &Path, unused: bool) -> TestResult<Vec<u8>> {
    catalog_with(root, unused)
}

pub(super) fn fanout_catalog(root: &Path) -> TestResult<Vec<u8>> {
    catalog_with(root, true)
}

fn catalog_with(root: &Path, unused: bool) -> TestResult<Vec<u8>> {
    let source = root.join("source");
    let embedded = overlay::embedded()?;
    let mut policies = Vec::new();
    for &(service, date, operations) in SERVICES {
        let inner_operations = if service == "sqs" && unused {
            &["ListQueues", "GetQueueAttributes", "GetQueueUrl"][..]
        } else if service == "sqs" {
            &["ListQueues", "GetQueueAttributes"][..]
        } else {
            operations
        };
        crate::pinned_model::install(&source.join("models"), service, date, inner_operations)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        policies.push(selected_policy(&embedded, service, inner_operations)?);
    }
    let checked = overlay::check_policies(
        &source,
        &policies,
        &catalog_tool::classes::DenyList::builtin(),
    )?;
    let registry = smithy::Registry::parse(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/field-ids.txt"
    )))?;
    let base = smithy::build_catalog(&source, &registry, "control-contract")?;
    let kinds = kind_map::embedded(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/cloudcontrol-universal.json"
    )))?;
    Ok(runtime_catalog::augment(
        &base,
        &checked,
        &kinds,
        &endpoints::verified_endpoints(&source)?,
    )?)
}

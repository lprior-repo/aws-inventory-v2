use super::*;
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{AccountId, DiscoveryContext, Region, RegionId},
};
use serde_json::{Value as Json, json};
use std::error::Error;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn runtime_catalog() -> TestResult<RuntimeCatalog<'static>> {
    let bytes = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ));
    Ok(RuntimeCatalog::from_bytes(bytes)?)
}

fn converted_rows(catalog: &RuntimeCatalog<'_>, body: &Json) -> TestResult<Vec<Record>> {
    let plan = catalog
        .lookup("ec2", "DescribeInstances")
        .ok_or("DescribeInstances plan missing")?;
    let fields = crate::sdk_test_support::production_fields()?;
    let response = crate::sdk_test_support::record_from_json(&fields, body)?;
    Ok(record::item_records(&response, plan.items())?)
}

fn references_for(
    catalog: &RuntimeCatalog<'_>,
    rows: &[Record],
) -> TestResult<Vec<inventory_core::inventory::UnresolvedReference>> {
    let plan = catalog
        .lookup("ec2", "DescribeInstances")
        .ok_or("DescribeInstances plan missing")?;
    let account = AccountId::parse("123456789012")?;
    let home = RegionId::parse("us-east-1")?;
    let region = Region::Regional(home.clone());
    let request = Record::encode(&Value::Map(std::collections::BTreeMap::new()))?;
    let contexts = rows
        .iter()
        .map(|_| DiscoveryContext::empty())
        .collect::<Vec<_>>();
    let identities = super::super::identities(
        IdentityScope {
            catalog,
            identity_context: record::IdentityContext {
                account: &account,
                region: &home,
            },
            plan,
            region: &region,
            request: &request,
        },
        rows,
        &contexts,
    )?;
    Ok(super::super::references(
        &ReferenceScope {
            catalog,
            plan,
            home: &home,
            request: &request,
            parent: None,
        },
        rows,
        &identities,
    )?)
}

fn attachment_pairs(
    references: &[inventory_core::inventory::UnresolvedReference],
) -> Vec<(String, String)> {
    references
        .iter()
        .filter(|reference| reference.relation.as_str() == "attached-to")
        .map(|reference| {
            (
                reference.from.id.as_str().to_owned(),
                reference.target.value().as_str().to_owned(),
            )
        })
        .collect()
}

fn positive_response() -> Json {
    json!({
        "Reservations": [{
            "OwnerId": "123456789012",
            "Instances": [
                {
                    "InstanceId": "i-zero",
                    "BlockDeviceMappings": [],
                    "Tags": [{"Key": "VolumeId", "Value": "vol-tag-decoy"}]
                },
                {
                    "InstanceId": "i-missing",
                    "Tags": [{"Key": "VolumeId", "Value": "vol-missing-decoy"}]
                },
                {
                    "InstanceId": "i-one",
                    "BlockDeviceMappings": [{
                        "DeviceName": "/dev/sda1",
                        "Ebs": {"VolumeId": "vol-one", "Status": "attached"}
                    }],
                    "Tags": [{"Key": "VolumeId", "Value": "vol-neighbor-decoy"}]
                },
                {
                    "InstanceId": "i-many",
                    "BlockDeviceMappings": [
                        {"DeviceName": "/dev/sdb", "Ebs": {"VolumeId": "vol-two"}},
                        {"DeviceName": "/dev/sdc", "Ebs": {"VolumeId": "vol-three"}},
                        {"DeviceName": "/dev/sdd", "VolumeId": "vol-top-level-decoy"},
                        {"DeviceName": "/dev/sde", "Ebs": {"Status": "attached"}}
                    ],
                    "Tags": [{"Key": "VolumeId", "Value": "vol-other-list-decoy"}]
                }
            ]
        }]
    })
}

#[test]
fn given_real_describe_instances_rows_when_nested_volume_ids_are_collected_then_each_attachment_is_preserved()
-> TestResult {
    let catalog = runtime_catalog()?;
    let rows = converted_rows(&catalog, &positive_response())?;
    assert_eq!(rows.len(), 4);
    let references = references_for(&catalog, &rows)?;
    let attachments = references
        .iter()
        .filter(|reference| reference.relation.as_str() == "attached-to")
        .collect::<Vec<_>>();
    assert_eq!(
        attachment_pairs(&references),
        [
            ("i-one".to_owned(), "vol-one".to_owned()),
            ("i-many".to_owned(), "vol-two".to_owned()),
            ("i-many".to_owned(), "vol-three".to_owned()),
        ]
    );
    assert!(attachments.iter().all(|reference| {
        reference.source == inventory_core::inventory::EdgeSource::ReviewedRule
            && reference.target.kind().as_str() == "AWS::EC2::Volume"
    }));
    Ok(())
}

#[test]
fn given_malformed_block_device_mapping_when_references_are_built_then_the_page_fails_closed()
-> TestResult {
    let catalog = runtime_catalog()?;
    let rows = converted_rows(
        &catalog,
        &json!({
            "Reservations": [{
                "OwnerId": "123456789012",
                "Instances": [{
                    "InstanceId": "i-malformed",
                    "BlockDeviceMappings": ["not-a-structure"]
                }]
            }]
        }),
    )?;
    assert_eq!(rows.len(), 1);
    let error = references_for(&catalog, &rows)
        .err()
        .ok_or("malformed block mapping unexpectedly succeeded")?;
    assert!(matches!(
        error.downcast_ref::<crate::SweepError>(),
        Some(crate::SweepError::Operation(
            "relationship source list element is not modeled structure"
        ))
    ));
    Ok(())
}

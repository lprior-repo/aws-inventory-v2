use super::*;
use inventory_core::inventory::{AccountId, OperationId, RegionId, ServiceId};

const CASES: &[(&str, &str, &str, &[&str])] = &[
    (
        "bedrock-agentcore-control",
        "ListCapacityProviders",
        "us-west-1",
        &["sa-east-1"],
    ),
    (
        "bedrock-agentcore-control",
        "ListMemories",
        "sa-east-1",
        &["us-west-1"],
    ),
    (
        "elb-proxy",
        "ListProxies",
        "ap-northeast-1",
        &[
            "ap-northeast-2",
            "ap-northeast-3",
            "ca-central-1",
            "eu-west-2",
            "sa-east-1",
        ],
    ),
    (
        "eventbridgev2",
        "ListEventBuses",
        "eu-west-1",
        &["eu-west-2"],
    ),
    (
        "eventbridgev2",
        "ListEventSources",
        "eu-west-1",
        &["eu-west-2"],
    ),
    (
        "eventbridgev2",
        "ListSubscribers",
        "eu-west-1",
        &["eu-west-2"],
    ),
    ("cloudwatch-events", "ListEventBuses", "eu-west-2", &[]),
    (
        "glue",
        "DescribeIntegrations",
        "us-gov-west-1",
        &["ap-northeast-3", "eu-west-3", "us-west-1"],
    ),
    ("glue", "GetDatabases", "us-west-1", &[]),
    (
        "observabilityadmin",
        "ListDatasetIntegrations",
        "sa-east-1",
        &[
            "ap-northeast-2",
            "ap-northeast-3",
            "eu-north-1",
            "eu-west-3",
            "us-west-1",
        ],
    ),
    (
        "observabilityadmin",
        "ListCentralizationRulesForOrganization",
        "eu-north-1",
        &[],
    ),
    (
        "rekognition",
        "DescribeProjects",
        "us-east-2",
        &["ca-central-1", "sa-east-1", "us-west-1"],
    ),
    (
        "rekognition",
        "ListMediaAnalysisJobs",
        "us-east-2",
        &["ca-central-1", "sa-east-1", "us-west-1"],
    ),
    (
        "rekognition",
        "ListStreamProcessors",
        "us-west-2",
        &["ca-central-1", "il-central-1"],
    ),
    ("rekognition", "ListCollections", "ca-central-1", &[]),
    ("rekognition", "ListCollections", "il-central-1", &[]),
    (
        "s3-control",
        "ListStorageLensConfigurations",
        "ap-northeast-1",
        &["ap-northeast-3"],
    ),
    ("s3-control", "ListAccessPoints", "ap-northeast-3", &[]),
];

#[test]
fn regional_inventory_keeps_sibling_features_and_supported_pairs_collectable()
-> Result<(), Box<dyn std::error::Error>> {
    let account = AccountId::parse("123456789012")?;
    for &(service, operation, available, unavailable) in CASES {
        for (region, excluded) in std::iter::once((available, false))
            .chain(unavailable.iter().map(|&region| (region, true)))
        {
            let scope = ScopeKey::new(
                account.clone(),
                Region::Regional(RegionId::parse(region)?),
                ServiceId::parse(service)?,
                OperationId::parse(operation)?,
                None,
            )?;
            assert_eq!(
                unavailable_pair(&scope),
                excluded,
                "{service}:{operation}:{region}"
            );
        }
    }
    Ok(())
}

#[test]
fn registry_publishers_follow_the_registry_region_table() {
    let service = "agent-registry-control";
    for op in [
        "ListRegistries",
        "ListPublishers",
        "ListPublisherAssociations",
    ] {
        for region in [
            "ap-northeast-1",
            "ap-southeast-2",
            "ca-central-1",
            "eu-central-1",
            "eu-west-1",
            "eu-west-2",
            "us-east-1",
            "us-east-2",
            "us-gov-west-1",
            "us-west-2",
        ] {
            assert!(
                !feature_unavailable(service, op, region),
                "{op} in {region}"
            );
        }
        for region in [
            "ap-northeast-2",
            "ap-south-1",
            "ap-southeast-1",
            "eu-north-1",
            "sa-east-1",
            "eu-west-3",
            "us-west-1",
            "ap-northeast-3",
        ] {
            assert!(feature_unavailable(service, op, region), "{op} in {region}");
        }
    }
    assert!(!feature_unavailable(
        "unmapped-service",
        "ListPublishers",
        "sa-east-1"
    ));
    assert!(!feature_unavailable(
        service,
        "UnknownOperation",
        "sa-east-1"
    ));
}

#[test]
fn supply_chain_instance_discovery_checks_the_reviewed_operation_only() {
    for region in [
        "ap-southeast-2",
        "eu-central-1",
        "eu-west-1",
        "us-east-1",
        "us-west-2",
    ] {
        assert!(
            !feature_unavailable("supplychain", "ListInstances", region),
            "{region}"
        );
    }
    for region in ["ap-northeast-2", "eu-west-2", "us-east-2"] {
        assert!(feature_unavailable("supplychain", "ListInstances", region));
        assert!(!feature_unavailable(
            "supplychain",
            "ListDataLakeNamespaces",
            region
        ));
        assert!(!feature_unavailable("connect", "ListInstances", region));
    }
}

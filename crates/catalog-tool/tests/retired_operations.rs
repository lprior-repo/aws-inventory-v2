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

use inventory_core::catalog::runtime::{ReviewDisposition, RuntimeCatalog};

#[test]
fn retired_aws_operations_are_not_scheduled_and_live_replacements_remain_callable()
-> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    for (service, operation) in [
        ("bedrock-agentcore-control", "ListRegistries"),
        ("chime", "ListAccounts"),
        ("cloudhsm", "ListHapgs"),
        (
            "database-migration-service",
            "DescribeFleetAdvisorCollectors",
        ),
        ("greengrass", "ListCoreDefinitions"),
        ("greengrass", "ListCoreDefinitionVersions"),
        ("greengrass", "GetCoreDefinitionVersion"),
        ("inspector", "ListAssessmentTargets"),
        ("lex-model-building-service", "GetBots"),
        ("pinpoint", "GetRecommenderConfigurations"),
        ("sagemaker", "ListEdgeDeploymentPlans"),
        ("voice-id", "ListDomains"),
        ("voice-id", "DescribeDomain"),
    ] {
        assert!(
            catalog.decisions().iter().any(|decision| {
                decision.service == service
                    && decision.operation == operation
                    && matches!(decision.disposition, ReviewDisposition::Deferred { .. })
            }),
            "{service}/{operation} must retain an explicit non-callable disposition"
        );
        assert!(
            catalog.lookup(service, operation).is_none(),
            "{service}/{operation} is retired"
        );
    }
    for (service, operation) in [
        ("agent-registry-control", "ListRegistries"),
        ("chime-sdk-voice", "ListVoiceConnectors"),
        ("cloudhsm-v2", "DescribeClusters"),
        ("greengrassv2", "ListComponents"),
        ("inspector2", "ListFilters"),
        ("pinpoint", "GetApps"),
        ("pinpoint-email", "ListConfigurationSets"),
        ("sagemaker", "ListModels"),
        ("sesv2", "ListEmailIdentities"),
    ] {
        assert!(
            catalog.lookup(service, operation).is_some(),
            "{service}/{operation} must remain callable"
        );
    }
    Ok(())
}

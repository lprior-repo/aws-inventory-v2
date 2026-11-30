use super::{NameError, ServiceOverlay};
use crate::overlay::{OperationName, OperationOverlay};

const REVIEW_REASON: &str = "New Smithy operation is deferred pending review of read-only semantics, sensitive output, safe request bindings, resource identity, and scope. No AWS call is authorized until a complete reviewed plan exists.";

const OPERATIONS: &[(&str, &str)] = &[
    ("agent-registry-control", "GetPublisher"),
    ("agent-registry-control", "ListPublisherAssociations"),
    ("bcm-pricing-calculator", "GetUsageLinesEstimatedCost"),
    ("bedrock-agentcore-control", "GetAgentInsightStore"),
    ("bedrock-agentcore-control", "ListAgentInsightStores"),
    ("bedrock-agentcore", "GetAgentInsight"),
    ("bedrock-agentcore", "GetDatasetGeneration"),
    ("bedrock-agentcore", "ListAgentInsights"),
    ("bedrock-agentcore", "ListDatasetGenerations"),
    ("bedrock", "GetAccountDataRetentionStorage"),
    ("bedrock", "GetOrganizationDataRetentionStorage"),
    ("bedrock", "GetProject"),
    ("bedrock", "GetProjectDataRetentionStorage"),
    ("bedrock", "GetTrustedAccessProgram"),
    ("bedrock", "GetTrustedAccessProgramAccountEnrollment"),
    ("bedrock", "GetTrustedAccessProgramOrganizationEnrollment"),
    ("bedrock", "GetTrustedAccessProgramProjectEnrollment"),
    ("bedrock", "ListProjects"),
    ("bedrock", "ListTrustedAccessPrograms"),
    ("cognito-identity-provider", "DescribeCIMDPolicy"),
    ("cognito-identity-provider", "DescribePointInTimeRecovery"),
    ("cognito-identity-provider", "GetDerivedToken"),
    ("cognito-identity-provider", "ListCIMDPolicies"),
    ("cognito-identity-provider", "ListClientMetadataURLs"),
    ("cognito-identity-provider", "ListPointInTimeRecoveries"),
    (
        "compute-optimizer-automation",
        "ListOrganizationEnrollmentConfigurations",
    ),
    ("compute-optimizer-automation", "ListOrganizationalUnits"),
    ("connecthealth", "GetDataset"),
    ("connecthealth", "GetMedicalCodingJob"),
    ("connecthealth", "ListDatasets"),
    ("devops-agent", "GetChat"),
    ("ec2", "DescribeSecondaryNetworkAclAssociations"),
    ("ec2", "DescribeSecondaryNetworkAclEntries"),
    ("ec2", "DescribeSecondaryNetworkAcls"),
    ("ec2", "DescribeTransitGatewayNetworkFunctionAttachments"),
    (
        "ec2",
        "DescribeVirtualEdgeNetworkGatewayAllowedAdvertisements",
    ),
    (
        "ec2",
        "DescribeVirtualEdgeNetworkGatewayRouteTableAssociations",
    ),
    ("ec2", "DescribeVirtualEdgeNetworkGatewayRouteTableFib"),
    ("ec2", "DescribeVirtualEdgeNetworkGatewayRouteTableRib"),
    ("ec2", "DescribeVirtualEdgeNetworkGatewayRouteTables"),
    ("ec2", "DescribeVirtualEdgeNetworkGatewayRoutes"),
    ("ec2", "DescribeVirtualEdgeNetworkGateways"),
    ("ec2", "DescribeVirtualEdgeNetworkRouteServerPeers"),
    ("elementalinference", "GetQuestionSet"),
    ("elementalinference", "ListFunctions"),
    ("elementalinference", "ListQuestionSetVersions"),
    ("elementalinference", "ListQuestionSets"),
    ("emr", "GetSystemTablesConfiguration"),
    ("fsx", "DescribeClusterPeers"),
    ("fsx", "DescribeSnapmirrorPolicies"),
    ("fsx", "DescribeSnapmirrorRelationships"),
    ("fsx", "DescribeSnapshotPolicies"),
    ("fsx", "DescribeStorageVirtualMachinePeers"),
];

pub(super) fn apply(overlays: &mut [ServiceOverlay]) -> Result<(), NameError> {
    OPERATIONS
        .iter()
        .try_for_each(|(service_name, operation_name)| {
            let service = overlays
                .iter_mut()
                .find(|overlay| overlay.service() == *service_name)
                .ok_or_else(|| NameError {
                    value: (*service_name).to_owned(),
                })?;
            let operation = OperationName::new(operation_name)?;
            if service.operations.contains_key(&operation) {
                return Err(NameError {
                    value: format!("{service_name}/{operation_name}"),
                });
            }
            service.operations.insert(
                operation,
                OperationOverlay {
                    class: Some(crate::overlay::OverlayClass::Defer),
                    defer_reason: Some(REVIEW_REASON.to_owned()),
                    ..OperationOverlay::default()
                },
            );
            Ok(())
        })
}

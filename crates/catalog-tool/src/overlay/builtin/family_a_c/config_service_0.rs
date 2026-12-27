use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        arn_listing(
            "DescribeAggregationAuthorizations",
            "AggregationAuthorizations",
            "AggregationAuthorizationArn",
            "NextToken",
        )?,
        arn_listing(
            "DescribeConfigRuleEvaluationStatus",
            "ConfigRulesEvaluationStatus",
            "ConfigRuleArn",
            "NextToken",
        )?,
        arn_listing(
            "DescribeConfigRules",
            "ConfigRules",
            "ConfigRuleArn",
            "NextToken",
        )?,
        arn_listing(
            "DescribeConfigurationAggregators",
            "ConfigurationAggregators",
            "ConfigurationAggregatorArn",
            "NextToken",
        )?,
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeConfigurationRecorderStatus",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..super::regional_arn("ConfigurationRecordersStatus", "arn", None)?
            },
        ),
        (
            "DescribeConfigurationRecorders",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..super::regional_arn("ConfigurationRecorders", "arn", None)?
            },
        ),
        arn_listing(
            "DescribeConformancePackStatus",
            "ConformancePackStatusDetails",
            "ConformancePackArn",
            "NextToken",
        )?,
        arn_listing(
            "DescribeConformancePacks",
            "ConformancePackDetails",
            "ConformancePackArn",
            "NextToken",
        )?,
        (
            "DescribeDeliveryChannels",
            OperationOverlay {
                queryable: vec![path("name")?],
                ..read(
                    "DeliveryChannels",
                    Identity::Key(vec![path("name")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        arn_listing(
            "DescribeOrganizationConfigRules",
            "OrganizationConfigRules",
            "OrganizationConfigRuleArn",
            "NextToken",
        )?,
        arn_listing(
            "DescribeOrganizationConformancePacks",
            "OrganizationConformancePacks",
            "OrganizationConformancePackArn",
            "NextToken",
        )?,
        key_listing(
            "DescribeRetentionConfigurations",
            "RetentionConfigurations",
            "Name",
            "NextToken",
        )?,
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        arn_listing(
            "ListConfigurationRecorders",
            "ConfigurationRecorderSummaries",
            "arn",
            "NextToken",
        )?,
        arn_listing("ListConnectors", "ConnectorSummaries", "arn", "NextToken")?,
        key_listing(
            "ListResourceEvaluations",
            "ResourceEvaluations",
            "ResourceEvaluationId",
            "NextToken",
        )?,
        arn_listing(
            "ListStoredQueries",
            "StoredQueryMetadata",
            "QueryArn",
            "NextToken",
        )?,
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateResourceTypes",
    "BatchGetAggregateResourceConfig",
    "BatchGetResourceConfig",
    "DeleteAggregationAuthorization",
    "DeleteConfigRule",
    "DeleteConfigurationAggregator",
    "DeleteConfigurationRecorder",
    "DeleteConformancePack",
    "DeleteConnector",
    "DeleteDeliveryChannel",
    "DeleteEvaluationResults",
    "DeleteOrganizationConfigRule",
    "DeleteOrganizationConformancePack",
    "DeletePendingAggregationRequest",
    "DeleteRemediationConfiguration",
    "DeleteRemediationExceptions",
    "DeleteResourceConfig",
    "DeleteRetentionConfiguration",
    "DeleteStoredQuery",
    "DeliverConfigSnapshot",
    "DescribeAggregateComplianceByConfigRules",
    "DescribeAggregateComplianceByConformancePacks",
    "DescribeConfigurationAggregatorSourcesStatus",
    "DescribeConformancePackCompliance",
    "DescribeRemediationConfigurations",
    "DescribeRemediationExceptions",
    "DescribeRemediationExecutionStatus",
    "DisassociateResourceTypes",
    "GetAggregateComplianceDetailsByConfigRule",
    "GetAggregateConfigRuleComplianceSummary",
    "GetAggregateConformancePackComplianceSummary",
    "GetAggregateDiscoveredResourceCounts",
    "GetAggregateResourceConfig",
    "GetComplianceDetailsByConfigRule",
    "GetConformancePackComplianceDetails",
    "GetConformancePackComplianceSummary",
    "GetConnector",
    "GetOrganizationConfigRuleDetailedStatus",
    "GetOrganizationConformancePackDetailedStatus",
    "GetOrganizationCustomRulePolicy",
    "GetResourceEvaluationSummary",
    "GetStoredQuery",
    "ListAggregateDiscoveredResources",
    "ListDiscoveredResources",
    "ListTagsForResource",
    "PutAggregationAuthorization",
    "PutConfigRule",
    "PutConfigurationAggregator",
    "PutConfigurationRecorder",
    "PutConformancePack",
    "PutConnector",
    "PutDeliveryChannel",
    "PutEvaluations",
    "PutExternalEvaluation",
    "PutOrganizationConfigRule",
    "PutOrganizationConformancePack",
    "PutRemediationConfigurations",
    "PutRemediationExceptions",
    "PutResourceConfig",
    "PutRetentionConfiguration",
    "PutStoredQuery",
    "SelectAggregateResourceConfig",
    "SelectResourceConfig",
    "StartConfigurationRecorder",
    "StartRemediationExecution",
    "StartResourceEvaluation",
    "StopConfigurationRecorder",
    "UntagResource",
];

reviewed_deferrals! {
    "DeleteServiceLinkedConfigurationRecorder" => Output("Arn, Name", "Deletes an existing service-linked configuration recorder. This operation does not delete the configuration information that was previously recorded. You will be able to access the previously recorded information by using the…"),
    "DescribeComplianceByConfigRule" => Output("ComplianceByConfigRules", "Indicates whether the specified Config rules are compliant. If a rule is noncompliant, this operation returns the number of Amazon Web Services resources that do not comply with the rule. A rule is compliant if all of the…"),
    "DescribeComplianceByResource" => Output("ComplianceByResources", "Indicates whether the specified Amazon Web Services resources are compliant. If a resource is noncompliant, this operation returns the number of Config rules that the resource does not comply with. A resource is compliant if it…"),
    "DescribeDeliveryChannelStatus" => Output("DeliveryChannelsStatus", "Returns the current status of the specified delivery channel. If a delivery channel is not specified, this operation returns the current status of all delivery channels associated with the account. Currently, you can specify only…"),
    "DescribeOrganizationConfigRuleStatuses" => Output("OrganizationConfigRuleStatuses", "Provides organization Config rule deployment status for an organization. The status is not considered successful until organization Config rule is successfully deployed in all the member accounts with an exception of excluded…"),
    "DescribeOrganizationConformancePackStatuses" => Output("OrganizationConformancePackStatuses", "Provides organization conformance pack deployment status for an organization. The status is not considered successful until organization conformance pack is successfully deployed in all the member accounts with an exception of…"),
    "DescribePendingAggregationRequests" => Output("PendingAggregationRequests", "Returns a list of all pending aggregation requests."),
    "GetComplianceDetailsByResource" => Output("EvaluationResults", "Returns the evaluation results for the specified Amazon Web Services resource. The results indicate which Config rules were used to evaluate the resource, when each rule was last invoked, and whether the resource complies with…"),
    "GetComplianceSummaryByConfigRule" => Output("ComplianceSummary", "Returns the number of Config rules that are compliant and noncompliant, up to a maximum of 25 for each."),
    "GetComplianceSummaryByResourceType" => Output("ComplianceSummariesByResourceType", "Returns the number of resources that are compliant and the number that are noncompliant. You can specify one or more resource types to get these numbers for each resource type. The maximum number returned is 100."),
    "GetCustomRulePolicy" => Output("PolicyText", "Returns the policy definition containing the logic for your Config Custom Policy rule."),
    "GetDiscoveredResourceCounts" => Output("totalDiscoveredResources, resourceCounts", "Returns the resource types, the number of each resource type, and the total number of resources that Config is recording in this region for your Amazon Web Services account. Example Config is recording three resource types in the…"),
    "GetResourceConfigHistory" => Requires(&["resourceType", "resourceId"], "For accurate reporting on the compliance status, you must record the AWS::Config::ResourceCompliance resource type. For more information, see Recording Amazon Web Services Resources in the Config Resources Developer Guide .…"),
    "ListConformancePackComplianceScores" => Output("ConformancePackComplianceScores", "Returns a list of conformance pack compliance scores. A compliance score is the percentage of the number of compliant rule-resource combinations in a conformance pack compared to the number of total possible rule-resource…"),
    "PutServiceLinkedConfigurationRecorder" => Requires(&["ServicePrincipal"], "Creates a service-linked configuration recorder that is linked to a specific Amazon Web Services service based on the ServicePrincipal you specify. The configuration recorder's name , recordingGroup , recordingMode , and…"),
    "PutThirdPartyServiceLinkedConfigurationRecorder" => Requires(&["ServicePrincipal", "ConnectorArn", "ScopeConfiguration"], "Creates or updates a service-linked configuration recorder that is linked to a third-party cloud service provider based on the ConnectorArn you specify. The configuration recorder's name , recordingGroup , recordingMode , and…"),
    "StartConfigRulesEvaluation" => Output("not an inventory record", "Runs an on-demand evaluation for the specified Config rules against the last known configuration state of the resources. Use StartConfigRulesEvaluation when you want to test that a rule you updated is working as expected.…"),
    "TagResource" => Requires(&["ResourceArn", "Tags"], "Associates the specified tags to a resource with the specified ResourceArn . If existing tags on a resource are not specified in the request parameters, they are not changed. If existing tags are specified, however, then their…"),
}

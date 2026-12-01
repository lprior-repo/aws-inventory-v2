use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DeleteServiceLinkedConfigurationRecorder",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Arn, Name; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Deletes an existing service-linked configuration recorder. This operation does not delete the configuration information that was previously recorded. You will be able to access the previously recorded information by using the…",
            ),
        ),
        (
            "DescribeAggregationAuthorizations",
            OperationOverlay {
                queryable: vec![path("AggregationAuthorizationArn")?],
                ..read(
                    "AggregationAuthorizations",
                    Identity::Arn(path("AggregationAuthorizationArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeComplianceByConfigRule",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ComplianceByConfigRules; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Indicates whether the specified Config rules are compliant. If a rule is noncompliant, this operation returns the number of Amazon Web Services resources that do not comply with the rule. A rule is compliant if all of the…",
            ),
        ),
        (
            "DescribeComplianceByResource",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ComplianceByResources; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Indicates whether the specified Amazon Web Services resources are compliant. If a resource is noncompliant, this operation returns the number of Config rules that the resource does not comply with. A resource is compliant if it…",
            ),
        ),
        (
            "DescribeConfigRuleEvaluationStatus",
            OperationOverlay {
                queryable: vec![path("ConfigRuleArn")?],
                ..read(
                    "ConfigRulesEvaluationStatus",
                    Identity::Arn(path("ConfigRuleArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeConfigRules",
            OperationOverlay {
                queryable: vec![path("ConfigRuleArn")?],
                ..read(
                    "ConfigRules",
                    Identity::Arn(path("ConfigRuleArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeConfigurationAggregators",
            OperationOverlay {
                queryable: vec![path("ConfigurationAggregatorArn")?],
                ..read(
                    "ConfigurationAggregators",
                    Identity::Arn(path("ConfigurationAggregatorArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeConfigurationRecorderStatus",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "ConfigurationRecordersStatus",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DescribeConfigurationRecorders",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "ConfigurationRecorders",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DescribeConformancePackStatus",
            OperationOverlay {
                queryable: vec![path("ConformancePackArn")?],
                ..read(
                    "ConformancePackStatusDetails",
                    Identity::Arn(path("ConformancePackArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeConformancePacks",
            OperationOverlay {
                queryable: vec![path("ConformancePackArn")?],
                ..read(
                    "ConformancePackDetails",
                    Identity::Arn(path("ConformancePackArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeDeliveryChannelStatus",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is DeliveryChannelsStatus; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns the current status of the specified delivery channel. If a delivery channel is not specified, this operation returns the current status of all delivery channels associated with the account. Currently, you can specify only…",
            ),
        ),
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
        (
            "DescribeOrganizationConfigRuleStatuses",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is OrganizationConfigRuleStatuses; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Provides organization Config rule deployment status for an organization. The status is not considered successful until organization Config rule is successfully deployed in all the member accounts with an exception of excluded…",
            ),
        ),
        (
            "DescribeOrganizationConfigRules",
            OperationOverlay {
                queryable: vec![path("OrganizationConfigRuleArn")?],
                ..read(
                    "OrganizationConfigRules",
                    Identity::Arn(path("OrganizationConfigRuleArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeOrganizationConformancePackStatuses",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is OrganizationConformancePackStatuses; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Provides organization conformance pack deployment status for an organization. The status is not considered successful until organization conformance pack is successfully deployed in all the member accounts with an exception of…",
            ),
        ),
        (
            "DescribeOrganizationConformancePacks",
            OperationOverlay {
                queryable: vec![path("OrganizationConformancePackArn")?],
                ..read(
                    "OrganizationConformancePacks",
                    Identity::Arn(path("OrganizationConformancePackArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribePendingAggregationRequests",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is PendingAggregationRequests; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns a list of all pending aggregation requests.",
            ),
        ),
        (
            "DescribeRetentionConfigurations",
            OperationOverlay {
                queryable: vec![path("Name")?],
                ..read(
                    "RetentionConfigurations",
                    Identity::Key(vec![path("Name")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetComplianceDetailsByResource",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is EvaluationResults; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns the evaluation results for the specified Amazon Web Services resource. The results indicate which Config rules were used to evaluate the resource, when each rule was last invoked, and whether the resource complies with…",
            ),
        ),
        (
            "GetComplianceSummaryByConfigRule",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ComplianceSummary; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns the number of Config rules that are compliant and noncompliant, up to a maximum of 25 for each.",
            ),
        ),
        (
            "GetComplianceSummaryByResourceType",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ComplianceSummariesByResourceType; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns the number of resources that are compliant and the number that are noncompliant. You can specify one or more resource types to get these numbers for each resource type. The maximum number returned is 100.",
            ),
        ),
        (
            "GetCustomRulePolicy",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is PolicyText; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns the policy definition containing the logic for your Config Custom Policy rule.",
            ),
        ),
        (
            "GetDiscoveredResourceCounts",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is totalDiscoveredResources, resourceCounts; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns the resource types, the number of each resource type, and the total number of resources that Config is recording in this region for your Amazon Web Services account. Example Config is recording three resource types in the…",
            ),
        ),
        (
            "GetResourceConfigHistory",
            deferred_missing_binding(
                &["resourceType", "resourceId"],
                "For accurate reporting on the compliance status, you must record the AWS::Config::ResourceCompliance resource type. For more information, see Recording Amazon Web Services Resources in the Config Resources Developer Guide .…",
            ),
        ),
        (
            "ListConfigurationRecorders",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "ConfigurationRecorderSummaries",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListConformancePackComplianceScores",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ConformancePackComplianceScores; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns a list of conformance pack compliance scores. A compliance score is the percentage of the number of compliant rule-resource combinations in a conformance pack compared to the number of total possible rule-resource…",
            ),
        ),
        (
            "ListConnectors",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "ConnectorSummaries",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListResourceEvaluations",
            OperationOverlay {
                queryable: vec![path("ResourceEvaluationId")?],
                ..read(
                    "ResourceEvaluations",
                    Identity::Key(vec![path("ResourceEvaluationId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListStoredQueries",
            OperationOverlay {
                queryable: vec![path("QueryArn")?],
                ..read(
                    "StoredQueryMetadata",
                    Identity::Arn(path("QueryArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "PutServiceLinkedConfigurationRecorder",
            deferred_missing_binding(
                &["ServicePrincipal"],
                "Creates a service-linked configuration recorder that is linked to a specific Amazon Web Services service based on the ServicePrincipal you specify. The configuration recorder's name , recordingGroup , recordingMode , and…",
            ),
        ),
        (
            "PutThirdPartyServiceLinkedConfigurationRecorder",
            deferred_missing_binding(
                &["ServicePrincipal", "ConnectorArn", "ScopeConfiguration"],
                "Creates or updates a service-linked configuration recorder that is linked to a third-party cloud service provider based on the ConnectorArn you specify. The configuration recorder's name , recordingGroup , recordingMode , and…",
            ),
        ),
        (
            "StartConfigRulesEvaluation",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Runs an on-demand evaluation for the specified Config rules against the last known configuration state of the resources. Use StartConfigRulesEvaluation when you want to test that a rule you updated is working as expected.…",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceArn", "Tags"],
                "Associates the specified tags to a resource with the specified ResourceArn . If existing tags on a resource are not specified in the request parameters, they are not changed. If existing tags are specified, however, then their…",
            ),
        ),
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

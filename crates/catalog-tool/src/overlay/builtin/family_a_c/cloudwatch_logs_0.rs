use super::super::{empty, name, path};
use super::support::*;
use crate::overlay::{
    ExecutionBranch, IdentityBranch, IdentityChoice, IdentityField, IdentityLeaf,
    IdentityPredicate, ItemSelector,
};

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AssociateKmsKey",
            deferred_missing_binding(
                &["kmsKeyId"],
                "Associates the specified KMS key with either one log group in the account, or with all stored CloudWatch Logs query insights results in the account. When you use AssociateKmsKey , you specify either the logGroupName parameter or…",
            ),
        ),
        (
            "CreateDelivery",
            deferred_missing_binding(
                &["deliverySourceName", "deliveryDestinationArn"],
                "Creates a delivery . A delivery is a connection between a logical delivery source and a logical delivery destination that you have already created. Only some Amazon Web Services services support being configured as a delivery…",
            ),
        ),
        (
            "DeleteDataProtectionPolicy",
            deferred_missing_binding(
                &["logGroupIdentifier"],
                "Deletes the data protection policy from the specified log group. For more information about data protection policies, see PutDataProtectionPolicy .",
            ),
        ),
        (
            "DeleteDelivery",
            deferred_missing_binding(
                &["id"],
                "Deletes a delivery . A delivery is a connection between a logical delivery source and a logical delivery destination . Deleting a delivery only deletes the connection between the delivery source and delivery destination. It does…",
            ),
        ),
        (
            "DeleteDeliveryDestination",
            deferred_missing_binding(
                &["name"],
                "Deletes a delivery destination . A delivery is a connection between a logical delivery source and a logical delivery destination . You can't delete a delivery destination if any current deliveries are associated with it. To find…",
            ),
        ),
        (
            "DeleteDeliveryDestinationPolicy",
            deferred_missing_binding(
                &["deliveryDestinationName"],
                "Deletes a delivery destination policy. For more information about these policies, see PutDeliveryDestinationPolicy .",
            ),
        ),
        (
            "DeleteDeliverySource",
            deferred_missing_binding(
                &["name"],
                "Deletes a delivery source . A delivery is a connection between a logical delivery source and a logical delivery destination . You can't delete a delivery source if any current deliveries are associated with it. To find whether…",
            ),
        ),
        (
            "DeleteResourcePolicy",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Deletes a resource policy from this account. This revokes the access of the identities in that policy to put log events to this account.",
            ),
        ),
        (
            "DescribeConfigurationTemplates",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is configurationTemplates; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Use this operation to return the valid and default values that are used when creating delivery sources, delivery destinations, and deliveries. For more information about deliveries, see CreateDelivery .",
            ),
        ),
        (
            "DescribeDeliveries",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..read(
                    "deliveries",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeDeliveryDestinations",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..read(
                    "deliveryDestinations",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "DescribeDeliverySources",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..read(
                    "deliverySources",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "DescribeDestinations",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "destinations",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "DescribeExportTasks",
            OperationOverlay {
                queryable: vec![path("taskId")?],
                ..read(
                    "exportTasks",
                    Identity::Key(vec![path("taskId")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "DescribeFieldIndexes",
            deferred_missing_binding(
                &["logGroupIdentifiers"],
                "Returns a list of field indexes discovered in log data. By default, the response includes the DEFAULT , CUSTOM , and INACTIVE index categories. To return indexes from other categories, use the indexCategories parameter. For more…",
            ),
        ),
        (
            "DescribeImportTasks",
            OperationOverlay {
                queryable: vec![path("importId")?],
                ..read(
                    "imports",
                    Identity::Key(vec![path("importId")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "DescribeIndexPolicies",
            deferred_missing_binding(
                &["logGroupIdentifiers"],
                "Returns the field index policies of the specified log group. For more information about field index policies, see PutIndexPolicy . If a specified log group has a log-group level index policy, that policy is returned by this…",
            ),
        ),
        (
            "DescribeLogGroups",
            OperationOverlay {
                queryable: vec![path("logGroupArn")?],
                ..read(
                    "logGroups",
                    Identity::Arn(path("logGroupArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "DescribeLogStreams",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("logGroupName")?,
                    Binding::From {
                        operation: name("DescribeLogGroups")?,
                        path: path("logGroupName")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..read(
                    "logStreams",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeLookupTables",
            OperationOverlay {
                queryable: vec![path("lookupTableArn")?],
                ..read(
                    "lookupTables",
                    Identity::Arn(path("lookupTableArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "DescribeMetricFilters",
            OperationOverlay {
                queryable: vec![path("logGroupName")?, path("filterName")?],
                ..read(
                    "metricFilters",
                    Identity::Key(vec![path("logGroupName")?, path("filterName")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "DescribeQueries",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is queries; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns a list of CloudWatch Logs Insights queries that are scheduled, running, or have been run recently in this account. You can request all queries or limit it to queries of a specific log group or queries with a certain…",
            ),
        ),
        (
            "DescribeQueryDefinitions",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is queryDefinitions; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: This operation returns a paginated list of your saved CloudWatch Logs Insights query definitions. You can retrieve query definitions from the current account or from a source account that is linked to the current account. You can…",
            ),
        ),
        (
            "DescribeResourcePolicies",
            OperationOverlay {
                branches: ["ACCOUNT", "RESOURCE"]
                    .into_iter()
                    .map(|scope| {
                        Ok(ExecutionBranch {
                            discriminator: scope.to_owned(),
                            fixed: [(path("policyScope")?, FixedValue::String(scope.to_owned()))]
                                .into_iter()
                                .collect(),
                            scope: Scope::Region,
                            request_region: None,
                            bind: Default::default(),
                            emission: None,
                            row_policy: None,
                        })
                    })
                    .collect::<Result<Vec<_>, NameError>>()?,
                queryable: vec![
                    path("policyName")?,
                    path("policyScope")?,
                    path("resourceArn")?,
                ],
                ..read(
                    "resourcePolicies",
                    Identity::Choice(IdentityChoice::Discriminated(vec![
                        IdentityBranch::new(
                            IdentityPredicate::RequestTextEquals {
                                path: path("policyScope")?,
                                value: "ACCOUNT".to_owned(),
                            },
                            IdentityLeaf::Template("ACCOUNT:{policyName}".to_owned()),
                        )?,
                        IdentityBranch::new(
                            IdentityPredicate::RequestTextEquals {
                                path: path("policyScope")?,
                                value: "RESOURCE".to_owned(),
                            },
                            IdentityLeaf::Key(vec![path("resourceArn")?, path("policyName")?]),
                        )?,
                    ])),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "DescribeSubscriptionFilters",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                scope: Some(Scope::Region),
                items: Some(ItemSelector::parse("subscriptionFilters")?),
                bind: [(
                    path("logGroupName")?,
                    Binding::From {
                        operation: name("ListLogGroups")?,
                        path: path("logGroupName")?,
                    },
                )]
                .into_iter()
                .collect(),
                identity: Some(Identity::CorrelatedKey(vec![
                    IdentityField::Request(path("logGroupName")?),
                    IdentityField::Selected(path("filterName")?),
                ])),
                paginator: Some(token("nextToken", "nextToken")?),
                ..empty()
            },
        ),
        (
            "DisassociateKmsKey",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Disassociates the specified KMS key from the specified log group or from all CloudWatch Logs Insights query results in the account. When you use DisassociateKmsKey , you specify either the logGroupName parameter or the…",
            ),
        ),
        (
            "FilterLogEvents",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is events, searchedLogStreams; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists log events from the specified log group. You can list all the log events or filter the results using one or more of the following: A filter pattern A time range The log stream name, or a log stream name prefix that matches…",
            ),
        ),
        (
            "GetDelivery",
            deferred_missing_binding(
                &["id"],
                "Returns complete information about one logical delivery . A delivery is a connection between a delivery source and a delivery destination . A delivery source represents an Amazon Web Services resource that sends logs to an logs…",
            ),
        ),
        (
            "GetDeliveryDestinationPolicy",
            deferred_missing_binding(
                &["deliveryDestinationName"],
                "Retrieves the delivery destination policy assigned to the delivery destination that you specify. For more information about delivery destinations and their policies, see PutDeliveryDestinationPolicy .",
            ),
        ),
        ("GetLogEvents", denied(DenyReason::Content)),
        (
            "GetLogGroupFields",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is logGroupFields; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns a list of the fields that are included in log events in the specified log group. Includes the percentage of log events that contain each field. The search is limited to a time period that you specify. This operation is…",
            ),
        ),
        (
            "GetStorageTierPolicy",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is storageTier, lastUpdatedTime; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns the storage tier policy for the account.",
            ),
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("ListAnomalies", denied(DenyReason::Content)),
        (
            "ListIntegrations",
            OperationOverlay {
                queryable: vec![path("integrationName")?],
                ..read(
                    "integrationSummaries",
                    Identity::Key(vec![path("integrationName")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "ListLogAnomalyDetectors",
            OperationOverlay {
                queryable: vec![path("anomalyDetectorArn")?],
                ..read(
                    "anomalyDetectors",
                    Identity::Arn(path("anomalyDetectorArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListLogGroups",
            OperationOverlay {
                queryable: vec![path("logGroupArn")?],
                ..read(
                    "logGroups",
                    Identity::Arn(path("logGroupArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListScheduledQueries",
            OperationOverlay {
                queryable: vec![path("scheduledQueryArn")?],
                ..read(
                    "scheduledQueries",
                    Identity::Arn(path("scheduledQueryArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListSyslogConfigurations",
            deferred(
                "Selected syslog configuration records have logGroupArn, sourceType, and optional vpcEndpointId but no configuration ARN. Without an optional-key identity encoding, omitting VPC endpoint context can collapse distinct configurations and requiring it can reject valid records.",
            ),
        ),
        (
            "PutDeliveryDestination",
            deferred_missing_binding(
                &["name"],
                "Creates or updates a logical delivery destination . A delivery destination is an Amazon Web Services resource that represents an Amazon Web Services service that logs can be sent to. CloudWatch Logs, Amazon S3, and Firehose are…",
            ),
        ),
        (
            "PutDeliverySource",
            deferred_missing_binding(
                &["name", "resourceArn", "logType"],
                "Creates or updates a logical delivery source . A delivery source represents an Amazon Web Services resource that sends logs to an logs delivery destination. The destination can be CloudWatch Logs, Amazon S3, Firehose or X-Ray for…",
            ),
        ),
        (
            "PutIndexPolicy",
            deferred_missing_binding(
                &["logGroupIdentifier", "policyDocument"],
                "Creates or updates a field index policy for the specified log group. Only log groups in the Standard log class support field index policies. For more information about log classes, see Log classes . You can use field index…",
            ),
        ),
        (
            "PutMetricFilter",
            deferred_missing_binding(
                &[
                    "logGroupName",
                    "filterName",
                    "filterPattern",
                    "metricTransformations",
                ],
                "Creates or updates a metric filter and associates it with the specified log group. With metric filters, you can configure rules to extract metric data from log events ingested through PutLogEvents . The maximum number of metric…",
            ),
        ),
        (
            "PutQueryDefinition",
            deferred_missing_binding(
                &["name", "queryString"],
                "Creates or updates a query definition for CloudWatch Logs Insights. For more information, see Analyzing Log Data with CloudWatch Logs Insights . To update a query definition, specify its queryDefinitionId in your request. The…",
            ),
        ),
        (
            "PutResourcePolicy",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is resourcePolicy, revisionId; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Creates or updates a resource policy allowing other Amazon Web Services services to put log events to this account, such as Amazon Route 53. This API has the following restrictions: Supported actions - Policy only supports…",
            ),
        ),
        (
            "PutStorageTierPolicy",
            deferred_missing_binding(
                &["storageTier"],
                "Sets the storage tier policy for the account. When you set the storage tier to INTELLIGENT_TIERING , the service automatically moves log data to the most cost-effective storage tier based on access frequency.",
            ),
        ),
    ])
}

pub(super) fn part_4() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "TagLogGroup",
            deferred_missing_binding(
                &["logGroupName", "tags"],
                "The TagLogGroup operation is on the path to deprecation. We recommend that you use TagResource instead. Adds or updates the specified tags for the specified log group. To list the tags for a log group, use ListTagsForResource .…",
            ),
        ),
        (
            "UntagLogGroup",
            deferred_missing_binding(
                &["logGroupName", "tags"],
                "The UntagLogGroup operation is on the path to deprecation. We recommend that you use UntagResource instead. Removes the specified tags from the specified log group. To list the tags for a log group, use ListTagsForResource . To…",
            ),
        ),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateSourceToS3TableIntegration",
    "CancelExportTask",
    "CancelImportTask",
    "CreateExportTask",
    "CreateImportTask",
    "CreateLogAnomalyDetector",
    "CreateLogGroup",
    "CreateLogStream",
    "CreateLookupTable",
    "CreateScheduledQuery",
    "DeleteAccountPolicy",
    "DeleteDestination",
    "DeleteIndexPolicy",
    "DeleteIntegration",
    "DeleteLogAnomalyDetector",
    "DeleteLogGroup",
    "DeleteLogStream",
    "DeleteLookupTable",
    "DeleteMetricFilter",
    "DeleteQueryDefinition",
    "DeleteRetentionPolicy",
    "DeleteScheduledQuery",
    "DeleteSubscriptionFilter",
    "DeleteSyslogConfiguration",
    "DeleteTransformer",
    "DescribeAccountPolicies",
    "DescribeImportTaskBatches",
    "DisassociateSourceFromS3TableIntegration",
    "GetDataProtectionPolicy",
    "GetDeliveryDestination",
    "GetDeliverySource",
    "GetIntegration",
    "GetLogAnomalyDetector",
    "GetLogFields",
    "GetLogObject",
    "GetLogRecord",
    "GetLookupTable",
    "GetQueryResults",
    "GetScheduledQuery",
    "GetScheduledQueryHistory",
    "GetTransformer",
    "ListAggregateLogGroupSummaries",
    "ListLogGroupsForQuery",
    "ListSourcesForS3TableIntegration",
    "ListTagsForResource",
    "ListTagsLogGroup",
    "PutAccountPolicy",
    "PutBearerTokenAuthentication",
    "PutDataProtectionPolicy",
    "PutDeliveryDestinationPolicy",
    "PutDestination",
    "PutDestinationPolicy",
    "PutIntegration",
    "PutLogEvents",
    "PutLogGroupDeletionProtection",
    "PutRetentionPolicy",
    "PutSubscriptionFilter",
    "PutSyslogConfiguration",
    "PutTransformer",
    "StartLiveTail",
    "StartQuery",
    "StopQuery",
    "TagResource",
    "TestMetricFilter",
    "TestTransformer",
    "UntagResource",
    "UpdateAnomaly",
    "UpdateDeliveryConfiguration",
    "UpdateLogAnomalyDetector",
    "UpdateLookupTable",
    "UpdateScheduledQuery",
];

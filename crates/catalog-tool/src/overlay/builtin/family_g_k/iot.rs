use super::policy;
use crate::overlay::{
    Identity, IdentityField, MemberPath, MissingSelected, NameError, OperationOverlay,
    RowPredicate, RowValueType, ServiceOverlay,
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        (
            "ListThingGroups",
            policy::query(
                policy::enumerate(
                    "thingGroups",
                    policy::arn("groupArn")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["groupArn", "groupName"],
            )?,
        ),
        (
            "ListAttachedPolicies",
            policy::query(
                policy::bind(
                    policy::enumerate(
                        "policies",
                        qualified("target", "policyArn")?,
                        Some(("marker", "nextMarker")),
                    )?,
                    "target",
                    "ListThingGroups",
                    "groupArn",
                )?,
                &["policyArn", "policyName"],
            )?,
        ),
        (
            "DescribeCertificate",
            bound_config(
                "certificateId",
                "ListCertificates",
                "certificateId",
                policy::arn("certificateDescription.certificateArn")?,
                &[
                    "certificateDescription.certificateArn",
                    "certificateDescription.certificateId",
                    "certificateDescription.status",
                    "certificateDescription.certificateMode",
                ],
                &[
                    "certificateDescription.certificatePem",
                    "certificateDescription.transferData",
                ],
            )?,
        ),
        (
            "DescribeCertificateProvider",
            bound_config(
                "certificateProviderName",
                "ListCertificateProviders",
                "certificateProviderName",
                policy::arn("certificateProviderArn")?,
                &[
                    "certificateProviderArn",
                    "certificateProviderName",
                    "lambdaFunctionArn",
                    "accountDefaultForOperations",
                    "creationDate",
                    "lastModifiedDate",
                ],
                &[],
            )?,
        ),
        (
            "DescribeAuthorizer",
            bound_config(
                "authorizerName",
                "ListAuthorizers",
                "authorizerName",
                policy::arn("authorizerDescription.authorizerArn")?,
                &[
                    "authorizerDescription.authorizerArn",
                    "authorizerDescription.authorizerName",
                    "authorizerDescription.status",
                ],
                &["authorizerDescription.tokenSigningPublicKeys"],
            )?,
        ),
        (
            "DescribeBillingGroup",
            bound_config(
                "billingGroupName",
                "ListBillingGroups",
                "groupName",
                policy::arn("billingGroupArn")?,
                &[
                    "billingGroupArn",
                    "billingGroupName",
                    "billingGroupMetadata",
                ],
                &[],
            )?,
        ),
        (
            "DescribeCustomMetric",
            bound_config(
                "metricName",
                "ListCustomMetrics",
                "$",
                policy::arn("metricArn")?,
                &["metricArn", "metricName", "metricType", "displayName"],
                &[],
            )?,
        ),
        (
            "DescribeDefaultAuthorizer",
            query_config(
                policy::enumerate(
                    "$",
                    policy::arn("authorizerDescription.authorizerArn")?,
                    None,
                )?,
                &[
                    "authorizerDescription.authorizerArn",
                    "authorizerDescription.authorizerName",
                    "authorizerDescription.status",
                ],
                &["authorizerDescription.tokenSigningPublicKeys"],
            )?,
        ),
        (
            "DescribeDimension",
            bound_config(
                "name",
                "ListDimensions",
                "$",
                policy::arn("arn")?,
                &["arn", "name", "type", "stringValues"],
                &[],
            )?,
        ),
        (
            "DescribeDomainConfiguration",
            bound_config(
                "domainConfigurationName",
                "ListDomainConfigurations",
                "domainConfigurationName",
                policy::arn("domainConfigurationArn")?,
                &[
                    "domainConfigurationArn",
                    "domainConfigurationName",
                    "domainConfigurationStatus",
                    "domainName",
                    "domainType",
                    "serviceType",
                    "authenticationType",
                    "applicationProtocol",
                ],
                &[],
            )?,
        ),
        (
            "DescribeFleetMetric",
            bound_config(
                "metricName",
                "ListFleetMetrics",
                "metricName",
                policy::arn("metricArn")?,
                &[
                    "metricArn",
                    "metricName",
                    "aggregationField",
                    "aggregationType",
                    "indexName",
                    "period",
                    "queryVersion",
                    "unit",
                    "version",
                ],
                &[],
            )?,
        ),
        (
            "DescribeMitigationAction",
            bound_config(
                "actionName",
                "ListMitigationActions",
                "actionName",
                policy::arn("actionArn")?,
                &["actionArn", "actionName", "actionType", "roleArn"],
                &["actionParams"],
            )?,
        ),
        (
            "DescribeRoleAlias",
            bound_config(
                "roleAlias",
                "ListRoleAliases",
                "$",
                policy::arn("roleAliasDescription.roleAliasArn")?,
                &[
                    "roleAliasDescription.roleAlias",
                    "roleAliasDescription.roleAliasArn",
                    "roleAliasDescription.roleArn",
                    "roleAliasDescription.credentialDurationSeconds",
                ],
                &[],
            )?,
        ),
        (
            "DescribeScheduledAudit",
            bound_config(
                "scheduledAuditName",
                "ListScheduledAudits",
                "scheduledAuditName",
                policy::arn("scheduledAuditArn")?,
                &[
                    "scheduledAuditArn",
                    "scheduledAuditName",
                    "frequency",
                    "dayOfMonth",
                    "dayOfWeek",
                    "targetCheckNames",
                ],
                &[],
            )?,
        ),
        (
            "DescribeSecurityProfile",
            bound_config(
                "securityProfileName",
                "ListSecurityProfiles",
                "name",
                policy::arn("securityProfileArn")?,
                &[
                    "securityProfileArn",
                    "securityProfileName",
                    "securityProfileDescription",
                    "creationDate",
                    "lastModifiedDate",
                    "version",
                ],
                &[],
            )?,
        ),
        (
            "DescribeThingGroup",
            bound_config(
                "thingGroupName",
                "ListThingGroups",
                "groupName",
                policy::arn("thingGroupArn")?,
                &[
                    "thingGroupArn",
                    "thingGroupName",
                    "thingGroupId",
                    "thingGroupMetadata",
                    "thingGroupProperties",
                ],
                &[],
            )?,
        ),
        (
            "ListThingTypes",
            policy::query(
                policy::enumerate(
                    "thingTypes",
                    policy::arn("thingTypeArn")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["thingTypeArn"],
            )?,
        ),
        (
            "ListPolicies",
            policy::query(
                policy::enumerate(
                    "policies",
                    policy::arn("policyArn")?,
                    Some(("marker", "nextMarker")),
                )?,
                &["policyArn", "policyName"],
            )?,
        ),
        (
            "ListBillingGroups",
            policy::query(
                policy::enumerate(
                    "billingGroups",
                    policy::arn("groupArn")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["groupArn", "groupName"],
            )?,
        ),
        (
            "ListRoleAliases",
            policy::query(
                policy::enumerate(
                    "roleAliases",
                    Identity::Template(
                        "arn:{partition}:iot:{region}:{account}:rolealias/{$}".to_owned(),
                    ),
                    Some(("marker", "nextMarker")),
                )?,
                &["$"],
            )?,
        ),
        (
            "ListDomainConfigurations",
            policy::query(
                policy::enumerate(
                    "domainConfigurations",
                    policy::arn("domainConfigurationArn")?,
                    Some(("marker", "nextMarker")),
                )?,
                &["domainConfigurationArn", "domainConfigurationName"],
            )?,
        ),
        (
            "ListSecurityProfiles",
            policy::query(
                policy::enumerate(
                    "securityProfileIdentifiers",
                    policy::arn("arn")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["arn", "name"],
            )?,
        ),
        (
            "ListCustomMetrics",
            policy::query(
                policy::enumerate(
                    "metricNames",
                    Identity::Template(
                        "arn:{partition}:iot:{region}:{account}:custommetric/{$}".to_owned(),
                    ),
                    Some(("nextToken", "nextToken")),
                )?,
                &["$"],
            )?,
        ),
        (
            "ListDimensions",
            policy::query(
                policy::enumerate(
                    "dimensionNames",
                    Identity::Template(
                        "arn:{partition}:iot:{region}:{account}:dimension/{$}".to_owned(),
                    ),
                    Some(("nextToken", "nextToken")),
                )?,
                &["$"],
            )?,
        ),
        (
            "ListAuthorizers",
            policy::query(
                policy::enumerate(
                    "authorizers",
                    policy::arn("authorizerArn")?,
                    Some(("marker", "nextMarker")),
                )?,
                &["authorizerArn", "authorizerName"],
            )?,
        ),
        (
            "ListCACertificates",
            policy::query(
                policy::enumerate(
                    "certificates",
                    policy::arn("certificateArn")?,
                    Some(("marker", "nextMarker")),
                )?,
                &["certificateArn", "certificateId"],
            )?,
        ),
        (
            "ListCertificates",
            policy::query(
                policy::enumerate(
                    "certificates",
                    policy::arn("certificateArn")?,
                    Some(("marker", "nextMarker")),
                )?,
                &["certificateArn", "certificateId"],
            )?,
        ),
        (
            "ListCertificatesByCA",
            policy::query(
                policy::bind(
                    policy::enumerate(
                        "certificates",
                        policy::arn("certificateArn")?,
                        Some(("marker", "nextMarker")),
                    )?,
                    "caCertificateId",
                    "ListCACertificates",
                    "certificateId",
                )?,
                &[
                    "certificateArn",
                    "certificateId",
                    "status",
                    "certificateMode",
                ],
            )?,
        ),
        (
            "ListCertificateProviders",
            policy::query(
                policy::enumerate(
                    "certificateProviders",
                    policy::arn("certificateProviderArn")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["certificateProviderArn", "certificateProviderName"],
            )?,
        ),
        (
            "ListOutgoingCertificates",
            query_config(
                policy::enumerate(
                    "outgoingCertificates",
                    policy::arn("certificateArn")?,
                    Some(("marker", "nextMarker")),
                )?,
                &[
                    "certificateArn",
                    "certificateId",
                    "creationDate",
                    "transferDate",
                    "transferredTo",
                ],
                &["outgoingCertificates.transferMessage"],
            )?,
        ),
        (
            "ListCommands",
            policy::query(
                policy::enumerate(
                    "commands",
                    policy::arn("commandArn")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["commandArn", "commandId"],
            )?,
        ),
        (
            "ListFleetMetrics",
            policy::query(
                policy::enumerate(
                    "fleetMetrics",
                    policy::arn("metricArn")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["metricArn", "metricName"],
            )?,
        ),
        (
            "ListMitigationActions",
            policy::query(
                policy::enumerate(
                    "actionIdentifiers",
                    policy::arn("actionArn")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["actionArn", "actionName"],
            )?,
        ),
        (
            "ListJobTemplates",
            policy::query(
                policy::enumerate(
                    "jobTemplates",
                    policy::arn("jobTemplateArn")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["jobTemplateArn", "jobTemplateId"],
            )?,
        ),
        (
            "ListPackages",
            policy::query(
                policy::enumerate(
                    "packageSummaries",
                    policy::key("packageName")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["packageName"],
            )?,
        ),
        (
            "ListProvisioningTemplates",
            policy::query(
                policy::enumerate(
                    "templates",
                    policy::arn("templateArn")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["templateArn", "templateName"],
            )?,
        ),
        (
            "ListScheduledAudits",
            policy::query(
                policy::enumerate(
                    "scheduledAudits",
                    policy::arn("scheduledAuditArn")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["scheduledAuditArn", "scheduledAuditName"],
            )?,
        ),
        (
            "ListStreams",
            policy::query(
                policy::enumerate(
                    "streams",
                    policy::arn("streamArn")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["streamArn", "streamId"],
            )?,
        ),
        (
            "ListTopicRules",
            policy::query(
                policy::enumerate(
                    "rules",
                    policy::arn("ruleArn")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["ruleArn", "ruleName"],
            )?,
        ),
        (
            "ListOTAUpdates",
            policy::query(
                policy::enumerate(
                    "otaUpdates",
                    policy::arn("otaUpdateArn")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["otaUpdateArn", "otaUpdateId"],
            )?,
        ),
        (
            "ListJobs",
            policy::query(
                policy::enumerate(
                    "jobs",
                    policy::arn("jobArn")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["jobArn", "jobId"],
            )?,
        ),
        ("ListPackageVersions", package_versions()?),
        (
            "ListPolicyVersions",
            policy::query(
                policy::bind(
                    policy::enumerate(
                        "policyVersions",
                        qualified("policyName", "versionId")?,
                        None,
                    )?,
                    "policyName",
                    "ListPolicies",
                    "policyName",
                )?,
                &["versionId"],
            )?,
        ),
        (
            "ListProvisioningTemplateVersions",
            policy::query(
                policy::bind(
                    policy::enumerate(
                        "versions",
                        Identity::CorrelatedKey(vec![
                            IdentityField::Request(crate::overlay::MemberPath::selected(
                                "templateName",
                            )?),
                            IdentityField::SelectedInteger {
                                path: crate::overlay::MemberPath::selected("versionId")?,
                                minimum: i64::from(i32::MIN),
                                maximum: i64::from(i32::MAX),
                            },
                        ]),
                        Some(("nextToken", "nextToken")),
                    )?,
                    "templateName",
                    "ListProvisioningTemplates",
                    "templateName",
                )?,
                &["versionId"],
            )?,
        ),
        (
            "ListAuditSuppressions",
            policy::query(
                policy::enumerate(
                    "suppressions",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Selected(crate::overlay::MemberPath::selected("checkName")?),
                        IdentityField::SelectedDigest(crate::overlay::MemberPath::selected(
                            "resourceIdentifier",
                        )?),
                    ]),
                    Some(("nextToken", "nextToken")),
                )?,
                &["checkName"],
            )?,
        ),
    ];
    policy::finish(
        "iot",
        approved,
        DEFERRED,
        "Account-owned identifier/configuration list summaries and parent-bound package/policy/provisioning-template version metadata are approved. Scalar metric/dimension names construct documented ARNs from trusted account/region context only. ListThings documents charges and is denied; DescribeEndpoint creates an endpoint and is denied; job/template bodies and credentials remain denied. Thing inventory is not claimed.",
        &[
            (policy::DenyReason::Mutating, MUTATING),
            (policy::DenyReason::Content, CONTENT),
            (policy::DenyReason::Secret, SECRET),
            (policy::DenyReason::Paid, PAID),
        ],
    )
}

fn package_versions() -> Result<OperationOverlay, NameError> {
    let mut value = policy::query(
        policy::bind(
            policy::enumerate(
                "packageVersionSummaries",
                qualified("packageName", "versionName")?,
                Some(("nextToken", "nextToken")),
            )?,
            "packageName",
            "ListPackages",
            "packageName",
        )?,
        &["packageName", "versionName"],
    )?;
    value
        .row_policy
        .assertions
        .push(RowPredicate::SelectedRequestEquals {
            selected: MemberPath::selected("packageName")?,
            request: MemberPath::selected("packageName")?,
            value_type: RowValueType::String,
            missing: MissingSelected::AllowAbsent,
        });
    Ok(value)
}

fn qualified(parent: &str, member: &str) -> Result<Identity, NameError> {
    Ok(Identity::CorrelatedKey(vec![
        IdentityField::Request(crate::overlay::MemberPath::selected(parent)?),
        IdentityField::Selected(crate::overlay::MemberPath::selected(member)?),
    ]))
}
fn bound_config(
    input: &str,
    parent: &str,
    parent_member: &str,
    identity: Identity,
    members: &[&str],
    exclusions: &[&str],
) -> Result<OperationOverlay, NameError> {
    let operation = policy::bind(
        policy::enumerate("$", identity, None)?,
        input,
        parent,
        parent_member,
    )?;
    query_config(operation, members, exclusions)
}

fn query_config(
    mut operation: OperationOverlay,
    members: &[&str],
    exclusions: &[&str],
) -> Result<OperationOverlay, NameError> {
    operation.exclude_response_members = exclusions
        .iter()
        .map(|path| MemberPath::selected(path))
        .collect::<Result<Vec<_>, _>>()?;
    policy::query(operation, members)
}

const DEFERRED: &[&str] = &[
    "DescribeAccountAuditConfiguration",
    "DescribeAuditFinding",
    "DescribeAuditMitigationActionsTask",
    "DescribeAuditSuppression",
    "DescribeAuditTask",
    "DescribeDetectMitigationActionsTask",
    "DescribeEncryptionConfiguration",
    "DescribeEventConfigurations",
    "DescribeIndex",
    "DescribeJob",
    "DescribeJobExecution",
    "DescribeStream",
    "DescribeThing",
    "DescribeThingType",
    "GetBehaviorModelTrainingSummaries",
    "GetBucketsAggregation",
    "GetCardinality",
    "GetCommandExecution",
    "GetEffectivePolicies",
    "GetIndexingConfiguration",
    "GetLoggingOptions",
    "GetOTAUpdate",
    "GetPackage",
    "GetPackageConfiguration",
    "GetPercentiles",
    "GetPolicy",
    "GetPolicyVersion",
    "GetRegistrationCode",
    "GetStatistics",
    "GetThingConnectivityData",
    "GetTopicRuleDestination",
    "GetV2LoggingOptions",
    "ListActiveViolations",
    "ListAuditFindings",
    "ListAuditMitigationActionsExecutions",
    "ListAuditMitigationActionsTasks",
    "ListAuditTasks",
    "ListCommandExecutions",
    "ListDetectMitigationActionsExecutions",
    "ListDetectMitigationActionsTasks",
    "ListIndices",
    "ListJobExecutionsForJob",
    "ListJobExecutionsForThing",
    "ListManagedJobTemplates",
    "ListMetricValues",
    "ListPolicyPrincipals",
    "ListPrincipalPolicies",
    "ListPrincipalThings",
    "ListPrincipalThingsV2",
    "ListRelatedResourcesForAuditFinding",
    "ListSbomValidationResults",
    "ListSecurityProfilesForTarget",
    "ListTagsForResource",
    "ListTargetsForPolicy",
    "ListTargetsForSecurityProfile",
    "ListThingGroupsForThing",
    "ListThingPrincipals",
    "ListThingPrincipalsV2",
    "ListThingRegistrationTaskReports",
    "ListThingRegistrationTasks",
    "ListThingsInBillingGroup",
    "ListThingsInThingGroup",
    "ListTopicRuleDestinations",
    "ListV2LoggingLevels",
    "ListViolationEvents",
    "SearchIndex",
    "TestAuthorization",
    "ValidateSecurityProfileBehaviors",
];

const MUTATING: &[&str] = &[
    "AcceptCertificateTransfer",
    "AddThingToBillingGroup",
    "AddThingToThingGroup",
    "AssociateSbomWithPackageVersion",
    "AssociateTargetsWithJob",
    "AttachPolicy",
    "AttachPrincipalPolicy",
    "AttachSecurityProfile",
    "AttachThingPrincipal",
    "CancelAuditMitigationActionsTask",
    "CancelAuditTask",
    "CancelCertificateTransfer",
    "CancelDetectMitigationActionsTask",
    "CancelJob",
    "CancelJobExecution",
    "ClearDefaultAuthorizer",
    "ConfirmTopicRuleDestination",
    "CreateAuditSuppression",
    "CreateAuthorizer",
    "CreateBillingGroup",
    "CreateCertificateFromCsr",
    "CreateCertificateProvider",
    "CreateCommand",
    "CreateCustomMetric",
    "CreateDimension",
    "CreateDomainConfiguration",
    "CreateDynamicThingGroup",
    "CreateFleetMetric",
    "CreateJob",
    "CreateJobTemplate",
    "CreateKeysAndCertificate",
    "CreateMitigationAction",
    "CreateOTAUpdate",
    "CreatePackage",
    "CreatePackageVersion",
    "CreatePolicy",
    "CreatePolicyVersion",
    "CreateProvisioningClaim",
    "CreateProvisioningTemplate",
    "CreateProvisioningTemplateVersion",
    "CreateRoleAlias",
    "CreateScheduledAudit",
    "CreateSecurityProfile",
    "CreateStream",
    "CreateThing",
    "CreateThingGroup",
    "CreateThingType",
    "CreateTopicRule",
    "CreateTopicRuleDestination",
    "DeleteAccountAuditConfiguration",
    "DeleteAuditSuppression",
    "DeleteAuthorizer",
    "DeleteBillingGroup",
    "DeleteCACertificate",
    "DeleteCertificate",
    "DeleteCertificateProvider",
    "DeleteCommand",
    "DeleteCommandExecution",
    "DeleteCustomMetric",
    "DeleteDimension",
    "DeleteDomainConfiguration",
    "DeleteDynamicThingGroup",
    "DeleteFleetMetric",
    "DeleteJob",
    "DeleteJobExecution",
    "DeleteJobTemplate",
    "DeleteMitigationAction",
    "DeleteOTAUpdate",
    "DeletePackage",
    "DeletePackageVersion",
    "DeletePolicy",
    "DeletePolicyVersion",
    "DeleteProvisioningTemplate",
    "DeleteProvisioningTemplateVersion",
    "DeleteRegistrationCode",
    "DeleteRoleAlias",
    "DeleteScheduledAudit",
    "DeleteSecurityProfile",
    "DeleteStream",
    "DeleteThing",
    "DeleteThingGroup",
    "DeleteThingType",
    "DeleteTopicRule",
    "DeleteTopicRuleDestination",
    "DeleteV2LoggingLevel",
    "DeprecateThingType",
    "DescribeEndpoint",
    "DetachPolicy",
    "DetachPrincipalPolicy",
    "DetachSecurityProfile",
    "DetachThingPrincipal",
    "DisableTopicRule",
    "DisassociateSbomFromPackageVersion",
    "EnableTopicRule",
    "PutVerificationStateOnViolation",
    "RegisterCACertificate",
    "RegisterCertificate",
    "RegisterCertificateWithoutCA",
    "RegisterThing",
    "RejectCertificateTransfer",
    "RemoveThingFromBillingGroup",
    "RemoveThingFromThingGroup",
    "ReplaceTopicRule",
    "SetDefaultAuthorizer",
    "SetDefaultPolicyVersion",
    "SetLoggingOptions",
    "SetV2LoggingLevel",
    "SetV2LoggingOptions",
    "StartAuditMitigationActionsTask",
    "StartDetectMitigationActionsTask",
    "StartOnDemandAuditTask",
    "StartThingRegistrationTask",
    "StopThingRegistrationTask",
    "TagResource",
    "TestInvokeAuthorizer",
    "TransferCertificate",
    "UntagResource",
    "UpdateAccountAuditConfiguration",
    "UpdateAuditSuppression",
    "UpdateAuthorizer",
    "UpdateBillingGroup",
    "UpdateCACertificate",
    "UpdateCertificate",
    "UpdateCertificateProvider",
    "UpdateCommand",
    "UpdateCustomMetric",
    "UpdateDimension",
    "UpdateDomainConfiguration",
    "UpdateDynamicThingGroup",
    "UpdateEncryptionConfiguration",
    "UpdateEventConfigurations",
    "UpdateFleetMetric",
    "UpdateIndexingConfiguration",
    "UpdateJob",
    "UpdateMitigationAction",
    "UpdatePackage",
    "UpdatePackageConfiguration",
    "UpdatePackageVersion",
    "UpdateProvisioningTemplate",
    "UpdateRoleAlias",
    "UpdateScheduledAudit",
    "UpdateSecurityProfile",
    "UpdateStream",
    "UpdateThing",
    "UpdateThingGroup",
    "UpdateThingGroupsForThing",
    "UpdateThingType",
    "UpdateTopicRuleDestination",
];

const CONTENT: &[&str] = &[
    "DescribeCACertificate",
    "DescribeJobTemplate",
    "DescribeManagedJobTemplate",
    "DescribeProvisioningTemplate",
    "DescribeProvisioningTemplateVersion",
    "DescribeThingRegistrationTask",
    "GetCommand",
    "GetJobDocument",
    "GetPackageVersion",
];

const SECRET: &[&str] = &["GetTopicRule"];

const PAID: &[&str] = &["ListThings"];

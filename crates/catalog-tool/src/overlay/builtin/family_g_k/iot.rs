use super::policy;
use crate::overlay::{
    Identity, IdentityField, MemberPath, MissingSelected, NameError, OperationOverlay,
    RowPredicate, RowValueType,
};

reviewed_service! {
    "iot", vec![
        regional!(ListThingGroups => "thingGroups", arn("groupArn", "groupName"), policy::NEXT_LOWER)?,
        (
            "ListAttachedPolicies",
            policy::bound_listing(
                "policies",
                qualified("target", "policyArn")?,
                policy::MARKER,
                "target",
                "ListThingGroups",
                "groupArn",
                &["policyArn", "policyName"],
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
        regional!(ListThingTypes => "thingTypes", arn("thingTypeArn"), policy::NEXT_LOWER)?,
        regional!(ListPolicies => "policies", arn("policyArn", "policyName"), policy::MARKER)?,
        regional!(ListBillingGroups => "billingGroups", arn("groupArn", "groupName"), policy::NEXT_LOWER)?,
        policy::regional_query(
            "ListRoleAliases",
            "roleAliases",
            Identity::Template("arn:{partition}:iot:{region}:{account}:rolealias/{$}".to_owned()),
            policy::MARKER,
            &["$"],
        )?,
        regional!(ListDomainConfigurations => "domainConfigurations", arn(
            "domainConfigurationArn", "domainConfigurationName"
        ), policy::MARKER)?,
        regional!(ListSecurityProfiles => "securityProfileIdentifiers", arn(
            "arn", "name"
        ), policy::NEXT_LOWER)?,
        policy::regional_query(
            "ListCustomMetrics",
            "metricNames",
            Identity::Template(
                "arn:{partition}:iot:{region}:{account}:custommetric/{$}".to_owned(),
            ),
            policy::NEXT_LOWER,
            &["$"],
        )?,
        policy::regional_query(
            "ListDimensions",
            "dimensionNames",
            Identity::Template("arn:{partition}:iot:{region}:{account}:dimension/{$}".to_owned()),
            policy::NEXT_LOWER,
            &["$"],
        )?,
        regional!(ListAuthorizers => "authorizers", arn("authorizerArn", "authorizerName"), policy::MARKER)?,
        regional!(ListCACertificates => "certificates", arn(
            "certificateArn", "certificateId"
        ), policy::MARKER)?,
        regional!(ListCertificates => "certificates", arn("certificateArn", "certificateId"), policy::MARKER)?,
        (
            "ListCertificatesByCA",
            policy::bound_listing(
                "certificates",
                policy::arn("certificateArn")?,
                policy::MARKER,
                "caCertificateId",
                "ListCACertificates",
                "certificateId",
                &[
                    "certificateArn",
                    "certificateId",
                    "status",
                    "certificateMode",
                ],
            )?,
        ),
        regional!(ListCertificateProviders => "certificateProviders", arn(
            "certificateProviderArn", "certificateProviderName"
        ), policy::NEXT_LOWER)?,
        (
            "ListOutgoingCertificates",
            query_config(
                policy::enumerate(
                    "outgoingCertificates",
                    policy::arn("certificateArn")?,
                    policy::MARKER,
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
        regional!(ListCommands => "commands", arn("commandArn", "commandId"), policy::NEXT_LOWER)?,
        regional!(ListFleetMetrics => "fleetMetrics", arn("metricArn", "metricName"), policy::NEXT_LOWER)?,
        regional!(ListMitigationActions => "actionIdentifiers", arn(
            "actionArn", "actionName"
        ), policy::NEXT_LOWER)?,
        regional!(ListJobTemplates => "jobTemplates", arn(
            "jobTemplateArn", "jobTemplateId"
        ), policy::NEXT_LOWER)?,
        regional!(ListPackages => "packageSummaries", key("packageName"), policy::NEXT_LOWER)?,
        regional!(ListProvisioningTemplates => "templates", arn(
            "templateArn", "templateName"
        ), policy::NEXT_LOWER)?,
        regional!(ListScheduledAudits => "scheduledAudits", arn(
            "scheduledAuditArn", "scheduledAuditName"
        ), policy::NEXT_LOWER)?,
        regional!(ListStreams => "streams", arn("streamArn", "streamId"), policy::NEXT_LOWER)?,
        regional!(ListTopicRules => "rules", arn("ruleArn", "ruleName"), policy::NEXT_LOWER)?,
        regional!(ListOTAUpdates => "otaUpdates", arn("otaUpdateArn", "otaUpdateId"), policy::NEXT_LOWER)?,
        regional!(ListJobs => "jobs", arn("jobArn", "jobId"), policy::NEXT_LOWER)?,
        ("ListPackageVersions", package_versions()?),
        (
            "ListPolicyVersions",
            policy::bound_listing(
                "policyVersions",
                qualified("policyName", "versionId")?,
                None,
                "policyName",
                "ListPolicies",
                "policyName",
                &["versionId"],
            )?,
        ),
        (
            "ListProvisioningTemplateVersions",
            policy::bound_listing(
                "versions",
                Identity::CorrelatedKey(vec![
                    IdentityField::Request(crate::overlay::MemberPath::selected("templateName")?),
                    IdentityField::SelectedInteger {
                        path: crate::overlay::MemberPath::selected("versionId")?,
                        minimum: i64::from(i32::MIN),
                        maximum: i64::from(i32::MAX),
                    },
                ]),
                policy::NEXT_LOWER,
                "templateName",
                "ListProvisioningTemplates",
                "templateName",
                &["versionId"],
            )?,
        ),
        policy::regional_query(
            "ListAuditSuppressions",
            "suppressions",
            Identity::CorrelatedKey(vec![
                IdentityField::Selected(crate::overlay::MemberPath::selected("checkName")?),
                IdentityField::SelectedDigest(crate::overlay::MemberPath::selected(
                    "resourceIdentifier",
                )?),
            ]),
            policy::NEXT_LOWER,
            &["checkName"],
        )?,
    ];
    defer "Account-owned identifier/configuration list summaries and parent-bound package/policy/provisioning-template version metadata are approved. Scalar metric/dimension names construct documented ARNs from trusted account/region context only. ListThings documents charges and is denied; DescribeEndpoint creates an endpoint and is denied; job/template bodies and credentials remain denied. Thing inventory is not claimed." => [
        DescribeAccountAuditConfiguration DescribeAuditFinding DescribeAuditMitigationActionsTask
        DescribeAuditSuppression DescribeAuditTask DescribeCertificate
        DescribeDetectMitigationActionsTask DescribeEncryptionConfiguration DescribeEventConfigurations
        DescribeIndex DescribeJob DescribeJobExecution DescribeStream DescribeThing DescribeThingType
        GetBehaviorModelTrainingSummaries GetBucketsAggregation GetCardinality GetCommandExecution
        GetEffectivePolicies GetIndexingConfiguration GetLoggingOptions GetOTAUpdate GetPackage
        GetPackageConfiguration GetPercentiles GetPolicy GetPolicyVersion GetRegistrationCode
        GetStatistics GetThingConnectivityData GetTopicRuleDestination GetV2LoggingOptions
        ListActiveViolations ListAuditFindings ListAuditMitigationActionsExecutions
        ListAuditMitigationActionsTasks ListAuditTasks ListCommandExecutions
        ListDetectMitigationActionsExecutions ListDetectMitigationActionsTasks ListIndices
        ListJobExecutionsForJob ListJobExecutionsForThing ListManagedJobTemplates ListMetricValues
        ListPolicyPrincipals ListPrincipalPolicies ListPrincipalThings ListPrincipalThingsV2
        ListRelatedResourcesForAuditFinding ListSbomValidationResults ListSecurityProfilesForTarget
        ListTagsForResource ListTargetsForPolicy ListTargetsForSecurityProfile ListThingGroupsForThing
        ListThingPrincipals ListThingPrincipalsV2 ListThingRegistrationTaskReports
        ListThingRegistrationTasks ListThingsInBillingGroup ListThingsInThingGroup
        ListTopicRuleDestinations ListV2LoggingLevels ListViolationEvents SearchIndex TestAuthorization
        ValidateSecurityProfileBehaviors
    ];
    Mutating => [
        AcceptCertificateTransfer AddThingToBillingGroup AddThingToThingGroup
        AssociateSbomWithPackageVersion AssociateTargetsWithJob AttachPolicy AttachPrincipalPolicy
        AttachSecurityProfile AttachThingPrincipal CancelAuditMitigationActionsTask CancelAuditTask
        CancelCertificateTransfer CancelDetectMitigationActionsTask CancelJob CancelJobExecution
        ClearDefaultAuthorizer ConfirmTopicRuleDestination CreateAuditSuppression CreateAuthorizer
        CreateBillingGroup CreateCertificateFromCsr CreateCertificateProvider CreateCommand
        CreateCustomMetric CreateDimension CreateDomainConfiguration CreateDynamicThingGroup
        CreateFleetMetric CreateJob CreateJobTemplate CreateKeysAndCertificate CreateMitigationAction
        CreateOTAUpdate CreatePackage CreatePackageVersion CreatePolicy CreatePolicyVersion
        CreateProvisioningClaim CreateProvisioningTemplate CreateProvisioningTemplateVersion
        CreateRoleAlias CreateScheduledAudit CreateSecurityProfile CreateStream CreateThing
        CreateThingGroup CreateThingType CreateTopicRule CreateTopicRuleDestination
        DeleteAccountAuditConfiguration DeleteAuditSuppression DeleteAuthorizer DeleteBillingGroup
        DeleteCACertificate DeleteCertificate DeleteCertificateProvider DeleteCommand
        DeleteCommandExecution DeleteCustomMetric DeleteDimension DeleteDomainConfiguration
        DeleteDynamicThingGroup DeleteFleetMetric DeleteJob DeleteJobExecution DeleteJobTemplate
        DeleteMitigationAction DeleteOTAUpdate DeletePackage DeletePackageVersion DeletePolicy
        DeletePolicyVersion DeleteProvisioningTemplate DeleteProvisioningTemplateVersion
        DeleteRegistrationCode DeleteRoleAlias DeleteScheduledAudit DeleteSecurityProfile DeleteStream
        DeleteThing DeleteThingGroup DeleteThingType DeleteTopicRule DeleteTopicRuleDestination
        DeleteV2LoggingLevel DeprecateThingType DescribeEndpoint DetachPolicy DetachPrincipalPolicy
        DetachSecurityProfile DetachThingPrincipal DisableTopicRule DisassociateSbomFromPackageVersion
        EnableTopicRule PutVerificationStateOnViolation RegisterCACertificate RegisterCertificate
        RegisterCertificateWithoutCA RegisterThing RejectCertificateTransfer RemoveThingFromBillingGroup
        RemoveThingFromThingGroup ReplaceTopicRule SetDefaultAuthorizer SetDefaultPolicyVersion
        SetLoggingOptions SetV2LoggingLevel SetV2LoggingOptions StartAuditMitigationActionsTask
        StartDetectMitigationActionsTask StartOnDemandAuditTask StartThingRegistrationTask
        StopThingRegistrationTask TagResource TestInvokeAuthorizer TransferCertificate UntagResource
        UpdateAccountAuditConfiguration UpdateAuditSuppression UpdateAuthorizer UpdateBillingGroup
        UpdateCACertificate UpdateCertificate UpdateCertificateProvider UpdateCommand UpdateCustomMetric
        UpdateDimension UpdateDomainConfiguration UpdateDynamicThingGroup UpdateEncryptionConfiguration
        UpdateEventConfigurations UpdateFleetMetric UpdateIndexingConfiguration UpdateJob
        UpdateMitigationAction UpdatePackage UpdatePackageConfiguration UpdatePackageVersion
        UpdateProvisioningTemplate UpdateRoleAlias UpdateScheduledAudit UpdateSecurityProfile
        UpdateStream UpdateThing UpdateThingGroup UpdateThingGroupsForThing UpdateThingType
        UpdateTopicRuleDestination
    ];
    Content => [
        DescribeCACertificate DescribeJobTemplate DescribeManagedJobTemplate
        DescribeProvisioningTemplate DescribeProvisioningTemplateVersion DescribeThingRegistrationTask
        GetCommand GetJobDocument GetPackageVersion
    ];
    Secret => [GetTopicRule];
    Paid => [ListThings];
}

fn package_versions() -> Result<OperationOverlay, NameError> {
    let mut value = policy::bound_listing(
        "packageVersionSummaries",
        qualified("packageName", "versionName")?,
        policy::NEXT_LOWER,
        "packageName",
        "ListPackages",
        "packageName",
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

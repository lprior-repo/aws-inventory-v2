use super::policy;
use crate::overlay::{
    Identity, IdentityField, MemberPath, MissingSelected, NameError, OperationOverlay,
    RowPredicate, RowValueType,
};

type Operations = Vec<(&'static str, OperationOverlay)>;

macro_rules! operation_batch {
    ($name:ident, [$($operation:expr),+ $(,)?]) => {
        fn $name(operations: &mut Operations) -> Result<(), NameError> {
            $(operations.push($operation);)+
            Ok(())
        }
    };
}

fn approved() -> Result<Operations, NameError> {
    let mut operations = Vec::with_capacity(44);
    group_and_provider_operations(&mut operations)?;
    resource_configs(&mut operations)?;
    resource_listings(&mut operations)?;
    certificate_listings(&mut operations)?;
    command_and_template_listings(&mut operations)?;
    audit_and_job_listings(&mut operations)?;
    version_and_suppression_listings(&mut operations)?;
    Ok(operations)
}

operation_batch! {
    group_and_provider_operations, [
        regional!(ListThingGroups => "thingGroups", arn("groupArn", "groupName"), policy::NEXT_LOWER)?,
        listing!(ListAttachedPolicies =>
            "policies", qualified("target", "policyArn")?, policy::MARKER,
            &["policyArn", "policyName"],
            bind: ("target", "ListThingGroups", "groupArn"),
        ),
        bound_config(
            "DescribeCertificateProvider", ("certificateProviderName", "ListCertificateProviders", "certificateProviderName"),
            "certificateProviderArn", &[
                "certificateProviderArn", "certificateProviderName", "lambdaFunctionArn",
                "accountDefaultForOperations", "creationDate", "lastModifiedDate"
            ], &[],
        )?,
        bound_config(
            "DescribeAuthorizer", ("authorizerName", "ListAuthorizers", "authorizerName"),
            "authorizerDescription.authorizerArn", &[
                "authorizerDescription.authorizerArn", "authorizerDescription.authorizerName",
                "authorizerDescription.status"
            ], &["authorizerDescription.tokenSigningPublicKeys"],
        )?,
        bound_config(
            "DescribeBillingGroup", ("billingGroupName", "ListBillingGroups", "groupName"),
            "billingGroupArn", &[
                "billingGroupArn", "billingGroupName", "billingGroupMetadata"
            ], &[],
        )?,
        bound_config(
            "DescribeCustomMetric", ("metricName", "ListCustomMetrics", "$"),
            "metricArn", &["metricArn", "metricName", "metricType", "displayName"], &[],
        )?,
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
        bound_config(
            "DescribeDimension", ("name", "ListDimensions", "$"),
            "arn", &["arn", "name", "type", "stringValues"], &[],
        )?,
    ]
}

operation_batch! {
    resource_configs, [
        bound_config(
            "DescribeDomainConfiguration", ("domainConfigurationName", "ListDomainConfigurations", "domainConfigurationName"),
            "domainConfigurationArn", &[
                "domainConfigurationArn", "domainConfigurationName", "domainConfigurationStatus",
                "domainName", "domainType", "serviceType", "authenticationType",
                "applicationProtocol"
            ], &[],
        )?,
        bound_config(
            "DescribeFleetMetric", ("metricName", "ListFleetMetrics", "metricName"),
            "metricArn", &[
                "metricArn", "metricName", "aggregationField", "aggregationType", "indexName",
                "period", "queryVersion", "unit", "version"
            ], &[],
        )?,
        bound_config(
            "DescribeMitigationAction", ("actionName", "ListMitigationActions", "actionName"),
            "actionArn", &["actionArn", "actionName", "actionType", "roleArn"], &["actionParams"],
        )?,
        bound_config(
            "DescribeRoleAlias", ("roleAlias", "ListRoleAliases", "$"),
            "roleAliasDescription.roleAliasArn", &[
                "roleAliasDescription.roleAlias", "roleAliasDescription.roleAliasArn",
                "roleAliasDescription.roleArn", "roleAliasDescription.credentialDurationSeconds"
            ], &[],
        )?,
        bound_config(
            "DescribeScheduledAudit", ("scheduledAuditName", "ListScheduledAudits", "scheduledAuditName"),
            "scheduledAuditArn", &[
                "scheduledAuditArn", "scheduledAuditName", "frequency", "dayOfMonth", "dayOfWeek",
                "targetCheckNames"
            ], &[],
        )?,
        bound_config(
            "DescribeSecurityProfile", ("securityProfileName", "ListSecurityProfiles", "name"),
            "securityProfileArn", &[
                "securityProfileArn", "securityProfileName", "securityProfileDescription",
                "creationDate", "lastModifiedDate", "version"
            ], &[],
        )?,
        bound_config(
            "DescribeThingGroup", ("thingGroupName", "ListThingGroups", "groupName"),
            "thingGroupArn", &[
                "thingGroupArn", "thingGroupName", "thingGroupId", "thingGroupMetadata",
                "thingGroupProperties"
            ], &[],
        )?,
    ]
}

operation_batch! {
    resource_listings, [
        regional!(ListThingTypes => "thingTypes", arn("thingTypeArn"), policy::NEXT_LOWER)?,
        regional!(ListPolicies => "policies", arn("policyArn", "policyName"), policy::MARKER)?,
        regional!(ListBillingGroups => "billingGroups", arn("groupArn", "groupName"), policy::NEXT_LOWER)?,
        policy::regional_query(
            "ListRoleAliases",
            "roleAliases",
            Identity::Template(String::from("arn:{partition}:iot:{region}:{account}:rolealias/{$}")),
            &policy::MARKER,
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
                String::from("arn:{partition}:iot:{region}:{account}:custommetric/{$}"),
            ),
            &policy::NEXT_LOWER,
            &["$"],
        )?,
        policy::regional_query(
            "ListDimensions",
            "dimensionNames",
            Identity::Template(String::from("arn:{partition}:iot:{region}:{account}:dimension/{$}")),
            &policy::NEXT_LOWER,
            &["$"],
        )?,
        regional!(ListAuthorizers => "authorizers", arn("authorizerArn", "authorizerName"), policy::MARKER)?,
    ]
}

operation_batch! {
    certificate_listings, [
        regional!(ListCACertificates => "certificates", arn(
            "certificateArn", "certificateId"
        ), policy::MARKER)?,
        regional!(ListCertificates => "certificates", arn("certificateArn", "certificateId"), policy::MARKER)?,
        listing!(ListCertificatesByCA =>
            "certificates", policy::arn("certificateArn")?, policy::MARKER,
            &["certificateArn", "certificateId", "status", "certificateMode"],
            bind: ("caCertificateId", "ListCACertificates", "certificateId"),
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
    ]
}

operation_batch! {
    command_and_template_listings, [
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
    ]
}

operation_batch! {
    audit_and_job_listings, [
        regional!(ListScheduledAudits => "scheduledAudits", arn(
            "scheduledAuditArn", "scheduledAuditName"
        ), policy::NEXT_LOWER)?,
        regional!(ListStreams => "streams", arn("streamArn", "streamId"), policy::NEXT_LOWER)?,
        regional!(ListTopicRules => "rules", arn("ruleArn", "ruleName"), policy::NEXT_LOWER)?,
        regional!(ListOTAUpdates => "otaUpdates", arn("otaUpdateArn", "otaUpdateId"), policy::NEXT_LOWER)?,
        regional!(ListJobs => "jobs", arn("jobArn", "jobId"), policy::NEXT_LOWER)?,
    ]
}

operation_batch! {
    version_and_suppression_listings, [
        ("ListPackageVersions", package_versions()?),
        listing!(ListPolicyVersions =>
            "policyVersions", qualified("policyName", "versionId")?, None, &["versionId"],
            bind: ("policyName", "ListPolicies", "policyName"),
        ),
        listing!(ListProvisioningTemplateVersions =>
            "versions", Identity::CorrelatedKey(vec![
                IdentityField::Request(crate::overlay::MemberPath::selected("templateName")?),
                IdentityField::SelectedInteger {
                    path: crate::overlay::MemberPath::selected("versionId")?,
                    minimum: i64::from(i32::MIN),
                    maximum: i64::from(i32::MAX),
                },
            ]), policy::NEXT_LOWER,
            &["versionId"],
            bind: ("templateName", "ListProvisioningTemplates", "templateName"),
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
            &policy::NEXT_LOWER,
            &["checkName"],
        )?,
    ]
}

reviewed_service! {
    "iot", approved()?;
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
    let mut value = listing!(
        "packageVersionSummaries", qualified("packageName", "versionName")?, policy::NEXT_LOWER,
        &["packageName", "versionName"],
        bind: ("packageName", "ListPackages", "packageName"),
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
    name: &'static str,
    (input, parent, parent_member): (&str, &str, &str),
    arn: &str,
    members: &[&str],
    exclusions: &[&str],
) -> Result<(&'static str, OperationOverlay), NameError> {
    let operation = policy::bind(
        policy::enumerate("$", policy::arn(arn)?, None)?,
        input,
        parent,
        parent_member,
    )?;
    Ok((name, query_config(operation, members, exclusions)?))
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

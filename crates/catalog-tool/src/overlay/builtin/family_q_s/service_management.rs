use super::construction::{Adjustment, Input, arn, key, template};
use crate::overlay::Scope;

policies! {
    "savingsplans" {
        calls [
            arn("DescribeSavingsPlans", "savingsPlans", "savingsPlanArn")
                .lower()
                .tags("tags")
                .scope(Scope::Account),
        ];
        selectors [DescribeSavingsPlanRates, ReturnSavingsPlan];
        rules {
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags for the specified resource.";
            deny Mutating => [CreateSavingsPlan, DeleteQueuedSavingsPlan, TagResource, UntagResource];
            deny ReferenceData => [DescribeSavingsPlansOfferingRates, DescribeSavingsPlansOfferings];
        }
    }

    "scheduler" {
        calls [
            arn("ListScheduleGroups", "ScheduleGroups", "Arn"),
            arn("ListSchedules", "Schedules", "Arn"),
        ];
        selectors [GetSchedule, GetScheduleGroup];
        rules {
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Lists the tags associated with the Scheduler resource.";
            deny Mutating => [
                CreateSchedule, CreateScheduleGroup, DeleteSchedule, DeleteScheduleGroup, TagResource,
                UntagResource, UpdateSchedule,
            ];
        }
    }

    "schemas" {
        calls [
            arn("ListDiscoverers", "Discoverers", "DiscovererArn").tags("Tags"),
            arn("ListRegistries", "Registries", "RegistryArn")
                .input(&[Input::String("Scope", "LOCAL")])
                .tags("Tags")
                .query(&["RegistryName"]),
            arn("ListSchemas", "Schemas", "SchemaArn")
                .input(&[Input::Parent("RegistryName", "ListRegistries", "RegistryName")])
                .tags("Tags"),
        ];
        selectors [
            DescribeCodeBinding, DescribeDiscoverer, DescribeRegistry, DescribeSchema,
            GetCodeBindingSource, GetDiscoveredSchema, ListSchemaVersions, SearchSchemas,
        ];
        rules {
            defer GetResourcePolicy => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Policy, RevisionId. Pinned request/ownership contract: Retrieves the resource-based policy attached to a given registry.";
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Get tags for resource.";
            deny Mutating => [
                CreateDiscoverer, CreateRegistry, CreateSchema, DeleteDiscoverer, DeleteRegistry,
                DeleteResourcePolicy, DeleteSchema, DeleteSchemaVersion, ExportSchema, PutCodeBinding,
                PutResourcePolicy, StartDiscoverer, StopDiscoverer, TagResource, UntagResource,
                UpdateDiscoverer, UpdateRegistry, UpdateSchema,
            ];
        }
    }

    "secrets-manager" {
        calls [
            arn("ListSecrets", "SecretList", "ARN")
                .input(&[Input::Boolean("IncludePlannedDeletion", true)])
                .tags("Tags"),
        ];
        selectors [
            DescribeSecret, GetResourcePolicy, ListResourcePolicies, ListSecretVersionIds,
            ReplicateSecretToRegions, ValidateResourcePolicy,
        ];
        rules {
            deny Mutating => [
                AssociateCrossAccountReplica, CancelRotateSecret, CreateSecret, DeleteResourcePolicy,
                DeleteSecret, DisassociateCrossAccountReplica, PutResourcePolicy, PutSecretValue,
                RemoveRegionsFromReplication, RestoreSecret, RotateSecret, StopReplicationToReplica,
                TagResource, UntagResource, UpdateSecret, UpdateSecretVersionStage,
            ];
            deny Secret => [BatchGetSecretValue, GetSecretValue];
            deny Content => [GetRandomPassword];
        }
    }

    "security-ir" {
        calls [
            arn("ListMemberships", "items", "membershipArn").lower(),
        ];
        selectors [
            BatchGetMemberAccountDetails, CloseCase, GetFindingMetrics, GetMembership,
            ListCaseEdits, ListComments, ListInvestigations,
        ];
        rules {
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Returns currently configured tags on a resource.";
            deny Mutating => [
                CancelMembership, CreateCase, CreateCaseComment, CreateMembership, SendFeedback,
                TagResource, UntagResource, UpdateCase, UpdateCaseComment, UpdateCaseStatus,
                UpdateMembership, UpdateResolverType,
            ];
            deny Content => [
                GetCase, GetCaseAttachmentDownloadUrl, GetCaseAttachmentUploadUrl, ListCases,
            ];
        }
    }

    "securityagent" {
        calls [
            key("ListAgentSpaces", "agentSpaceSummaries", &["agentSpaceId"]).lower(),
            key("ListApplications", "applicationSummaries", &["applicationId"]).lower(),
            key("ListIntegrations", "integrationSummaries", &["integrationId"]).lower(),
            key("ListPrivateConnections", "privateConnections", &["name"]).lower().tags("tags"),
            key("ListSecurityRequirementPacks", "securityRequirementPackSummaries", &["packId"])
                .lower()
                .input(&[Input::Structure("filter", &[("managementType", "CUSTOMER_MANAGED")])]),
            key("ListTargetDomains", "targetDomainSummaries", &["targetDomainId"]).lower(),
        ];
        selectors [
            BatchGetAgentSpaces, BatchGetArtifactMetadata, BatchGetCodeReviewJobTasks,
            BatchGetCodeReviewJobs, BatchGetCodeReviews, BatchGetFindings, BatchGetPentestJobTasks,
            BatchGetPentestJobs, BatchGetPentests, BatchGetSecurityRequirements,
            BatchGetTargetDomains, BatchGetThreatModelJobTasks, BatchGetThreatModelJobs,
            BatchGetThreatModels, BatchGetThreats, DescribePrivateConnection, GetApplication,
            GetArtifact, GetIntegration, GetSecurityRequirementPack, InitiateProviderRegistration,
            ListActorMessages, ListArtifacts, ListCodeReviewJobTasks,
            ListCodeReviewJobsForCodeReview, ListCodeReviews, ListDiscoveredEndpoints, ListFindings,
            ListIntegratedResources, ListMemberships, ListPentestJobTasks,
            ListPentestJobsForPentest, ListPentests, ListSecurityRequirements,
            ListThreatModelJobTasks, ListThreatModelJobs, ListThreatModels, ListThreats,
            VerifyTargetDomain,
        ];
        tags [ListTagsForResource];
        rules {
            deny Mutating => [
                AddArtifact, BatchCreateSecurityRequirements, BatchDeleteCodeReviews,
                BatchDeletePentests, BatchDeleteSecurityRequirements, BatchDeleteThreatModels,
                BatchDisassociateFindingIssue, BatchExportFindings, BatchUpdateSecurityRequirements,
                CreateAgentSpace, CreateApplication, CreateCodeReview, CreateIntegration,
                CreateMembership, CreatePentest, CreatePrivateConnection, CreateSecurityRequirementPack,
                CreateTargetDomain, CreateThreat, CreateThreatModel, DeleteAgentSpace,
                DeleteApplication, DeleteArtifact, DeleteIntegration, DeleteMembership,
                DeletePrivateConnection, DeleteSecurityRequirementPack, DeleteTargetDomain,
                ImportSecurityRequirements, StartCodeRemediation, StartCodeReviewJob, StartPentestJob,
                StartThreatModelJob, StopCodeReviewJob, StopPentestJob, StopThreatModelJob, TagResource,
                UntagResource, UpdateAgentSpace, UpdateApplication, UpdateCodeReview, UpdateFinding,
                UpdateIntegratedResources, UpdateIntegration, UpdatePentest,
                UpdatePrivateConnectionCertificate, UpdateSecurityRequirementPack, UpdateTargetDomain,
                UpdateThreat, UpdateThreatModel, ResumePentestJob,
            ];
        }
    }

    "securityhub" {
        calls [
            arn("DescribeActionTargets", "ActionTargets", "ActionTargetArn"),
            arn("GetEnabledStandards", "StandardsSubscriptions", "StandardsSubscriptionArn"),
            arn("ListFindingAggregators", "FindingAggregators", "FindingAggregatorArn"),
            key("ListMembers", "Members", &["AccountId"]),
            arn("ListConfigurationPolicies", "ConfigurationPolicySummaries", "Arn")
                .scope(Scope::HomeRegion),
            arn("ListAutomationRules", "AutomationRulesMetadata", "RuleArn"),
            arn("ListEnabledProductsForImport", "ProductSubscriptions", "$"),
            arn("DescribeHub", "$", "HubArn").none(),
            arn("GetInsights", "Insights", "InsightArn"),
            arn("ListAggregatorsV2", "AggregatorsV2", "AggregatorV2Arn"),
            arn("ListConnectors", "Connectors", "ConnectorArn"),
            arn("ListConnectorsV2", "Connectors", "ConnectorArn"),
            arn("ListAutomationRulesV2", "Rules", "RuleArn"),
            key("ListExportJobsV2", "Items", &["ExportJobId"]),
            key("ListFreeTrialStatusesV2", "AccountFreeTrialStatuses", &["AccountId"])
                .input(&[Input::AccountList("AccountIds")]),
            key("ListInvitations", "Invitations", &["AccountId", "InvitationId"]),
            key("ListOrganizationAdminAccounts", "AdminAccounts", &["AccountId"]),
        ];
        selectors [
            BatchGetAutomationRules, BatchGetConfigurationPolicyAssociations,
            BatchGetSecurityControls, BatchGetStandardsControlAssociations,
            DescribeStandardsControls, GenerateRecommendedPolicyV2, GetAggregatorV2,
            GetAutomationRuleV2, GetConfigurationPolicy, GetConfigurationPolicyAssociation,
            GetConnector, GetConnectorV2, GetExportJobV2, GetFindingAggregator, GetFindingsTrendsV2,
            GetInsightResults, GetMembers, GetRecommendedPolicyV2, GetResourcesStatisticsV2,
            GetResourcesTrendsV2, GetSecurityControlDefinition, GetSoftwareResourcesV2,
            GetSoftwareStatisticsV2, InviteMembers, ListExposuresByRemediationV2,
        ];
        adjust [Adjustment::SecurityHub];
        rules {
            defer DescribeOrganizationConfiguration => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members AutoEnable, MemberAccountLimitReached, AutoEnableStandards, OrganizationConfiguration. Pinned request/ownership contract: Returns information about the way your organization is configured in Security Hub CSPM. Only the Security Hub CSPM administrator account can invoke this operation.";
            defer DescribeSecurityHubV2 => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members HubV2Arn, SubscribedAt, Features. Pinned request/ownership contract: Returns details about the service resource in your account.";
            deny Mutating => [
                AcceptAdministratorInvitation, AcceptInvitation, BatchDeleteAutomationRules,
                BatchDisableStandards, BatchEnableStandards, BatchImportFindings,
                BatchUpdateAutomationRules, BatchUpdateFindings, BatchUpdateFindingsV2,
                BatchUpdateStandardsControlAssociations, CancelExportJobV2, CreateActionTarget,
                CreateAggregatorV2, CreateAutomationRule, CreateAutomationRuleV2,
                CreateConfigurationPolicy, CreateConnector, CreateConnectorV2, CreateFindingAggregator,
                CreateInsight, CreateMembers, CreateTicketV2, DeclineInvitations, DeleteActionTarget,
                DeleteAggregatorV2, DeleteAutomationRuleV2, DeleteConfigurationPolicy, DeleteConnector,
                DeleteConnectorV2, DeleteFindingAggregator, DeleteInsight, DeleteInvitations,
                DeleteMembers, DisableImportFindingsForProduct, DisableOrganizationAdminAccount,
                DisableSecurityHub, DisableSecurityHubFeatureV2, DisableSecurityHubV2,
                DisassociateFromAdministratorAccount, DisassociateFromMasterAccount,
                DisassociateMembers, EnableImportFindingsForProduct, EnableOrganizationAdminAccount,
                EnableSecurityHub, EnableSecurityHubFeatureV2,
            ];
            deny ReferenceData => [DescribeProducts, DescribeProductsV2, DescribeStandards];
            defer GetAdministratorAccount => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Administrator. Pinned request/ownership contract: Provides the details for the Security Hub CSPM administrator account for the current member account. Can be used by both member accounts that are managed using Organizations and accounts that were invited manually.";
            defer GetInvitationsCount => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members InvitationsCount. Pinned request/ownership contract: We recommend using Organizations instead of Security Hub CSPM invitations to manage your member accounts. For information, see Managing Security Hub CSPM administrator and member accounts with Organizations in the Security Hub CSPM User Guide . Returns the count of all Security Hub CSPM membership invitations that were sent to the calling member account, not including the currently accepted invitation.";
            defer GetMasterAccount => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Master. Pinned request/ownership contract: This method is deprecated. Instead, use GetAdministratorAccount . The Security Hub CSPM console continues to use GetMasterAccount . It will eventually change to use GetAdministratorAccount . Any IAM policies that specifically control access to this function must continue to use GetMasterAccount . You should also add GetAdministratorAccount to your policies to ensure that the correct permissions are in place after the console begins to use GetAdmi";
            defer ListConfigurationPolicyAssociations => "ConfigurationPolicyAssociationSummary has no required members (ConfigurationPolicyId, TargetId, TargetType all optional), so no total item identity exists.";
            defer ListStandardsControlAssociations => "SecurityControlId is required but binds to ListSecurityControlDefinitions, which is denied as ReferenceData; no callable owned parent exists for the control id.";
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Returns a list of tags associated with a resource.";
            deny Mutating => [
                EnableSecurityHubV2, RegisterConnectorV2, StartConfigurationPolicyAssociation,
                StartConfigurationPolicyDisassociation, StartExportJobV2, TagResource, UntagResource,
                UpdateActionTarget, UpdateAggregatorV2, UpdateAutomationRuleV2,
                UpdateConfigurationPolicy, UpdateConnector, UpdateConnectorV2, UpdateFindingAggregator,
                UpdateFindings, UpdateInsight, UpdateOrganizationConfiguration, UpdateSecurityControl,
                UpdateSecurityHubConfiguration, UpdateStandardsControl,
            ];
            deny Content => [
                GetFindingHistory, GetFindingStatisticsV2, GetFindingsV2, GetRemediationsV2,
                GetResourcesV2, GetSoftwareV2,
            ];
            deny Secret => [GetFindings];
            deny ReferenceData => [ListSecurityControlDefinitions];
        }
    }

    "securitylake" {
        calls [
            arn("ListSubscribers", "subscribers", "subscriberArn").lower(),
        ];
        selectors [GetSubscriber];
        rules {
            defer GetDataLakeExceptionSubscription => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members subscriptionProtocol, notificationEndpoint, exceptionTimeToLive. Pinned request/ownership contract: Retrieves the protocol and endpoint that were provided when subscribing to Amazon SNS topics for exception notifications.";
            defer GetDataLakeOrganizationConfiguration => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members autoEnableNewAccount. Pinned request/ownership contract: Retrieves the configuration that will be automatically set up for accounts added to the organization after the organization has onboarded to Amazon Security Lake. This API does not take input parameters.";
            defer GetDataLakeSources => "Returns per-source accounts and Regions; this is not a locally scoped source resource root. Requires per-item account/Region association scope.";
            defer ListDataLakeExceptions => "Operational exception records have no stable resource ARN and can cover multiple Regions; resource identity and per-item routing cannot be inferred from the message.";
            defer ListLogSources => "Lists supported/selected log-source capabilities across accounts and Regions. A fixed local resource scope would misattribute cross-account/Region summaries.";
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Retrieves the tags (keys and values) that are associated with an Amazon Security Lake resource: a subscriber, or the data lake configuration for your Amazon Web Services account in a particular Amazon Web Services Region.";
            deny Mutating => [
                CreateAwsLogSource, CreateCustomLogSource, CreateDataLake,
                CreateDataLakeExceptionSubscription, CreateDataLakeOrganizationConfiguration,
                CreateSubscriber, CreateSubscriberNotification, DeleteAwsLogSource,
                DeleteCustomLogSource, DeleteDataLake, DeleteDataLakeExceptionSubscription,
                DeleteDataLakeOrganizationConfiguration, DeleteSubscriber, DeleteSubscriberNotification,
                DeregisterDataLakeDelegatedAdministrator, RegisterDataLakeDelegatedAdministrator,
                TagResource, UntagResource, UpdateDataLake, UpdateDataLakeExceptionSubscription,
                UpdateSubscriber, UpdateSubscriberNotification,
            ];
        }
    }

    "serverlessapplicationrepository" {
        calls [
            arn("ListApplications", "Applications", "ApplicationId"),
        ];
        selectors [
            GetApplication, GetApplicationPolicy, GetCloudFormationTemplate,
            ListApplicationDependencies, ListApplicationVersions, UnshareApplication,
        ];
        rules {
            deny Mutating => [
                CreateApplication, CreateApplicationVersion, CreateCloudFormationChangeSet,
                CreateCloudFormationTemplate, DeleteApplication, PutApplicationPolicy,
                UpdateApplication,
            ];
        }
    }

    "service-catalog" {
        calls [
            arn("ListPortfolios", "PortfolioDetails", "ARN").page_next(),
            key("ListTagOptions", "TagOptionDetails", &["Id"]).page(),
            key("ListServiceActions", "ServiceActionSummaries", &["Id"]).page_next(),
            key("ListProvisionedProductPlans", "ProvisionedProductPlans", &["PlanId"])
                .page_next()
                .input(&[Input::Structure("AccessLevelFilter", &[("Key", "Account"), ("Value",
                    "self")])]),
        ];
        selectors [
            DescribeConstraint, DescribeCopyProductStatus, DescribePortfolio,
            DescribePortfolioShareStatus, DescribePortfolioShares, DescribeProductView,
            DescribeProvisionedProductPlan, DescribeRecord, DescribeServiceAction,
            DescribeServiceActionExecutionParameters, DescribeTagOption, ListBudgetsForResource,
            ListLaunchPaths, ListOrganizationPortfolioAccess, ListPortfolioAccess,
            ListPortfoliosForProduct, ListProvisioningArtifacts,
            ListProvisioningArtifactsForServiceAction, ListResourcesForTagOption,
            ListServiceActionsForProvisioningArtifact, ListStackInstancesForProvisionedProduct,
            NotifyProvisionProductEngineWorkflowResult,
            NotifyTerminateProvisionedProductEngineWorkflowResult,
            NotifyUpdateProvisionedProductEngineWorkflowResult,
        ];
        adjust [Adjustment::PageSize("ListPortfolios", 20)];
        rules {
            defer DescribeProduct => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProductViewSummary, ProvisioningArtifacts, Budgets, LaunchPaths. Pinned request/ownership contract: Gets information about the specified product. Running this operation with administrator access results in a failure. DescribeProductAsAdmin should be used instead.";
            defer DescribeProductAsAdmin => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProductViewDetail, ProvisioningArtifactSummaries, Tags, TagOptions, Budgets. Pinned request/ownership contract: Gets information about the specified product. This operation is run with administrator access.";
            defer DescribeProvisionedProduct => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProvisionedProductDetail, CloudWatchDashboards. Pinned request/ownership contract: Gets information about the specified provisioned product.";
            defer DescribeProvisioningArtifact => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProvisioningArtifactDetail, Info, Status, ProvisioningArtifactParameters. Pinned request/ownership contract: Gets information about the specified provisioning artifact (also known as a version) for the specified product.";
            defer DescribeProvisioningParameters => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProvisioningArtifactParameters, ConstraintSummaries, UsageInstructions, TagOptions, ProvisioningArtifactPreferences, ProvisioningArtifactOutputs, ProvisioningArtifactOutputKeys. Pinned request/ownership contract: Gets information about the configuration required to provision the specified product using the specified provisioning artifact. If the output contains a TagOption key with an empty list of values, there is a TagOption conflict for that key. The end user cannot take action to fix the conflict, and launch is not blocked. In subsequent calls to ProvisionProduct , do not include conflicted TagOption keys as tags, or this causes the error \"Parameter v";
            defer GetAWSOrganizationsAccessStatus => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members AccessStatus. Pinned request/ownership contract: Get the Access Status for Organizations portfolio share feature. This API can only be called by the management account in the organization or by a delegated admin.";
            defer ListAcceptedPortfolioShares => "Returned portfolios are shared by another provider account. They are acceptance associations, not caller ownership of the provider Portfolio ARN; need recipient/provider association identity.";
            deny Mutating => [
                AcceptPortfolioShare, AssociateBudgetWithResource, AssociatePrincipalWithPortfolio,
                AssociateProductWithPortfolio, AssociateServiceActionWithProvisioningArtifact,
                AssociateTagOptionWithResource, BatchAssociateServiceActionWithProvisioningArtifact,
                BatchDisassociateServiceActionFromProvisioningArtifact, CopyProduct, CreateConstraint,
                CreatePortfolio, CreatePortfolioShare, CreateProduct, CreateProvisionedProductPlan,
                CreateProvisioningArtifact, CreateServiceAction, CreateTagOption, DeleteConstraint,
                DeletePortfolio, DeletePortfolioShare, DeleteProduct, DeleteProvisionedProductPlan,
                DeleteProvisioningArtifact, DeleteServiceAction, DeleteTagOption,
                DisableAWSOrganizationsAccess, DisassociateBudgetFromResource,
                DisassociatePrincipalFromPortfolio, DisassociateProductFromPortfolio,
                DisassociateServiceActionFromProvisioningArtifact, DisassociateTagOptionFromResource,
                EnableAWSOrganizationsAccess, ExecuteProvisionedProductPlan,
                ExecuteProvisionedProductServiceAction, ImportAsProvisionedProduct,
            ];
            deny Secret => [GetProvisionedProductOutputs];
            defer ListRecordHistory => "Execution history entries may return operational parameters/status payloads; these are not account resource roots and need explicit record-content handling.";
            defer ScanProvisionedProducts => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProvisionedProducts, NextPageToken. Pinned request/ownership contract: Lists the provisioned products that are available (not terminated). To use additional filtering, see SearchProvisionedProducts .";
            defer SearchProducts => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProductViewSummaries, ProductViewAggregations, NextPageToken. Pinned request/ownership contract: Gets information about the products to which the caller has access.";
            defer SearchProductsAsAdmin => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProductViewDetails, NextPageToken. Pinned request/ownership contract: Gets information about the products for the specified portfolio or all products.";
            defer SearchProvisionedProducts => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProvisionedProducts, TotalResultsCount, NextPageToken. Pinned request/ownership contract: Gets information about the provisioned products that meet the specified criteria.";
            deny Mutating => [
                ProvisionProduct, RejectPortfolioShare, TerminateProvisionedProduct, UpdateConstraint,
                UpdatePortfolio, UpdatePortfolioShare, UpdateProduct, UpdateProvisionedProduct,
                UpdateProvisionedProductProperties, UpdateProvisioningArtifact, UpdateServiceAction,
                UpdateTagOption,
            ];
        }
    }

    "service-catalog-appregistry" {
        calls [
            arn("ListApplications", "applications", "arn").lower(),
            arn("ListAttributeGroups", "attributeGroups", "arn").lower(),
        ];
        selectors [
            GetApplication, GetAssociatedResource, GetAttributeGroup, ListAssociatedAttributeGroups,
            ListAssociatedResources, ListAttributeGroupsForApplication, SyncResource,
        ];
        rules {
            defer GetConfiguration => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members configuration. Pinned request/ownership contract: Retrieves a TagKey configuration from an account.";
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists all of the tags on the resource.";
            deny Mutating => [
                AssociateAttributeGroup, AssociateResource, CreateApplication, CreateAttributeGroup,
                DeleteApplication, DeleteAttributeGroup, DisassociateAttributeGroup,
                DisassociateResource, PutConfiguration, TagResource, UntagResource, UpdateApplication,
                UpdateAttributeGroup,
            ];
        }
    }

    "service-quotas" {
        calls [
            key("ListRequestedServiceQuotaChangeHistory", "RequestedQuotas", &["Id"])
                .input(&[Input::String("QuotaRequestedAtLevel", "ALL")]),
        ];
        selectors [
            GetAWSDefaultServiceQuota, GetQuotaUtilizationReport, GetRequestedServiceQuotaChange,
            GetServiceQuota, GetServiceQuotaIncreaseRequestFromTemplate,
            ListAWSDefaultServiceQuotas, ListRequestedServiceQuotaChangeHistoryByQuota,
            ListServiceQuotas,
        ];
        tags [ListTagsForResource];
        rules {
            defer GetAssociationForServiceQuotaTemplate => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ServiceQuotaTemplateAssociationStatus. Pinned request/ownership contract: Retrieves the status of the association for the quota request template.";
            defer GetAutoManagementConfiguration => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members OptInLevel, OptInType, NotificationArn, OptInStatus, ExclusionList. Pinned request/ownership contract: Retrieves information about your Service Quotas Automatic Management configuration. Automatic Management monitors your Service Quotas utilization and notifies you before you run out of your allocated quotas.";
            defer ListServiceQuotaIncreaseRequestsInTemplate => "Template rows include AwsRegion and global quota flag. A single local request scope cannot represent all template target Regions without per-item scope dispatch.";
            deny Mutating => [
                AssociateServiceQuotaTemplate, CreateSupportCase,
                DeleteServiceQuotaIncreaseRequestFromTemplate, DisassociateServiceQuotaTemplate,
                PutServiceQuotaIncreaseRequestIntoTemplate, RequestServiceQuotaIncrease,
                StartAutoManagement, StartQuotaUtilizationReport, StopAutoManagement, TagResource,
                UntagResource, UpdateAutoManagement,
            ];
            deny ReferenceData => [ListServices];
        }
    }

    "servicediscovery" {
        calls [
            arn("ListServices", "Services", "Arn")
                .input(&[Input::Filter("Filters", "Name", "RESOURCE_OWNER", &["SELF"])]),
            key("ListOperations", "Operations", &["Id"]),
        ];
        selectors [
            GetInstance, GetInstancesHealthStatus, GetNamespace, GetOperation, GetService,
            GetServiceAttributes, ListInstances,
        ];
        rules {
            defer ListNamespaces => "Namespaces have Type HTTP, DNS_PUBLIC or DNS_PRIVATE, corresponding to distinct canonical CFN namespace kinds. A single static per-operation kind would misclassify at least two variants; selecting only one type would silently omit namespace inventory. Requires per-item kind dispatch or finite typed request union.";
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceARN. Pinned purpose: Lists tags for the specified resource.";
            deny Mutating => [
                CreateHttpNamespace, CreatePrivateDnsNamespace, CreatePublicDnsNamespace, CreateService,
                DeleteNamespace, DeleteService, DeleteServiceAttributes, DeregisterInstance,
                RegisterInstance, TagResource, UntagResource, UpdateHttpNamespace,
                UpdateInstanceCustomHealthStatus, UpdatePrivateDnsNamespace, UpdatePublicDnsNamespace,
                UpdateService, UpdateServiceAttributes,
            ];
            deny Content => [DiscoverInstances, DiscoverInstancesRevision];
        }
    }

    "ses" {
        calls [
            template("ListConfigurationSets", "ConfigurationSets",
                "arn:{partition}:ses:{region}:{account}:configuration-set/{Name}", &["Name"]),
            template("ListIdentities", "Identities",
                "arn:{partition}:ses:{region}:{account}:identity/{$}", &["$"]),
            key("ListReceiptRuleSets", "RuleSets", &["Name"]),
            template("ListTemplates", "TemplatesMetadata",
                "arn:{partition}:ses:{region}:{account}:template/{Name}", &["Name"]),
            key("ListReceiptFilters", "Filters", &["Name"]).none(),
            key("ListCustomVerificationEmailTemplates", "CustomVerificationEmailTemplates",
                &["TemplateName"]),
        ];
        selectors [
            DescribeConfigurationSet, DescribeReceiptRule, DescribeReceiptRuleSet,
            GetIdentityDkimAttributes, GetIdentityMailFromDomainAttributes,
            GetIdentityNotificationAttributes, GetIdentityPolicies, ListIdentityPolicies,
            ReorderReceiptRuleSet, VerifyDomainDkim, VerifyEmailAddress,
        ];
        adjust [Adjustment::ExcludeMembers("ListCustomVerificationEmailTemplates", &["CustomVerificationEmailTemplates.FromEmailAddress"])];
        rules {
            defer DescribeActiveReceiptRuleSet => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Metadata, Rules. Pinned request/ownership contract: Returns the metadata and receipt rules for the receipt rule set that is currently active. For information about setting up receipt rule sets, see the Amazon SES Developer Guide . You can execute this operation no more than once per second.";
            defer GetAccountSendingEnabled => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Enabled. Pinned request/ownership contract: Returns the email sending status of the Amazon SES account for the current Region. You can execute this operation no more than once per second.";
            defer GetSendQuota => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Max24HourSend, MaxSendRate, SentLast24Hours. Pinned request/ownership contract: Provides the sending limits for the Amazon SES account. You can execute this operation no more than once per second.";
            defer GetSendStatistics => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members SendDataPoints. Pinned request/ownership contract: Provides sending statistics for the current Amazon Web Services Region. The result is a list of data points, representing the last two weeks of sending activity. Each data point in the list contains statistics for a 15-minute period of time. You can execute this operation no more than once per second.";
            defer ListVerifiedEmailAddresses => "Deprecated verified-email-only subset of ListIdentities; ListIdentities preserves email and domain identity inventory without silently dropping domain identities.";
            deny Mutating => [
                CloneReceiptRuleSet, CreateConfigurationSet, CreateConfigurationSetEventDestination,
                CreateConfigurationSetTrackingOptions, CreateCustomVerificationEmailTemplate,
                CreateReceiptFilter, CreateReceiptRule, CreateReceiptRuleSet, CreateTemplate,
                DeleteConfigurationSet, DeleteConfigurationSetEventDestination,
                DeleteConfigurationSetTrackingOptions, DeleteCustomVerificationEmailTemplate,
                DeleteIdentity, DeleteIdentityPolicy, DeleteReceiptFilter, DeleteReceiptRule,
                DeleteReceiptRuleSet, DeleteTemplate, DeleteVerifiedEmailAddress,
                PutConfigurationSetDeliveryOptions, PutIdentityPolicy, SendBounce,
                SendBulkTemplatedEmail, SendCustomVerificationEmail, SendEmail, SendRawEmail,
                SendTemplatedEmail, SetActiveReceiptRuleSet, SetIdentityDkimEnabled,
                SetIdentityFeedbackForwardingEnabled, SetIdentityHeadersInNotificationsEnabled,
                SetIdentityMailFromDomain, SetIdentityNotificationTopic, SetReceiptRulePosition,
                TestRenderTemplate, UpdateAccountSendingEnabled, UpdateConfigurationSetEventDestination,
            ];
            deny Content => [
                GetCustomVerificationEmailTemplate, GetIdentityVerificationAttributes, GetTemplate,
            ];
            deny Mutating => [
                UpdateConfigurationSetReputationMetricsEnabled, UpdateConfigurationSetSendingEnabled,
                UpdateConfigurationSetTrackingOptions, UpdateCustomVerificationEmailTemplate,
                UpdateReceiptRule, UpdateTemplate, VerifyDomainIdentity, VerifyEmailIdentity,
            ];
        }
    }

    "sesv2" {
        calls [
            template("ListConfigurationSets", "ConfigurationSets",
                "arn:{partition}:ses:{region}:{account}:configuration-set/{$}", &["$"]),
            key("ListContactLists", "ContactLists", &["ContactListName"]),
            key("ListDedicatedIpPools", "DedicatedIpPools", &["$"]),
            template("ListEmailIdentities", "EmailIdentities",
                "arn:{partition}:ses:{region}:{account}:identity/{IdentityName}",
                &["IdentityName"]),
            template("ListEmailTemplates", "TemplatesMetadata",
                "arn:{partition}:ses:{region}:{account}:template/{TemplateName}",
                &["TemplateName"]),
            key("ListMultiRegionEndpoints", "MultiRegionEndpoints", &["EndpointId"]),
            arn("ListTenants", "Tenants", "TenantArn"),
            key("GetDedicatedIps", "DedicatedIps", &["Ip"]),
            key("ListExportJobs", "ExportJobs", &["JobId"]),
            key("ListImportJobs", "ImportJobs", &["JobId"]),
            key("ListReputationEntities", "ReputationEntities", &["ReputationEntityReference",
                "ReputationEntityType"]),
            key("ListCustomVerificationEmailTemplates", "CustomVerificationEmailTemplates",
                &["TemplateName"]),
            key("ListDeliverabilityTestReports", "DeliverabilityTestReports", &["ReportId"]),
            key("ListRecommendations", "Recommendations", &["ResourceArn", "Type"]),
        ];
        selectors [
            BatchGetMetricData, GetBlacklistReports, GetConfigurationSet,
            GetConfigurationSetEventDestinations, GetContactList, GetDedicatedIp,
            GetDedicatedIpPool, GetDeliverabilityTestReport, GetDomainDeliverabilityCampaign,
            GetDomainStatisticsReport, GetEmailAddressInsights, GetEmailIdentity,
            GetEmailIdentityPolicies, GetExportJob, GetImportJob, GetMultiRegionEndpoint,
            GetReputationEntity, GetTenant, ListDomainDeliverabilityCampaigns, ListResourceTenants,
            ListTenantResources,
        ];
        adjust [Adjustment::ExcludeMembers("ListCustomVerificationEmailTemplates", &["CustomVerificationEmailTemplates.FromEmailAddress"]), Adjustment::ExcludeMembers("ListDeliverabilityTestReports", &["DeliverabilityTestReports.FromEmailAddress"]), Adjustment::PageSize("ListMultiRegionEndpoints", 100)];
        rules {
            defer GetAccount => "Account sending configuration has no immutable resource identifier in its output. Current identity grammar cannot use the implicit request account as a singleton key.";
            defer GetDeliverabilityDashboardOptions => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members DashboardEnabled, SubscriptionExpiryDate, AccountStatus, ActiveSubscribedDomains, PendingExpirationSubscribedDomains. Pinned request/ownership contract: Retrieve information about the status of the Deliverability dashboard for your account. When the Deliverability dashboard is enabled, you gain access to reputation, deliverability, and other metrics for the domains that you use to send email. You also gain the ability to perform predictive inbox placement tests. When you use the Deliverability dashboard, you pay a monthly subscription charge, in addition to any other fees that you accrue by using";
            deny Mutating => [
                AssociateEmailIdentityCertificate, CancelExportJob, CreateConfigurationSet,
                CreateConfigurationSetEventDestination, CreateContact, CreateContactList,
                CreateCustomVerificationEmailTemplate, CreateDedicatedIpPool,
                CreateDeliverabilityTestReport, CreateEmailIdentity, CreateEmailIdentityPolicy,
                CreateEmailTemplate, CreateExportJob, CreateImportJob, CreateMultiRegionEndpoint,
                CreateTenant, CreateTenantResourceAssociation, DeleteConfigurationSet,
                DeleteConfigurationSetEventDestination, DeleteContact, DeleteContactList,
                DeleteCustomVerificationEmailTemplate, DeleteDedicatedIpPool, DeleteEmailIdentity,
                DeleteEmailIdentityPolicy, DeleteEmailTemplate, DeleteMultiRegionEndpoint,
                DeleteSuppressedDestination, DeleteTenant, DeleteTenantResourceAssociation,
                DisassociateEmailIdentityCertificate,
            ];
            deny Content => [
                GetContact, GetCustomVerificationEmailTemplate, GetEmailTemplate, GetMessageInsights,
                GetSuppressedDestination,
            ];
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Retrieve a list of the tags (keys and values) that are associated with a specified resource. A tag is a label that you optionally define and associate with a resource. Each tag consists of a required tag key and an optional associated tag value . A tag key is a general label that acts as a category ";
            deny Content => [ListContacts, ListSuppressedDestinations];
            deny Mutating => [
                PutAccountDedicatedIpWarmupAttributes, PutAccountDetails, PutAccountPricingAttributes,
                PutAccountSendingAttributes, PutAccountSuppressionAttributes, PutAccountVdmAttributes,
                PutConfigurationSetArchivingOptions, PutConfigurationSetDeliveryOptions,
                PutConfigurationSetReputationOptions, PutConfigurationSetSendingOptions,
                PutConfigurationSetSuppressionOptions, PutConfigurationSetTrackingOptions,
                PutConfigurationSetVdmOptions, PutDedicatedIpInPool,
                PutDedicatedIpPoolScalingAttributes, PutDedicatedIpWarmupAttributes,
                PutDeliverabilityDashboardOption, PutEmailIdentityConfigurationSetAttributes,
                PutEmailIdentityDkimAttributes, PutEmailIdentityDkimSigningAttributes,
                PutEmailIdentityFeedbackAttributes, PutEmailIdentityMailFromAttributes,
                PutSuppressedDestination, PutTenantSuppressionAttributes, SendBulkEmail,
                SendCustomVerificationEmail, SendEmail, TagResource, TestRenderEmailTemplate,
                UntagResource, UpdateConfigurationSet, UpdateConfigurationSetEventDestination,
                UpdateContact, UpdateContactList, UpdateCustomVerificationEmailTemplate,
                UpdateEmailIdentityPolicy, UpdateEmailTemplate,
                UpdateReputationEntityCustomerManagedStatus, UpdateReputationEntityPolicy,
                PutAccountDeliveryAttributes,
            ];
        }
    }

    "shield" {
        calls [
            arn("ListProtectionGroups", "ProtectionGroups", "ProtectionGroupArn")
                .scope(Scope::Account),
            arn("ListProtections", "Protections", "ProtectionArn").scope(Scope::Account),
            key("ListAttacks", "AttackSummaries", &["AttackId"]).scope(Scope::Account),
        ];
        selectors [DescribeAttack, DescribeProtectionGroup, ListResourcesInProtectionGroup];
        rules {
            defer DescribeAttackStatistics => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members TimeRange, DataItems. Pinned request/ownership contract: Provides information about the number and type of attacks Shield has detected in the last year for all resources that belong to your account, regardless of whether you've defined Shield protections for them. This operation is available to Shield customers as well as to Shield Advanced customers. The operation returns data for the time range of midnight UTC, one year ago, to midnight UTC, today. For example, if the current time is 2020-10-26 15:39";
            defer DescribeDRTAccess => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members RoleArn, LogBucketList. Pinned request/ownership contract: Returns the current role and list of Amazon S3 log buckets used by the Shield Response Team (SRT) to access your Amazon Web Services account while assisting with attack mitigation.";
            defer DescribeEmergencyContactSettings => "Contains human emergency contact email/phone records, not resource configuration identity.";
            defer DescribeProtection => "Requires either ProtectionId or ResourceArn although both are optional in the pinned structure. ListProtections supplies the complete protection root.";
            defer DescribeSubscription => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Subscription. Pinned request/ownership contract: Provides details about the Shield Advanced subscription for an account.";
            defer GetSubscriptionState => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members SubscriptionState. Pinned request/ownership contract: Returns the SubscriptionState , either Active or Inactive .";
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceARN. Pinned purpose: Gets information about Amazon Web Services tags for a specified Amazon Resource Name (ARN) in Shield.";
            deny Mutating => [
                AssociateDRTLogBucket, AssociateDRTRole, AssociateHealthCheck,
                AssociateProactiveEngagementDetails, CreateProtection, CreateProtectionGroup,
                CreateSubscription, DeleteProtection, DeleteProtectionGroup, DeleteSubscription,
                DisableApplicationLayerAutomaticResponse, DisableProactiveEngagement,
                DisassociateDRTLogBucket, DisassociateDRTRole, DisassociateHealthCheck,
                EnableApplicationLayerAutomaticResponse, EnableProactiveEngagement, TagResource,
                UntagResource, UpdateApplicationLayerAutomaticResponse, UpdateEmergencyContactSettings,
                UpdateProtectionGroup, UpdateSubscription,
            ];
        }
    }

    "signer" {
        calls [
            arn("ListSigningProfiles", "profiles", "arn")
                .lower()
                .input(&[Input::Boolean("includeCanceled", true)])
                .tags("tags"),
            key("ListSigningJobs", "jobs", &["jobId"]).lower(),
        ];
        selectors [
            DescribeSigningJob, GetRevocationStatus, GetSigningPlatform, GetSigningProfile,
            ListProfilePermissions, SignPayload,
        ];
        rules {
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Returns a list of the tags associated with a signing profile resource.";
            deny Mutating => [
                AddProfilePermission, CancelSigningProfile, PutSigningProfile, RemoveProfilePermission,
                RevokeSignature, RevokeSigningProfile, StartSigningJob, TagResource, UntagResource,
            ];
            deny ReferenceData => [ListSigningPlatforms];
        }
    }

    "signer-data" {
        rules {
            defer GetRevocationStatus => "Required selectors signatureTimestamp, platformId, profileVersionArn, jobArn, certificateHashes are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members revokedEntities. Pinned purpose: Retrieves the revocation status for a signed artifact by checking if the signing profile, job, or certificate has been revoked.";
        }
    }

    "signin" {
        rules {
            defer GetConsoleAuthorizationConfiguration => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members targetId, scope, consoleAuthorizationEnabled. Pinned request/ownership contract: Get console authorization configuration with automatic scope detection";
            defer GetResourcePolicy => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members signinResourceBasedPolicy. Pinned request/ownership contract: Retrieve the account's consolidated SignIn resource-based policy";
            defer ListResourcePermissionStatements => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members permissionStatements, nextToken. Pinned request/ownership contract: Retrieve all permission statements in the account's SignIn resource-based policy";
            defer GetSession => "Requires a session identifier and returns session state without a reviewed account-owned resource identity binding.";
            defer ListSessions => "Returns session history without a reviewed account-owned resource identity contract; no inventory policy is approved.";
            deny Secret => [
                CreateBearerToken, CreateOAuth2Token, CreateOAuth2TokenWithIAM,
                CreateOAuth2TokenWithTokenExchange, IntrospectOAuth2TokenWithIAM,
                RevokeOAuth2TokenWithIAM,
            ];
            deny Mutating => [
                DeleteConsoleAuthorizationConfiguration, DeleteResourcePermissionStatement,
                PutConsoleAuthorizationConfiguration, PutResourcePermissionStatement,
                BatchRevokeSessions,
            ];
        }
    }

    "simpledbv2" {
        selectors [GetExport];
        rules {
            defer ListExports => "Service route is unconfirmed: the pinned endpoint tests publish only the us-east-1 exception https://sdb.amazonaws.com in the commercial partition, so no published case confirms the regional template https://sdb.{region}.amazonaws.com. Must gain a published commercial-partition regional case or a reviewed routing overlay before enabling; no unverified host is called. Response members exportSummaries (exportArn, exportStatus, requestedAt, domainName), nextToken. Pinned purpose: Lists all exports that were created.";
            deny Mutating => [StartDomainExport];
        }
    }

    "snow-device-management" {
        calls [
            arn("ListDevices", "devices", "managedDeviceArn").lower().tags("tags"),
            arn("ListTasks", "tasks", "taskArn").lower().tags("tags"),
        ];
        selectors [
            DescribeDevice, DescribeDeviceEc2Instances, DescribeExecution, DescribeTask,
            ListDeviceResources, ListExecutions,
        ];
        rules {
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Returns a list of tags for a managed device or task.";
            deny Mutating => [CancelTask, CreateTask, TagResource, UntagResource];
        }
    }

    "snowball" {
        calls [
            key("ListClusters", "ClusterListEntries", &["ClusterId"]),
            key("ListLongTermPricing", "LongTermPricingEntries", &["LongTermPricingId"]),
        ];
        selectors [
            DescribeAddress, DescribeCluster, DescribeJob, DescribeReturnShippingLabel,
            GetJobManifest, GetJobUnlockCode, GetSoftwareUpdates, ListClusterJobs,
            ListServiceVersions,
        ];
        rules {
            defer ListJobs => "The modeled US endpoints return jobs from all US Regions; regional persistence would misattribute and duplicate them. A geography-aware identity/scope contract is required.";
            defer GetSnowballUsage => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members SnowballLimit, SnowballsInUse. Pinned request/ownership contract: Returns information about the Snow Family service limit for your account, and also the number of Snow devices your account has in use. The default service limit for the number of Snow devices that you can have at one time is 1. If you want to increase your service limit, contact Amazon Web Services Support.";
            defer ListPickupLocations => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Addresses, NextToken. Pinned request/ownership contract: A list of locations from which the customer can choose to pickup a device.";
            deny Mutating => [
                CancelCluster, CancelJob, CreateAddress, CreateCluster, CreateJob,
                CreateLongTermPricing, CreateReturnShippingLabel, UpdateCluster, UpdateJob,
                UpdateJobShipmentState, UpdateLongTermPricing,
            ];
            deny Content => [DescribeAddresses];
            deny ReferenceData => [ListCompatibleImages];
        }
    }

    "socialmessaging" {
        calls [
            arn("ListLinkedWhatsAppBusinessAccounts", "linkedAccounts", "arn").lower(),
        ];
        selectors [
            DeprecateWhatsAppFlow, GetLinkedWhatsAppBusinessAccount,
            GetLinkedWhatsAppBusinessAccountPhoneNumber, GetWhatsAppBusinessPublicKey,
            GetWhatsAppCallPermission, GetWhatsAppFlow, GetWhatsAppFlowPreview,
            GetWhatsAppMessageMedia, GetWhatsAppMessageTemplate, ListWhatsAppFlowAssets,
            ListWhatsAppFlows, ListWhatsAppMessageTemplates, ListWhatsAppTemplateLibrary,
            PostWhatsAppMessageMedia, PublishWhatsAppFlow,
        ];
        rules {
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: List all tags associated with a resource, such as a phone number or WABA.";
            deny Mutating => [
                AssociateWhatsAppBusinessAccount, CreateWhatsAppDataset, CreateWhatsAppFlow,
                CreateWhatsAppMessageTemplate, CreateWhatsAppMessageTemplateFromLibrary,
                CreateWhatsAppMessageTemplateMedia, DeleteWhatsAppFlow, DeleteWhatsAppMessageMedia,
                DeleteWhatsAppMessageTemplate, DisassociateWhatsAppBusinessAccount,
                PutWhatsAppBusinessAccountEventDestinations, PutWhatsAppBusinessPublicKey,
                SendWhatsAppCallEvent, SendWhatsAppConversionEvent, SendWhatsAppMessage, TagResource,
                UntagResource, UpdateLinkedWhatsAppBusinessAccountPhoneNumber, UpdateWhatsAppFlow,
                UpdateWhatsAppFlowAssets, UpdateWhatsAppMessageTemplate,
            ];
        }
    }
}

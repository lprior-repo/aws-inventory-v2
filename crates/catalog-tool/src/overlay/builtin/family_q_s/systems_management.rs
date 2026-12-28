use super::construction::{Adjustment, Input, arn, correlated, correlated_request, key};
use crate::overlay::Scope;

policies! {
    "ssm" {
        calls [
            key("DescribeInstanceInformation", "InstanceInformationList", &["InstanceId"]),
            key("DescribeMaintenanceWindows", "WindowIdentities", &["WindowId"]),
            key("DescribeParameters", "Parameters", &["Name"]),
            key("DescribePatchBaselines", "BaselineIdentities", &["BaselineId"])
                .input(&[Input::Filter("Filters", "Key", "OWNER", &["Self"])]),
            key("ListAssociations", "Associations", &["AssociationId"]),
            arn("ListOpsMetadata", "OpsMetadataList", "OpsMetadataArn"),
            key("ListResourceDataSync", "ResourceDataSyncItems", &["SyncName", "SyncType"]),
            key("DescribeActivations", "ActivationList", &["ActivationId"]).tags("Tags"),
            key("ListCloudConnectors", "CloudConnectors", &["CloudConnectorId"]),
            key("DescribeInventoryDeletions", "InventoryDeletions", &["DeletionId"]),
            key("DescribePatchGroups", "Mappings", &["PatchGroup"]),
            key("ListComplianceSummaries", "ComplianceSummaryItems", &["ComplianceType"]),
            key("ListResourceComplianceSummaries", "ResourceComplianceSummaryItems",
                &["ComplianceType", "ResourceType", "ResourceId"]),
            correlated("ListAssociationVersions", "AssociationVersions", "AssociationId",
                &["AssociationVersion"])
                .input(&[Input::Parent("AssociationId", "ListAssociations", "AssociationId")]),
        ];
        selectors [
            DescribeAssociationExecutionTargets, DescribeAssociationExecutions,
            DescribeAutomationStepExecutions, DescribeDocument, DescribeDocumentPermission,
            DescribeEffectiveInstanceAssociations, DescribeEffectivePatchesForPatchBaseline,
            DescribeInstanceAssociationsStatus, DescribeInstancePatchStates,
            DescribeInstancePatchStatesForPatchGroup, DescribeInstancePatches,
            DescribeMaintenanceWindowExecutionTaskInvocations,
            DescribeMaintenanceWindowExecutionTasks, DescribeMaintenanceWindowExecutions,
            DescribeMaintenanceWindowsForTarget, DescribePatchGroupState, DescribePatchProperties,
            DescribeSessions, GetAutomationExecution, GetCalendarState, GetCloudConnector,
            GetConnectionStatus, GetDeployablePatchSnapshotForInstance, GetExecutionPreview,
            GetMaintenanceWindow, GetMaintenanceWindowExecution, GetMaintenanceWindowExecutionTask,
            GetMaintenanceWindowExecutionTaskInvocation, GetMaintenanceWindowTask, GetOpsMetadata,
            GetPatchBaseline, GetPatchBaselineForPatchGroup, GetServiceSetting,
            LabelParameterVersion, ListDocumentMetadataHistory, ListInventoryEntries,
            ListNodesSummary,
        ];
        tags [ListTagsForResource];
        adjust [Adjustment::ExcludeMembers("ListAssociationVersions", &["AssociationVersions.Parameters"])];
        rules {
            defer ListOpsItemRelatedItems => "Required selector OpsItemId is not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling. Pinned purpose: Lists related items for an OpsItem.";
            defer DescribeAssociation => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members AssociationDescription. Pinned request/ownership contract: Describes the association for the specified target or managed node. If you created the association by using the Targets parameter, then you must retrieve the association by using the association ID.";
            defer DescribeAutomationExecutions => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members AutomationExecutionMetadataList, NextToken. Pinned request/ownership contract: Provides details about all active and terminated Automation executions.";
            defer DescribeInstanceProperties => "Instance properties duplicate managed-instance inventory with different optional identity alternatives. DescribeInstanceInformation provides a stable InstanceId root; properties require an explicit documented join.";
            defer DescribeMaintenanceWindowSchedule => "Returns projected future scheduled execution times; these are derived occurrences rather than stable configured resources. DescribeMaintenanceWindows is the root.";
            deny Mutating => [
                AddTagsToResource, AssociateOpsItemRelatedItem, CancelCommand,
                CancelMaintenanceWindowExecution, CreateAssociation, CreateAssociationBatch,
                CreateCloudConnector, CreateDocument, CreateMaintenanceWindow, CreateOpsItem,
                CreateOpsMetadata, CreatePatchBaseline, CreateResourceDataSync, DeleteActivation,
                DeleteAssociation, DeleteCloudConnector, DeleteDocument, DeleteInventory,
                DeleteMaintenanceWindow, DeleteOpsItem, DeleteOpsMetadata, DeleteParameter,
                DeleteParameters, DeletePatchBaseline, DeleteResourceDataSync, DeleteResourcePolicy,
                DeregisterDefaultHostManagementConfiguration, DeregisterManagedInstance,
                DeregisterPatchBaselineForPatchGroup, DeregisterTargetFromMaintenanceWindow,
                DeregisterTaskFromMaintenanceWindow,
            ];
            deny Secret => [CreateActivation];
            deny ReferenceData => [DescribeAvailablePatches];
            deny Content => [DescribeOpsItems];
            defer GetDefaultPatchBaseline => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members BaselineId, OperatingSystem. Pinned request/ownership contract: Retrieves the default patch baseline. Amazon Web Services Systems Manager supports creating multiple default patch baselines. For example, you can create a default patch baseline for each operating system. If you don't specify an operating system value, the default patch baseline for Windows is returned.";
            defer ListDocumentVersions => "Required Name needs a callable in-service parent; ListDocuments is not in the callable inventory, so no owned parent binding exists.";
            defer ListNodes => "Nodes carry Owner and Region and can span an organization. Current per-operation account/Region scope cannot route each node to its actual owner/Region.";
            deny Mutating => [
                DisassociateOpsItemRelatedItem, ModifyDocumentPermission, PutComplianceItems,
                PutInventory, PutParameter, PutResourcePolicy,
                RegisterDefaultHostManagementConfiguration, RegisterDefaultPatchBaseline,
                RegisterPatchBaselineForPatchGroup, RegisterTargetWithMaintenanceWindow,
                RegisterTaskWithMaintenanceWindow,
            ];
            deny Secret => [GetAccessToken];
            deny Content => [
                GetCommandInvocation, GetDocument, GetInventory, GetInventorySchema, GetOpsItem,
                GetOpsSummary, GetParameter, GetParameterHistory, GetParameters, GetParametersByPath,
                GetResourcePolicies, ListCommandInvocations, ListCommands, ListComplianceItems,
                ListOpsItemEvents,
            ];
            defer ValidateCloudConnector => "Required selectors CloudConnectorId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ValidationFindings, NextToken. Pinned purpose: Validates the configuration and connectivity of a cloud connector.";
            deny Mutating => [
                RemoveTagsFromResource, ResetServiceSetting, ResumeSession, SendAutomationSignal,
                SendCommand, StartAccessRequest, StartAssociationsOnce, StartAutomationExecution,
                StartChangeRequestExecution, StartExecutionPreview, StartSession,
                StopAutomationExecution, TerminateSession, UnlabelParameterVersion, UpdateAssociation,
                UpdateAssociationStatus, UpdateCloudConnector, UpdateDocument,
                UpdateDocumentDefaultVersion, UpdateDocumentMetadata, UpdateMaintenanceWindow,
                UpdateMaintenanceWindowTarget, UpdateMaintenanceWindowTask, UpdateManagedInstanceRole,
                UpdateOpsItem, UpdateOpsMetadata, UpdatePatchBaseline, UpdateResourceDataSync,
                UpdateServiceSetting,
            ];
        }
    }

    "ssm-contacts" {
        calls [
            arn("ListContacts", "Contacts", "ContactArn"),
            arn("ListRotations", "Rotations", "RotationArn"),
            arn("ListEngagements", "Engagements", "EngagementArn"),
            arn("ListContactChannels", "ContactChannels", "ContactChannelArn")
                .input(&[Input::Parent("ContactId", "ListContacts", "ContactArn")]),
            arn("ListPagesByContact", "Pages", "PageArn")
                .input(&[Input::Parent("ContactId", "ListContacts", "ContactArn")]),
            arn("ListPagesByEngagement", "Pages", "PageArn")
                .input(&[Input::Parent("EngagementId", "ListEngagements", "EngagementArn")]),
            correlated("ListPageResolutions", "PageResolutions", "PageId", &["ContactArn", "Type"])
                .input(&[Input::Parent("PageId", "ListPagesByEngagement", "PageArn")]),
            key("ListRotationOverrides", "RotationOverrides", &["RotationOverrideId"])
                .input(&[Input::Parent("RotationId", "ListRotations", "RotationArn"),
                    Input::Timestamp("StartTime", 0, 0), Input::Timestamp("EndTime", 4_102_444_800,
                    0)]),
        ];
        selectors [
            ActivateContactChannel, DeactivateContactChannel, DescribeEngagement, DescribePage,
            GetContact, GetContactChannel, GetContactPolicy, GetRotation, GetRotationOverride,
            ListPreviewRotationShifts,
        ];
        adjust [Adjustment::ExcludeMembers("ListContactChannels", &["ContactChannels.DeliveryAddress.SimpleAddress"])];
        rules {
            defer ListPageReceipts => "receipt identity requires ReceiptTime; timestamp identity representation is unsupported";
            defer ListRotationShifts => "Computed shifts over a supplied time range are not stored inventory; the shift type alone does not identify a shift.";
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceARN. Pinned purpose: Lists the tags of a contact, escalation plan, rotation, or on-call schedule.";
            deny Mutating => [
                AcceptPage, CreateContact, CreateContactChannel, CreateRotation, CreateRotationOverride,
                DeleteContact, DeleteContactChannel, DeleteRotation, DeleteRotationOverride,
                PutContactPolicy, SendActivationCode, StartEngagement, StopEngagement, TagResource,
                UntagResource, UpdateContact, UpdateContactChannel, UpdateRotation,
            ];
        }
    }

    "ssm-guiconnect" {
        rules {
            defer GetConnectionRecordingPreferences => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ClientToken, ConnectionRecordingPreferences. Pinned request/ownership contract: Returns the preferences specified for recording RDP connections in the requesting Amazon Web Services account and Amazon Web Services Region.";
            deny Mutating => [
                DeleteConnectionRecordingPreferences, UpdateConnectionRecordingPreferences,
            ];
        }
    }

    "ssm-incidents" {
        calls [
            arn("ListResponsePlans", "responsePlanSummaries", "arn").lower(),
            arn("ListReplicationSets", "replicationSetArns", "$").lower(),
            arn("ListIncidentRecords", "incidentRecordSummaries", "arn").lower(),
        ];
        selectors [
            BatchGetIncidentFindings, GetIncidentRecord, GetReplicationSet, GetResourcePolicies,
            GetResponsePlan, GetTimelineEvent, ListIncidentFindings, ListRelatedItems,
            ListTimelineEvents,
        ];
        rules {
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags that are attached to the specified response plan or incident.";
            deny Mutating => [
                CreateReplicationSet, CreateResponsePlan, CreateTimelineEvent, DeleteIncidentRecord,
                DeleteReplicationSet, DeleteResourcePolicy, DeleteResponsePlan, DeleteTimelineEvent,
                PutResourcePolicy, StartIncident, TagResource, UntagResource, UpdateDeletionProtection,
                UpdateIncidentRecord, UpdateRelatedItems, UpdateReplicationSet, UpdateResponsePlan,
                UpdateTimelineEvent,
            ];
        }
    }

    "ssm-quicksetup" {
        selectors [GetConfiguration, GetConfigurationManager];
        tags [ListTagsForResource];
        rules {
            defer GetServiceSettings => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ServiceSettings. Pinned request/ownership contract: Returns settings configured for Quick Setup in the requesting Amazon Web Services account and Amazon Web Services Region.";
            deny Mutating => [
                CreateConfigurationManager, DeleteConfigurationManager, TagResource, UntagResource,
                UpdateConfigurationDefinition, UpdateConfigurationManager, UpdateServiceSettings,
            ];
            deny Secret => [ListConfigurationManagers, ListConfigurations];
            deny ReferenceData => [ListQuickSetupTypes];
        }
    }

    "ssm-sap" {
        calls [
            arn("ListApplications", "Applications", "Arn").tags("Tags"),
            arn("ListComponents", "Components", "Arn").tags("Tags"),
            arn("ListDatabases", "Databases", "Arn").tags("Tags"),
        ];
        selectors [
            GetComponent, GetConfigurationCheckOperation, GetOperation, GetResourcePermission,
            ListConfigurationCheckOperations, ListOperationEvents, ListOperations,
            ListSubCheckResults, ListSubCheckRuleResults,
        ];
        rules {
            defer GetApplication => "Requires one of ApplicationId, ApplicationArn or AppRegistryArn although no field is Smithy-required. ListApplications is the complete application root.";
            defer GetDatabase => "Requires one of DatabaseArn or ApplicationId+ComponentId+DatabaseId semantic alternatives. ListDatabases supplies summary inventory; no guessed empty request is executable.";
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists all tags on an SAP HANA application and/or database registered with AWS Systems Manager for SAP.";
            deny Mutating => [
                DeleteResourcePermission, DeregisterApplication, PutResourcePermission,
                RegisterApplication, StartApplication, StartApplicationRefresh,
                StartConfigurationChecks, StopApplication, TagResource, UntagResource,
                UpdateApplicationSettings,
            ];
            deny ReferenceData => [ListConfigurationCheckDefinitions];
        }
    }

    "sso" {
        selectors [ListAccountRoles, ListAccounts];
        rules {
            deny Secret => [GetRoleCredentials];
            deny Mutating => [Logout];
        }
    }

    "sso-admin" {
        calls [
            arn("ListInstances", "Instances", "InstanceArn"),
            arn("ListPermissionSets", "PermissionSets", "$")
                .input(&[Input::Parent("InstanceArn", "ListInstances", "InstanceArn")]),
            arn("ListApplications", "Applications", "ApplicationArn")
                .input(&[Input::Account("Filter.ApplicationAccount"), Input::Parent("InstanceArn",
                    "ListInstances", "InstanceArn")]),
            arn("ListTrustedTokenIssuers", "TrustedTokenIssuers", "TrustedTokenIssuerArn")
                .input(&[Input::Parent("InstanceArn", "ListInstances", "InstanceArn")]),
            correlated_request("ListAccountsForProvisionedPermissionSet", "AccountIds",
                &["InstanceArn", "PermissionSetArn"], &["$"])
                .input(&[Input::Parent("InstanceArn", "ListInstances", "InstanceArn"),
                    Input::Parent("PermissionSetArn", "ListPermissionSets", "$")]),
            correlated("ListApplicationAssignments", "ApplicationAssignments", "ApplicationArn",
                &["PrincipalId", "PrincipalType"])
                .input(&[Input::Parent("ApplicationArn", "ListApplications", "ApplicationArn")]),
            correlated("ListApplicationAccessScopes", "Scopes", "ApplicationArn", &["Scope"])
                .input(&[Input::Parent("ApplicationArn", "ListApplications", "ApplicationArn")]),
            correlated_request("ListAccountAssignments", "AccountAssignments", &["InstanceArn",
                "PermissionSetArn", "AccountId"], &["PrincipalId", "PrincipalType"])
                .input(&[Input::Context("InstanceArn", "ListAccountsForProvisionedPermissionSet",
                    "InstanceArn"), Input::Context("PermissionSetArn",
                    "ListAccountsForProvisionedPermissionSet", "PermissionSetArn"),
                    Input::Parent("AccountId", "ListAccountsForProvisionedPermissionSet", "$")]),
            correlated("ListApplicationAuthenticationMethods", "AuthenticationMethods",
                "ApplicationArn", &["AuthenticationMethodType"])
                .input(&[Input::Parent("ApplicationArn", "ListApplications", "ApplicationArn")]),
        ];
        selectors [
            DescribeAccountAssignmentCreationStatus, DescribeAccountAssignmentDeletionStatus,
            DescribeApplication, DescribeApplicationAssignment, DescribeApplicationProvider,
            DescribeInstance, DescribeInstanceAccessControlAttributeConfiguration,
            DescribePermissionSet, DescribePermissionSetProvisioningStatus, DescribeRegion,
            DescribeTrustedTokenIssuer, GetApplicationAccessScope,
            GetApplicationAssignmentConfiguration, GetApplicationAuthenticationMethod,
            GetApplicationGrant, GetApplicationSessionConfiguration,
            GetInlinePolicyForPermissionSet, GetPermissionsBoundaryForPermissionSet,
            ListAccountAssignmentCreationStatus, ListAccountAssignmentDeletionStatus,
            ListPermissionSetProvisioningStatus, ListRegions,
        ];
        tags [ListTagsForResource];
        rules {
            defer ListAccountAssignmentsForPrincipal => "Required PrincipalId (with PrincipalType) has no callable in-service parent: sso-admin does not list identity-store users or groups, so the principal is not bound to owned inventory.";
            defer ListApplicationAssignmentsForPrincipal => "Required PrincipalId (with PrincipalType) has no callable in-service parent: sso-admin does not list identity-store users or groups, so the principal is not bound to owned inventory.";
            defer ListApplicationGrants => "Grants is a union of grant variants (AuthorizationCode, JwtBearer, RefreshToken, TokenExchange) with no single required identity member, so no total item identity exists.";
            defer ListCustomerManagedPolicyReferencesInPermissionSet => "CustomerManagedPolicyReference.Path is optional in the model, so the (Name, Path) identity is not guaranteed non-null or unique per item.";
            defer ListManagedPoliciesInPermissionSet => "Returns AWS-managed policy references shared across all accounts (reference data, not owned inventory).";
            deny Mutating => [
                AddRegion, AttachCustomerManagedPolicyReferenceToPermissionSet,
                AttachManagedPolicyToPermissionSet, CreateAccountAssignment, CreateApplication,
                CreateApplicationAssignment, CreateInstance,
                CreateInstanceAccessControlAttributeConfiguration, CreatePermissionSet,
                CreateTrustedTokenIssuer, DeleteAccountAssignment, DeleteApplication,
                DeleteApplicationAccessScope, DeleteApplicationAssignment,
                DeleteApplicationAuthenticationMethod, DeleteApplicationGrant,
                DeleteInlinePolicyFromPermissionSet, DeleteInstance,
                DeleteInstanceAccessControlAttributeConfiguration, DeletePermissionSet,
                DeletePermissionsBoundaryFromPermissionSet, DeleteTrustedTokenIssuer,
                DetachCustomerManagedPolicyReferenceFromPermissionSet,
                DetachManagedPolicyFromPermissionSet,
            ];
            deny ReferenceData => [ListApplicationProviders];
            defer ListPermissionSetsProvisionedToAccount => "Required AccountId has no callable in-service parent: account IDs come from Organizations, not an sso-admin list op, so no owned parent binding exists.";
            deny Mutating => [
                ProvisionPermissionSet, PutApplicationAccessScope,
                PutApplicationAssignmentConfiguration, PutApplicationAuthenticationMethod,
                PutApplicationGrant, PutApplicationSessionConfiguration, PutInlinePolicyToPermissionSet,
                PutPermissionsBoundaryToPermissionSet, RemoveRegion, TagResource, UntagResource,
                UpdateApplication, UpdateInstance, UpdateInstanceAccessControlAttributeConfiguration,
                UpdatePermissionSet, UpdateTrustedTokenIssuer,
            ];
        }
    }

    "sso-oidc" {
        rules {
            deny Secret => [CreateToken, CreateTokenWithIAM, RegisterClient];
            deny Mutating => [StartDeviceAuthorization];
        }
    }

    "storage-gateway" {
        calls [
            arn("ListGateways", "Gateways", "GatewayARN").marker(),
            arn("ListFileShares", "FileShareInfoList", "FileShareARN").marker_next(),
            arn("ListFileSystemAssociations", "FileSystemAssociationSummaryList",
                "FileSystemAssociationARN")
                .marker_next(),
            arn("ListTapePools", "PoolInfos", "PoolARN").marker(),
            arn("ListTapes", "TapeInfos", "TapeARN").marker(),
            arn("ListVolumes", "VolumeInfos", "VolumeARN").marker(),
            arn("DescribeTapeArchives", "TapeArchives", "TapeARN").marker(),
            arn("ListAutomaticTapeCreationPolicies", "AutomaticTapeCreationPolicyInfos",
                "GatewayARN")
                .none(),
            arn("ListCacheReports", "CacheReportList", "CacheReportARN").marker().tags("Tags"),
        ];
        selectors [
            ActivateGateway, AssignTapePool, DescribeAvailabilityMonitorTest,
            DescribeBandwidthRateLimit, DescribeBandwidthRateLimitSchedule, DescribeCache,
            DescribeCacheReport, DescribeCachediSCSIVolumes, DescribeFileSystemAssociations,
            DescribeGatewayInformation, DescribeMaintenanceStartTime, DescribeNFSFileShares,
            DescribeSMBFileShares, DescribeSMBSettings, DescribeSnapshotSchedule,
            DescribeStorediSCSIVolumes, DescribeTapeRecoveryPoints, DescribeTapes,
            DescribeUploadBuffer, DescribeVTLDevices, DescribeWorkingStorage, ListLocalDisks,
            ListVolumeInitiators, ListVolumeRecoveryPoints, RefreshCache, ShutdownGateway,
        ];
        rules {
            deny Mutating => [
                AddCache, AddTagsToResource, AddUploadBuffer, AddWorkingStorage, AssociateFileSystem,
                AttachVolume, CancelArchival, CancelCacheReport, CancelRetrieval,
                CreateCachediSCSIVolume, CreateNFSFileShare, CreateSMBFileShare, CreateSnapshot,
                CreateSnapshotFromVolumeRecoveryPoint, CreateStorediSCSIVolume, CreateTapePool,
                CreateTapeWithBarcode, CreateTapes, DeleteAutomaticTapeCreationPolicy,
                DeleteBandwidthRateLimit, DeleteCacheReport, DeleteFileShare, DeleteGateway,
                DeleteSnapshotSchedule, DeleteTape, DeleteTapeArchive, DeleteTapePool, DeleteVolume,
                DetachVolume, DisableGateway, DisassociateFileSystem, EvictFilesFailingUpload,
            ];
            deny Secret => [DeleteChapCredentials, DescribeChapCredentials];
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceARN. Pinned purpose: Lists the tags that have been added to the specified resource. This operation is supported in storage gateways of all types.";
            deny Mutating => [
                JoinDomain, NotifyWhenUploaded, RemoveTagsFromResource, ResetCache,
                SetLocalConsolePassword, SetSMBGuestPassword, StartAvailabilityMonitorTest,
                StartCacheReport, StartGateway, UpdateAutomaticTapeCreationPolicy,
                UpdateBandwidthRateLimit, UpdateBandwidthRateLimitSchedule, UpdateFileSystemAssociation,
                UpdateGatewayInformation, UpdateGatewaySoftwareNow, UpdateMaintenanceStartTime,
                UpdateNFSFileShare, UpdateSMBFileShare, UpdateSMBFileShareVisibility,
                UpdateSMBLocalGroups, UpdateSMBSecurityStrategy, UpdateSnapshotSchedule,
                UpdateVTLDeviceType,
            ];
            deny Content => [RetrieveTapeArchive, RetrieveTapeRecoveryPoint];
            deny Secret => [UpdateChapCredentials];
        }
    }

    "supplychain" {
        calls [
            key("ListInstances", "instances", &["instanceId"]).lower(),
            arn("ListDataLakeNamespaces", "namespaces", "arn")
                .lower()
                .input(&[Input::Parent("instanceId", "ListInstances", "instanceId")])
                .query(&["instanceId", "name"]),
            arn("ListDataLakeDatasets", "datasets", "arn")
                .lower()
                .input(&[Input::Parent("instanceId", "ListDataLakeNamespaces", "instanceId"),
                    Input::Parent("namespace", "ListDataLakeNamespaces", "name")]),
        ];
        selectors [
            GetBillOfMaterialsImportJob, GetDataIntegrationFlowExecution,
            ListDataIntegrationFlowExecutions,
        ];
        rules {
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: List all the tags for an Amazon Web ServicesSupply Chain resource. You can list all the tags added to a resource. By listing the tags, developers can view the tag level information on a resource and perform actions such as, deleting a resource associated with a particular tag.";
            deny Mutating => [
                CreateBillOfMaterialsImportJob, CreateDataIntegrationFlow, CreateDataLakeDataset,
                CreateDataLakeNamespace, CreateInstance, DeleteDataIntegrationFlow,
                DeleteDataLakeDataset, DeleteDataLakeNamespace, DeleteInstance, GetDataIntegrationEvent,
                GetDataIntegrationFlow, GetDataLakeDataset, GetDataLakeNamespace, GetInstance,
                ListDataIntegrationEvents, ListDataIntegrationFlows, SendDataIntegrationEvent,
                TagResource, UntagResource, UpdateDataIntegrationFlow, UpdateDataLakeDataset,
                UpdateDataLakeNamespace, UpdateInstance,
            ];
        }
    }

    "support" {
        selectors [
            CompleteAttachmentUpload, DescribeAttachmentUploadStatus, DescribeCreateCaseOptions,
            DescribeSupportedLanguages, DescribeTrustedAdvisorCheckRefreshStatuses,
            DescribeTrustedAdvisorCheckResult, DescribeTrustedAdvisorCheckSummaries,
            DescribeTrustedAdvisorChecks, RefreshTrustedAdvisorCheck,
        ];
        rules {
            defer ResolveCase => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members initialCaseStatus, finalCaseStatus. Pinned request/ownership contract: Resolves a support case. This operation takes a caseId and returns the initial and final state of the case. You must have an Amazon Web Services Business Support+, Amazon Web Services Enterprise Support, or Amazon Web Services Unified Operations plan to use the Amazon Web Services Support API. If you're in an Amazon Web Services Region that doesn't offer one of these Amazon Web Services Support plans, or if you haven't transitioned to one of thes";
            deny Mutating => [AddAttachmentsToSet, AddCommunicationToCase, CreateCase];
            deny Content => [
                DescribeAttachment, DescribeCases, DescribeCommunications, GetAttachmentDownloadLink,
                GetAttachmentUploadLinks,
            ];
            deny ReferenceData => [DescribeServices, DescribeSeverityLevels];
        }
    }

    "support-app" {
        calls [
            key("ListSlackChannelConfigurations", "slackChannelConfigurations", &["teamId",
                "channelId"])
                .lower(),
            key("ListSlackWorkspaceConfigurations", "slackWorkspaceConfigurations", &["teamId"])
                .lower(),
        ];
        rules {
            defer GetAccountAlias => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members accountAlias. Pinned request/ownership contract: Retrieves the alias from an Amazon Web Services account ID. The alias appears in the Amazon Web Services Support App page of the Amazon Web Services Support Center. The alias also appears in Slack messages from the Amazon Web Services Support App.";
            deny Mutating => [
                CreateSlackChannelConfiguration, DeleteAccountAlias, DeleteSlackChannelConfiguration,
                DeleteSlackWorkspaceConfiguration, PutAccountAlias,
                RegisterSlackWorkspaceForOrganization, UpdateSlackChannelConfiguration,
            ];
        }
    }

    "supportauthz" {
        selectors [GetAction, GetSupportPermit, ListActions];
        tags [ListTagsForResource];
        rules {
            deny Mutating => [
                CreateSupportPermit, DeleteSupportPermit, RejectSupportPermitRequest, TagResource,
                UntagResource,
            ];
            deny Secret => [ListSupportPermitRequests, ListSupportPermits];
        }
    }

    "sustainability" {
        rules {
            deny Content => [
                GetEstimatedCarbonEmissions, GetEstimatedCarbonEmissionsDimensionValues,
                GetEstimatedWaterAllocation, GetEstimatedWaterAllocationDimensionValues,
            ];
        }
    }

    "swf" {
        rules {
            deny Content => [
                CountClosedWorkflowExecutions, CountOpenWorkflowExecutions, CountPendingActivityTasks,
                CountPendingDecisionTasks, DeprecateActivityType, DeprecateDomain,
                DeprecateWorkflowType, DescribeActivityType, DescribeDomain, DescribeWorkflowExecution,
                DescribeWorkflowType, GetWorkflowExecutionHistory, ListClosedWorkflowExecutions,
                ListOpenWorkflowExecutions, ListTagsForResource, PollForActivityTask,
                PollForDecisionTask, RecordActivityTaskHeartbeat, RespondActivityTaskCanceled,
                RespondActivityTaskCompleted, RespondActivityTaskFailed, RespondDecisionTaskCompleted,
                SignalWorkflowExecution, UndeprecateActivityType, UndeprecateDomain,
                UndeprecateWorkflowType,
            ];
            deny Mutating => [
                DeleteActivityType, DeleteWorkflowType, RegisterActivityType, RegisterDomain,
                RegisterWorkflowType, RequestCancelWorkflowExecution, StartWorkflowExecution,
                TagResource, TerminateWorkflowExecution, UntagResource,
            ];
        }
    }

    "synthetics" {
        calls [
            arn("ListGroups", "Groups", "Arn").scope(Scope::Account),
        ];
        selectors [GetGroup, ListAssociatedGroups, ListGroupResources];
        rules {
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Displays the tags associated with a canary or group.";
            deny Mutating => [
                AssociateResource, CreateCanary, CreateGroup, DeleteCanary, DeleteGroup,
                DisassociateResource, StartCanary, StartCanaryDryRun, StopCanary, TagResource,
                UntagResource, UpdateCanary,
            ];
            deny Content => [DescribeCanaries, DescribeCanariesLastRun, GetCanary, GetCanaryRuns];
            deny ReferenceData => [DescribeRuntimeVersions];
        }
    }
}

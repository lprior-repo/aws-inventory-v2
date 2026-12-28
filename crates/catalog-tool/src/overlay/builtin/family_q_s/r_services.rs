use super::construction::{Adjustment, Input, arn, correlated, key};
use crate::overlay::Scope;

policies! {
    "ram" {
        calls [
            arn("GetResourceShares", "resourceShares", "resourceShareArn")
                .lower()
                .input(&[Input::String("resourceOwner", "SELF")])
                .tags("tags"),
            arn("GetResourceShareInvitations", "resourceShareInvitations",
                "resourceShareInvitationArn")
                .lower(),
            key("ListPermissionAssociations", "permissions", &["resourceShareArn", "arn",
                "permissionVersion"])
                .lower()
                .input(&[Input::String("resourceOwner", "SELF")]),
            key("ListSourceAssociations", "sourceAssociations", &["resourceShareArn", "sourceId",
                "sourceType"])
                .lower(),
            key("ListReplacePermissionAssociationsWork", "replacePermissionAssociationsWorks",
                &["id"])
                .lower(),
        ];
        selectors [
            GetPermission, GetResourcePolicies, GetResourceShareAssociations,
            ListPendingInvitationResources, ListPermissionVersions, ListPrincipals,
            ListResourceSharePermissions, ListResources, PromotePermissionCreatedFromPolicy,
            PromoteResourceShareCreatedFromPolicy,
        ];
        rules {
            deny Mutating => [
                AcceptResourceShareInvitation, AssociateResourceShare, AssociateResourceSharePermission,
                CreatePermission, CreatePermissionVersion, CreateResourceShare, DeletePermission,
                DeletePermissionVersion, DeleteResourceShare, DisassociateResourceShare,
                DisassociateResourceSharePermission, EnableSharingWithAwsOrganization,
                RejectResourceShareInvitation, ReplacePermissionAssociations,
                SetDefaultPermissionVersion, TagResource, UntagResource, UpdatePermission,
                UpdateResourceShare,
            ];
            deny ReferenceData => [ListResourceTypes];
        }
    }

    "rbin" {
        selectors [GetRule, LockRule, UnlockRule];
        tags [ListTagsForResource];
        rules {
            deny Mutating => [CreateRule, DeleteRule, TagResource, UntagResource, UpdateRule];
        }
    }

    "rds-data" {
        selectors [CommitTransaction, RollbackTransaction];
        rules {
            deny Paid => [BatchExecuteStatement, ExecuteSql, ExecuteStatement];
            deny Mutating => [BeginTransaction];
        }
    }

    "redshift" {
        calls [
            arn("DescribeClusterSnapshots", "Snapshots", "SnapshotArn")
                .marker()
                .tags("Tags")
                .query(&["ClusterIdentifier"]),
            key("DescribeClusterParameterGroups", "ParameterGroups", &["ParameterGroupName"])
                .marker()
                .tags("Tags"),
            key("DescribeClusterSecurityGroups", "ClusterSecurityGroups",
                &["ClusterSecurityGroupName"])
                .marker()
                .tags("Tags"),
            key("DescribeClusterSubnetGroups", "ClusterSubnetGroups", &["ClusterSubnetGroupName"])
                .marker()
                .tags("Tags"),
            key("DescribeHsmClientCertificates", "HsmClientCertificates",
                &["HsmClientCertificateIdentifier"])
                .marker()
                .tags("Tags"),
            key("DescribeHsmConfigurations", "HsmConfigurations", &["HsmConfigurationIdentifier"])
                .marker()
                .tags("Tags"),
            key("DescribeEventSubscriptions", "EventSubscriptionsList", &["CustSubscriptionId"])
                .marker()
                .tags("Tags"),
            key("DescribeReservedNodes", "ReservedNodes", &["ReservedNodeId"]).marker(),
            key("DescribeEndpointAccess", "EndpointAccessList", &["EndpointName"]).marker(),
            arn("DescribeRedshiftIdcApplications", "RedshiftIdcApplications",
                "RedshiftIdcApplicationArn")
                .marker()
                .tags("Tags"),
            arn("DescribeIntegrations", "Integrations", "IntegrationArn").marker().tags("Tags"),
            key("DescribeScheduledActions", "ScheduledActions", &["ScheduledActionName"]).marker(),
            key("DescribeSnapshotCopyGrants", "SnapshotCopyGrants", &["SnapshotCopyGrantName"])
                .marker()
                .tags("Tags"),
            key("DescribeSnapshotSchedules", "SnapshotSchedules", &["ScheduleIdentifier"])
                .marker()
                .tags("Tags"),
            key("DescribeUsageLimits", "UsageLimits", &["UsageLimitId"]).marker().tags("Tags"),
            arn("DescribeInboundIntegrations", "InboundIntegrations", "IntegrationArn").marker(),
            arn("DescribeQev2IdcApplications", "Qev2IdcApplications", "Qev2IdcApplicationArn")
                .marker()
                .tags("Tags"),
            arn("DescribeDataSharesForProducer", "DataShares", "DataShareArn").marker(),
            key("DescribeEndpointAuthorization", "EndpointAuthorizationList", &["Grantor",
                "Grantee", "ClusterIdentifier"])
                .marker(),
            key("DescribeReservedNodeExchangeStatus", "ReservedNodeExchangeStatusDetails",
                &["ReservedNodeExchangeRequestId"])
                .marker()
                .input(&[Input::Parent("ReservedNodeId", "DescribeReservedNodes",
                    "ReservedNodeId")]),
            key("DescribeClusterDbRevisions", "ClusterDbRevisions", &["ClusterIdentifier"])
                .marker(),
            key("ListRecommendations", "Recommendations", &["Id"]).marker(),
        ];
        selectors [
            AuthorizeDataShare, AuthorizeEndpointAccess, AuthorizeSnapshotAccess,
            DeauthorizeDataShare, DescribeClusterParameters, DescribeDefaultClusterParameters,
            DescribeLoggingStatus, DescribeNodeConfigurationOptions, DescribePartners,
            DescribeResize, GetIdentityCenterAuthToken, GetReservedNodeExchangeConfigurationOptions,
            GetReservedNodeExchangeOfferings, GetResourcePolicy,
        ];
        tags [DescribeTags];
        rules {
            defer DescribeTableRestoreStatus => "Required selectors ClusterIdentifier or TableRestoreRequestId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling. Pinned purpose: Gets the status of a table restore request.";
            defer DescribeAccountAttributes => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members AccountAttributes. Pinned request/ownership contract: Returns a list of attributes attached to an account";
            deny Mutating => [
                AcceptReservedNodeExchange, AddPartner, AssociateDataShareConsumer,
                AuthorizeClusterSecurityGroupIngress, BatchDeleteClusterSnapshots,
                BatchModifyClusterSnapshots, CancelResize, CopyClusterSnapshot,
                CreateAuthenticationProfile, CreateClusterParameterGroup, CreateClusterSecurityGroup,
                CreateClusterSnapshot, CreateClusterSubnetGroup, CreateCustomDomainAssociation,
                CreateEndpointAccess, CreateEventSubscription, CreateHsmClientCertificate,
                CreateHsmConfiguration, CreateIntegration, CreateQev2IdcApplication,
                CreateRedshiftIdcApplication, CreateScheduledAction, CreateSnapshotCopyGrant,
                CreateSnapshotSchedule, CreateTags, CreateUsageLimit, DeleteAuthenticationProfile,
                DeleteClusterParameterGroup, DeleteClusterSecurityGroup, DeleteClusterSnapshot,
                DeleteClusterSubnetGroup, DeleteCustomDomainAssociation, DeleteEndpointAccess,
                DeleteEventSubscription, DeleteHsmClientCertificate, DeleteHsmConfiguration,
                DeleteIntegration, DeletePartner, DeleteQev2IdcApplication,
                DeleteRedshiftIdcApplication, DeleteResourcePolicy, DeleteScheduledAction,
                DeleteSnapshotCopyGrant, DeleteSnapshotSchedule, DeleteTags, DeleteUsageLimit,
                DeregisterNamespace,
            ];
            deny Secret => [CreateCluster, DeleteCluster, DescribeAuthenticationProfiles];
            defer DescribeCustomDomainAssociations => "Outer Associations group certificate ARN/expiry with CertificateAssociations[] resources. Flat item selection cannot flatten the nested domain/cluster entries while retaining outer certificate context for exact resource identity.";
            defer DescribeDataShares => "Without ProducerArn or ConsumerArn selector, datashares can include foreign producers/consumer associations. DescribeDataSharesForProducer is the scoped producer-owned root; a generic copy would attribute foreign ARNs to this account.";
            defer DescribeDataSharesForConsumer => "Returns datashares owned by other producer accounts. Consumer access is an association, not ownership of the DataShareArn; requires an association identity and cross-account target relation rather than a local datashare resource.";
            defer DescribeEvents => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Marker, Events. Pinned request/ownership contract: Returns events related to clusters, security groups, snapshots, and parameter groups for the past 14 days. Events specific to a particular cluster, security group, snapshot or parameter group can be obtained by providing the name as a parameter. By default, the past hour of events are returned.";
            defer DescribeStorage => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members TotalBackupSizeInMegaBytes, TotalProvisionedStorageInMegaBytes. Pinned request/ownership contract: Returns account level backups storage size and provisional storage.";
            deny ReferenceData => [
                DescribeClusterTracks, DescribeClusterVersions, DescribeEventCategories,
                DescribeOrderableClusterOptions, DescribeReservedNodeOfferings,
            ];
            deny Secret => [
                DescribeClusters, DisableSnapshotCopy, EnableSnapshotCopy, FailoverPrimaryCompute,
                GetClusterCredentials, GetClusterCredentialsWithIAM, ModifyCluster,
                ModifyClusterDbRevision, ModifyClusterIamRoles, ModifyClusterMaintenance,
                ModifySnapshotCopyRetentionPeriod, PauseCluster, RebootCluster,
            ];
            deny Mutating => [
                DisableLogging, DisassociateDataShareConsumer, EnableLogging, ModifyAquaConfiguration,
                ModifyAuthenticationProfile, ModifyClusterParameterGroup, ModifyClusterSnapshot,
                ModifyClusterSnapshotSchedule, ModifyClusterSubnetGroup, ModifyCustomDomainAssociation,
                ModifyEndpointAccess, ModifyEventSubscription, ModifyIntegration,
                ModifyLakehouseConfiguration, ModifyQev2IdcApplication, ModifyRedshiftIdcApplication,
                ModifyScheduledAction, ModifySnapshotSchedule, ModifyUsageLimit,
                PurchaseReservedNodeOffering, PutResourcePolicy, RegisterNamespace, RejectDataShare,
                ResetClusterParameterGroup, RestoreTableFromClusterSnapshot,
                RevokeClusterSecurityGroupIngress, RevokeEndpointAccess, RevokeSnapshotAccess,
                UpdatePartnerStatus, ModifyAccountAttributes,
            ];
            deny Secret => [
                ResizeCluster, RestoreFromClusterSnapshot, ResumeCluster, RotateEncryptionKey,
            ];
        }
    }

    "redshift-data" {
        rules {
            defer DescribeStatement => "Required selectors Id are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Id, SecretArn, DbUser, Database, ClusterIdentifier, Duration, Error, Status, CreatedAt, UpdatedAt, RedshiftPid, HasResultSet, QueryString, ResultRows, ResultSize, RedshiftQueryId, RedshiftQueryUuid, QueryParameters, SubStatements, WorkgroupName, ResultFormat, SessionId, ExecutionMode. Pinned purpose: Describes the details about a specific instance when a query was run by the Amazon Redshift Data API. The information includes when the query started, when it finished, the query status, the number of rows returned, and the SQL statement. For more in";
            deny Paid => [BatchExecuteStatement, ExecuteStatement];
            deny Mutating => [CancelStatement];
            deny Content => [
                DescribeTable, GetStatementResult, GetStatementResultV2, ListDatabases, ListSchemas,
                ListSessions, ListStatements, ListTables,
            ];
        }
    }

    "redshift-serverless" {
        calls [
            arn("ListNamespaces", "namespaces", "namespaceArn").lower(),
            arn("ListWorkgroups", "workgroups", "workgroupArn").lower(),
            arn("ListSnapshots", "snapshots", "snapshotArn").lower(),
            arn("ListEndpointAccess", "endpoints", "endpointArn").lower(),
            key("ListScheduledActions", "scheduledActions", &["namespaceName",
                "scheduledActionName"])
                .lower(),
            arn("ListUsageLimits", "usageLimits", "usageLimitArn").lower(),
            arn("ListReservations", "reservationsList", "reservationArn").lower(),
            key("ListCustomDomainAssociations", "associations", &["customDomainName",
                "workgroupName"])
                .lower(),
            key("ListManagedWorkgroups", "managedWorkgroups", &["managedWorkgroupId"]).lower(),
            key("ListRecoveryPoints", "recoveryPoints", &["recoveryPointId"]).lower(),
            arn("ListSnapshotCopyConfigurations", "snapshotCopyConfigurations",
                "snapshotCopyConfigurationArn")
                .lower(),
            key("ListTableRestoreStatus", "tableRestoreStatuses", &["tableRestoreRequestId"])
                .lower(),
        ];
        selectors [
            ConvertRecoveryPointToSnapshot, GetCustomDomainAssociation, GetEndpointAccess,
            GetIdentityCenterAuthToken, GetNamespace, GetRecoveryPoint, GetReservation,
            GetReservationOffering, GetResourcePolicy, GetScheduledAction, GetTableRestoreStatus,
            GetTrack, GetUsageLimit, GetWorkgroup,
        ];
        rules {
            defer GetSnapshot => "Requires one of snapshotName or snapshotArn; neither is marked required in the pinned structure. ListSnapshots provides the complete root; no single required-selector binding is asserted here.";
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags assigned to a resource.";
            deny Mutating => [
                CreateCustomDomainAssociation, CreateEndpointAccess, CreateNamespace, CreateReservation,
                CreateScheduledAction, CreateSnapshot, CreateSnapshotCopyConfiguration,
                CreateUsageLimit, CreateWorkgroup, DeleteCustomDomainAssociation, DeleteEndpointAccess,
                DeleteNamespace, DeleteResourcePolicy, DeleteScheduledAction, DeleteSnapshot,
                DeleteSnapshotCopyConfiguration, DeleteUsageLimit, DeleteWorkgroup, PutResourcePolicy,
                RestoreFromRecoveryPoint, RestoreFromSnapshot, RestoreTableFromRecoveryPoint,
                RestoreTableFromSnapshot, TagResource, UntagResource, UpdateCustomDomainAssociation,
                UpdateEndpointAccess, UpdateLakehouseConfiguration, UpdateNamespace,
                UpdateScheduledAction, UpdateSnapshot, UpdateSnapshotCopyConfiguration,
                UpdateUsageLimit, UpdateWorkgroup,
            ];
            deny Secret => [GetCredentials];
            deny ReferenceData => [ListReservationOfferings, ListTracks];
        }
    }

    "rekognition" {
        calls [
            key("ListCollections", "CollectionIds", &["$"]),
            arn("DescribeProjects", "ProjectDescriptions", "ProjectArn")
                .input(&[Input::Strings("Features", &["CUSTOM_LABELS", "CONTENT_MODERATION"])]),
            key("ListStreamProcessors", "StreamProcessors", &["Name"]),
            key("ListMediaAnalysisJobs", "MediaAnalysisJobs", &["JobId"]),
        ];
        selectors [
            DescribeCollection, DescribeDataset, DescribeStreamProcessor, DistributeDatasetEntries,
            GetCelebrityInfo, GetCelebrityRecognition, GetFaceDetection,
            GetFaceLivenessSessionResults, GetFaceSearch, GetLabelDetection, GetPersonTracking,
            GetSegmentDetection, GetTextDetection, IndexFaces, ListDatasetEntries,
            ListDatasetLabels, SearchUsers, SearchUsersByImage,
        ];
        tags [ListTagsForResource];
        rules {
            defer DescribeProjectVersions => "Required selectors ProjectArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ProjectVersionDescriptions, NextToken. Pinned purpose: Lists and describes the versions of an Amazon Rekognition project. You can specify up to 10 model or adapter versions in ProjectVersionArns . If you don't specify a value, descriptions for all model/adapter versions in the project are returned. This ";
            deny Mutating => [
                AssociateFaces, CopyProjectVersion, CreateCollection, CreateDataset,
                CreateFaceLivenessSession, CreateProject, CreateProjectVersion, CreateStreamProcessor,
                CreateUser, DeleteCollection, DeleteDataset, DeleteFaces, DeleteProject,
                DeleteProjectPolicy, DeleteProjectVersion, DeleteStreamProcessor, DeleteUser,
                DisassociateFaces, PutProjectPolicy, StartCelebrityRecognition,
            ];
            deny Paid => [
                CompareFaces, DetectCustomLabels, DetectFaces, DetectLabels, DetectModerationLabels,
                DetectProtectiveEquipment, DetectText, RecognizeCelebrities, SearchFaces,
                SearchFacesByImage,
            ];
            deny Content => [
                GetContentModeration, GetMediaAnalysisJob, ListFaces, ListProjectPolicies, ListUsers,
            ];
            deny Mutating => [
                StartContentModeration, StartFaceDetection, StartFaceSearch, StartLabelDetection,
                StartMediaAnalysisJob, StartPersonTracking, StartProjectVersion, StartSegmentDetection,
                StartStreamProcessor, StartTextDetection, StopProjectVersion, StopStreamProcessor,
                TagResource, UntagResource, UpdateDatasetEntries, UpdateStreamProcessor,
            ];
        }
    }

    "repostspace" {
        calls [
            arn("ListSpaces", "spaces", "arn").lower(),
        ];
        selectors [GetChannel, GetSpace, ListChannels];
        rules {
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Returns the tags that are associated with the AWS re:Post Private resource specified by the resourceArn. The only resource that can be tagged is a private re:Post.";
            deny Mutating => [
                BatchAddChannelRoleToAccessors, BatchAddRole, BatchRemoveChannelRoleFromAccessors,
                BatchRemoveRole, CreateChannel, CreateSpace, DeleteSpace, DeregisterAdmin,
                RegisterAdmin, SendInvites, TagResource, UntagResource, UpdateChannel, UpdateSpace,
            ];
        }
    }

    "resiliencehub" {
        calls [
            arn("ListApps", "appSummaries", "appArn").lower(),
            arn("ListResiliencyPolicies", "resiliencyPolicies", "policyArn").lower().tags("tags"),
            arn("ListAppAssessments", "assessmentSummaries", "assessmentArn").lower(),
            arn("ListRecommendationTemplates", "recommendationTemplates",
                "recommendationTemplateArn")
                .lower()
                .input(&[Input::Parent("assessmentArn", "ListAppAssessments", "assessmentArn")])
                .tags("tags"),
        ];
        selectors [
            DescribeApp, DescribeAppAssessment, DescribeAppVersion, DescribeAppVersionAppComponent,
            DescribeAppVersionResource, DescribeAppVersionResourcesResolutionStatus,
            DescribeAppVersionTemplate, DescribeDraftAppVersionResourcesImportStatus,
            DescribeMetricsExport, DescribeResiliencyPolicy,
            DescribeResourceGroupingRecommendationTask, ListAlarmRecommendations,
            ListAppAssessmentComplianceDrifts, ListAppAssessmentResourceDrifts,
            ListAppComponentCompliances, ListAppComponentRecommendations, ListAppInputSources,
            ListAppVersionAppComponents, ListAppVersionResourceMappings, ListAppVersionResources,
            ListAppVersions, ListSopRecommendations, ListTestRecommendations,
            ListUnsupportedAppVersionResources, PublishAppVersion, ResolveAppVersionResources,
        ];
        rules {
            defer ListMetrics => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members rows, nextToken. Pinned request/ownership contract: Lists the metrics that can be exported.";
            defer ListResourceGroupingRecommendations => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members groupingRecommendations, nextToken. Pinned request/ownership contract: Lists the resource grouping recommendations suggested by Resilience Hub for your application.";
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags for your resources in your Resilience Hub applications.";
            deny Mutating => [
                AcceptResourceGroupingRecommendations, AddDraftAppVersionResourceMappings,
                BatchUpdateRecommendationStatus, CreateApp, CreateAppVersionAppComponent,
                CreateAppVersionResource, CreateRecommendationTemplate, CreateResiliencyPolicy,
                DeleteApp, DeleteAppAssessment, DeleteAppInputSource, DeleteAppVersionAppComponent,
                DeleteAppVersionResource, DeleteRecommendationTemplate, DeleteResiliencyPolicy,
                ImportResourcesToDraftAppVersion, PutDraftAppVersionTemplate,
                RejectResourceGroupingRecommendations, RemoveDraftAppVersionResourceMappings,
                StartAppAssessment, StartMetricsExport, StartResourceGroupingRecommendationTask,
                TagResource, UntagResource, UpdateApp,
            ];
            deny ReferenceData => [ListSuggestedResiliencyPolicies];
            deny Mutating => [
                UpdateAppVersion, UpdateAppVersionAppComponent, UpdateAppVersionResource,
                UpdateResiliencyPolicy,
            ];
        }
    }

    "resiliencehubv2" {
        calls [
            key("ListSystems", "systemSummaries", &["systemId"]).lower(),
            arn("ListServices", "serviceSummaries", "serviceArn")
                .lower()
                .input(&[Input::Account("accountId")]),
            arn("ListPolicies", "policySummaries", "policyArn")
                .lower()
                .input(&[Input::Account("accountId")]),
            key("ListDependencies", "dependencySummaries", &["serviceArn", "dependencyId"]).lower(),
            correlated("ListTests", "tests", "serviceArn", &["testId"])
                .lower()
                .input(&[Input::Parent("serviceArn", "ListServices", "serviceArn")]),
            correlated("ListInputSources", "inputSourceSummaries", "serviceArn",
                &["inputSourceId"])
                .lower()
                .input(&[Input::Parent("serviceArn", "ListServices", "serviceArn")]),
        ];
        selectors [
            GetDependencyInsights, GetFailureModeFinding, GetPolicy, GetService, GetSystem, GetTest,
            GetTestRun, GetTestTemplate, GetUserJourney, ListAssertions, ListFailureModeAssessments,
            ListFailureModeFindings, ListPolicyEvents, ListResolvedTestRunTargetResources,
            ListServiceEvents, ListServiceFunctions, ListServiceTopologyEdges, ListSystemEvents,
            ListTestRunDependencies, ListTestRunEvents, ListTestRunSourceEvents, ListTestRunSources,
            ListTestRuns,
        ];
        rules {
            defer ListReports => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members reportGenerationResults, nextToken. Pinned request/ownership contract: List reports for a service, or all reports owned by the account if serviceArn is not provided.";
            defer ListResources => "resourceIdentifier is unique only within serviceFunctionId and that field is response-level, so items have no unique identity.";
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags for a resource.";
            defer ListTestSources => "TestSourceSummary carries no required identity field (successCriteriaAlarm and observabilityAlarm are both optional), so items have no unique identity.";
            defer ListUserJourneys => "Required systemArn would bind to ListSystems.systemArn, which is optional in SystemSummary; no guaranteed parent binding exists.";
            deny Mutating => [
                CreateAssertion, CreateInputSource, CreatePolicy, CreateReport, CreateService,
                CreateServiceFunction, CreateServiceFunctionResources, CreateSystem, CreateTest,
                CreateUserJourney, DeleteAssertion, DeleteInputSource, DeletePolicy, DeleteService,
                DeleteServiceFunction, DeleteServiceFunctionResources, DeleteSystem, DeleteTest,
                DeleteTestSources, DeleteUserJourney, ImportApp, ImportPolicy, PutTestSources,
                StartDependencyInsights,
            ];
            deny ReferenceData => [ListTestTemplates];
            deny Mutating => [
                StartFailureModeAssessment, StartTestRun, StopTestRun, TagResource, UntagResource,
                UpdateAssertion, UpdateDependency, UpdateFailureModeFinding, UpdatePolicy,
                UpdateService, UpdateServiceFunction, UpdateSystem, UpdateTest, UpdateUserJourney,
            ];
        }
    }

    "resource-explorer-2" {
        calls [
            arn("ListViews", "Views", "$"),
            arn("GetIndex", "$", "Arn").none().tags("Tags"),
            key("ListStreamingAccessForServices", "StreamingAccessForServices",
                &["ServicePrincipal"]),
        ];
        selectors [
            GetManagedView, GetResourceExplorerSetup, GetServiceView, GetView,
            ListIndexesForMembers, Search,
        ];
        rules {
            defer BatchGetView => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Views, Errors. Pinned request/ownership contract: Retrieves details about a list of views.";
            defer GetAccountLevelServiceConfiguration => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members OrgConfiguration. Pinned request/ownership contract: Retrieves the status of your account's Amazon Web Services service access, and validates the service linked role required to access the multi-account search feature. Only the management account can invoke this API call.";
            defer GetDefaultView => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ViewArn. Pinned request/ownership contract: Retrieves the Amazon Resource Name (ARN) of the view that is the default for the Amazon Web Services Region in which you call this operation. You can then call GetView to retrieve the details of that view.";
            defer GetServiceIndex => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Arn, Type. Pinned request/ownership contract: Retrieves information about the Resource Explorer index in the current Amazon Web Services Region. This operation returns the ARN and type of the index if one exists.";
            defer ListIndexes => "Returns indexes across Regions. Per-item Region and Arn do not belong to one request region; account scope would incorrectly globalize regional indexes. Requires per-item scope routing, not an arbitrary local-region key.";
            defer ListManagedViews => "AWS-managed view catalog, not account-owned mutable view inventory; ListViews is the customer-owned view root.";
            defer ListResources => "Heterogeneous Resource.Arn plus OwningAccountId/Region spans resource kinds and scopes. A static operation kind/scope would create incorrect resources; requires per-item canonical-kind and scope dispatch.";
            defer ListServiceIndexes => "Returns service-managed indexes with per-item Region; requires per-item scope routing rather than local-region or global relabeling.";
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags that are attached to the specified resource.";
            deny Mutating => [
                AssociateDefaultView, CreateIndex, CreateResourceExplorerSetup, CreateView, DeleteIndex,
                DeleteResourceExplorerSetup, DeleteView, DisassociateDefaultView, TagResource,
                UntagResource, UpdateIndexType, UpdateView,
            ];
            deny ReferenceData => [ListServiceViews, ListSupportedResourceTypes];
        }
    }

    "resource-groups" {
        calls [
            arn("ListGroups", "GroupIdentifiers", "GroupArn"),
            arn("ListTagSyncTasks", "TagSyncTasks", "TaskArn"),
        ];
        selectors [GetTagSyncTask, ListGroupingStatuses, SearchResources];
        rules {
            defer GetAccountSettings => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members AccountSettings. Pinned request/ownership contract: Retrieves the current status of optional features in Resource Groups.";
            defer GetGroup => "Requires one of Group (ARN/name) or deprecated GroupName despite neither being a Smithy required member; unrestricted empty request is invalid. ListGroups supplies the complete root.";
            defer GetGroupConfiguration => "Group selects a single resource group and is optional only in Smithy, not a complete root selector. Group-configuration detail needs a reviewed parent ARN binding.";
            defer GetGroupQuery => "Returns the group query expression, not resource metadata. A Group selector is semantically required despite optional modeling.";
            defer GetTags => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: Arn. Pinned purpose: Returns a list of tags that are associated with a resource group, specified by an Amazon resource name (ARN). Minimum permissions To run this command, you must have the following permissions: resource-groups:GetTags";
            defer ListGroupResources => "Heterogeneous group member ARNs need dynamic canonical kind dispatch; no single static resource kind can represent the memberships without an explicit parent-group association identity.";
            deny Mutating => [
                CancelTagSyncTask, CreateGroup, DeleteGroup, GroupResources, PutGroupConfiguration,
                StartTagSyncTask, Tag, UngroupResources, Untag, UpdateAccountSettings, UpdateGroup,
                UpdateGroupQuery,
            ];
        }
    }

    "resource-groups-tagging-api" {
        selectors [GetTagValues];
        rules {
            defer DescribeReportCreation => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Status, S3Location, StartDate, ErrorMessage. Pinned request/ownership contract: Describes the status of the StartReportCreation operation. You can call this operation only from the organization's management account and from the us-east-1 Region.";
            defer GetComplianceSummary => "ComplianceSummary aggregates by optional target, Region and resource type, rather than identifying an account-owned resource. Cross-account/Region aggregation cannot be given the caller request scope.";
            defer GetResources => "Heterogeneous ResourceTagMapping.ResourceARN rows have no single canonical resource kind. This is a tag-observation source, not a new AWS resource type; static per-operation kind mapping cannot attach each row to its existing canonical resource identity.";
            defer GetTagKeys => "Unique tag-key vocabulary is tag metadata, not independently owned AWS resource inventory.";
            defer ListRequiredTags => "Required-tag policy aggregates span organization targets and report output; not an account-owned resource root with a stable ARN.";
            deny Mutating => [StartReportCreation, TagResources, UntagResources];
        }
    }

    "rolesanywhere" {
        calls [
            arn("ListCrls", "crls", "crlArn").lower(),
            arn("ListProfiles", "profiles", "profileArn").lower(),
            arn("ListTrustAnchors", "trustAnchors", "trustAnchorArn").lower(),
            arn("ListSubjects", "subjects", "subjectArn").lower(),
        ];
        selectors [GetCrl, GetProfile, GetSubject, GetTrustAnchor];
        rules {
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags attached to the resource. Required permissions: rolesanywhere:ListTagsForResource .";
            deny Mutating => [
                CreateProfile, CreateTrustAnchor, DeleteAttributeMapping, DeleteCrl, DeleteProfile,
                DeleteTrustAnchor, DisableCrl, DisableProfile, DisableTrustAnchor, EnableCrl,
                EnableProfile, EnableTrustAnchor, ImportCrl, PutAttributeMapping,
                PutNotificationSettings, ResetNotificationSettings, TagResource, UntagResource,
                UpdateCrl, UpdateProfile, UpdateTrustAnchor,
            ];
        }
    }

    "route-53-domains" {
        selectors [
            CheckDomainAvailability, CheckDomainTransferability, GetDomainDetail, GetDomainPrices,
            GetDomainSuggestions, GetOperationDetail, PushDomain, RenewDomain,
            ResendOperationAuthorization, TransferDomain,
        ];
        rules {
            defer GetContactReachabilityStatus => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members domainName, status. Pinned request/ownership contract: For operations that require confirmation that the email address for the registrant contact is valid, such as registering a new domain, this operation returns information about whether the registrant contact has responded. If you want us to resend the email, use the ResendContactReachabilityEmail operation.";
            defer ListDomains => "route-53-domains has fixed control-plane routing (us-east-1), while the pinned endpoint rules are parameterized by Region and Account/HomeRegion uses caller home. Requires service-specific fixed routing; regional fan-out would misstate scope or fail.";
            defer ListOperations => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Operations, NextPageMarker. Pinned request/ownership contract: Returns information about all of the operations that return an operation ID and that have ever been performed on domains that were registered by the current account. This command runs only in the us-east-1 Region.";
            defer ListTagsForDomain => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: DomainName. Pinned purpose: This operation returns all of the tags that are associated with the specified domain. All tag operations are eventually consistent; subsequent operations might not immediately represent all issued operations.";
            defer ResendContactReachabilityEmail => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members domainName, emailAddress, isAlreadyVerified. Pinned request/ownership contract: For operations that require confirmation that the email address for the registrant contact is valid, such as registering a new domain, this operation resends the confirmation email to the current email address for the registrant contact.";
            defer ViewBilling => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members NextPageMarker, BillingRecords. Pinned request/ownership contract: Returns all the domain-related billing records for the current Amazon Web Services account for a specified period";
            deny Mutating => [
                AcceptDomainTransferFromAnotherAwsAccount, AssociateDelegationSignerToDomain,
                CancelDomainTransferToAnotherAwsAccount, DeleteDomain, DeleteTagsForDomain,
                DisableDomainAutoRenew, DisableDomainTransferLock,
                DisassociateDelegationSignerFromDomain, EnableDomainAutoRenew, EnableDomainTransferLock,
                RegisterDomain, RejectDomainTransferFromAnotherAwsAccount, RestoreDomain,
                UpdateDomainContact, UpdateDomainContactPrivacy, UpdateDomainNameservers,
                UpdateTagsForDomain,
            ];
            deny ReferenceData => [ListPrices];
            deny Content => [RetrieveDomainAuthCode];
            deny Secret => [TransferDomainToAnotherAwsAccount];
        }
    }

    "route53-recovery-cluster" {
        selectors [GetRoutingControlState];
        rules {
            defer ListRoutingControls => "Data-plane API requires a cluster endpoint from recovery-control-config DescribeCluster.ClusterEndpoints rather than the fixed regional endpoint. The current route catalog has no parent-derived endpoint injection; the configuration API ListRoutingControls is the safe root.";
            deny Mutating => [UpdateRoutingControlState, UpdateRoutingControlStates];
        }
    }

    "route53-recovery-control-config" {
        calls [
            arn("ListClusters", "Clusters", "ClusterArn").scope(Scope::Account),
            arn("ListControlPanels", "ControlPanels", "ControlPanelArn").scope(Scope::Account),
            arn("ListRoutingControls", "RoutingControls", "RoutingControlArn")
                .input(&[Input::Parent("ControlPanelArn", "ListControlPanels", "ControlPanelArn")])
                .scope(Scope::Account),
        ];
        selectors [
            DescribeCluster, DescribeControlPanel, DescribeRoutingControl, DescribeSafetyRule,
            GetResourcePolicy, ListAssociatedRoute53HealthChecks,
        ];
        rules {
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Lists the tags for a resource.";
            deny Mutating => [
                CreateCluster, CreateControlPanel, CreateRoutingControl, CreateSafetyRule,
                DeleteCluster, DeleteControlPanel, DeleteRoutingControl, DeleteSafetyRule, TagResource,
                UntagResource, UpdateCluster, UpdateControlPanel, UpdateRoutingControl,
                UpdateSafetyRule,
            ];
        }
    }

    "route53-recovery-readiness" {
        selectors [
            GetArchitectureRecommendations, GetCellReadinessSummary,
            GetReadinessCheckResourceStatus, GetReadinessCheckStatus,
            GetRecoveryGroupReadinessSummary,
        ];
        rules {
            defer GetCell => "Required selectors CellName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members CellArn, CellName, Cells, ParentReadinessScopes, Tags. Pinned purpose: Gets information about a cell including cell name, cell Amazon Resource Name (ARN), ARNs of nested cells for this cell, and a list of those cell ARNs with their associated recovery group ARNs.";
            defer GetReadinessCheck => "Required selectors ReadinessCheckName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ReadinessCheckArn, ReadinessCheckName, ResourceSet, Tags. Pinned purpose: Gets details about a readiness check.";
            defer GetRecoveryGroup => "Required selectors RecoveryGroupName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Cells, RecoveryGroupArn, RecoveryGroupName, Tags. Pinned purpose: Gets details about a recovery group, including a list of the cells that are included in it.";
            defer GetResourceSet => "Required selectors ResourceSetName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ResourceSetArn, ResourceSetName, ResourceSetType, Resources, Tags. Pinned purpose: Displays the details about a resource set, including a list of the resources in the set.";
            defer ListCells => "route53-recovery-readiness has fixed control-plane routing (us-west-2), while the pinned endpoint rules are parameterized by Region and Account/HomeRegion uses caller home. Requires service-specific fixed routing; regional fan-out would misstate scope or fail.";
            defer ListCrossAccountAuthorizations => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members CrossAccountAuthorizations, NextToken. Pinned request/ownership contract: Lists the cross-account readiness authorizations that are in place for an account.";
            defer ListReadinessChecks => "route53-recovery-readiness has fixed control-plane routing (us-west-2), while the pinned endpoint rules are parameterized by Region and Account/HomeRegion uses caller home. Requires service-specific fixed routing; regional fan-out would misstate scope or fail.";
            defer ListRecoveryGroups => "route53-recovery-readiness has fixed control-plane routing (us-west-2), while the pinned endpoint rules are parameterized by Region and Account/HomeRegion uses caller home. Requires service-specific fixed routing; regional fan-out would misstate scope or fail.";
            defer ListResourceSets => "route53-recovery-readiness has fixed control-plane routing (us-west-2), while the pinned endpoint rules are parameterized by Region and Account/HomeRegion uses caller home. Requires service-specific fixed routing; regional fan-out would misstate scope or fail.";
            defer ListTagsForResources => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Lists the tags for a resource.";
            deny Mutating => [
                CreateCell, CreateCrossAccountAuthorization, CreateReadinessCheck, CreateRecoveryGroup,
                CreateResourceSet, DeleteCell, DeleteCrossAccountAuthorization, DeleteReadinessCheck,
                DeleteRecoveryGroup, DeleteResourceSet, TagResource, UntagResource, UpdateCell,
                UpdateReadinessCheck, UpdateRecoveryGroup, UpdateResourceSet,
            ];
            deny ReferenceData => [ListRules];
        }
    }

    "route53globalresolver" {
        selectors [
            GetAccessToken, GetDNSView, GetFirewallDomainList, GetFirewallRule,
            GetHostedZoneAssociation, GetManagedFirewallDomainList, ListAccessTokens,
            ListFirewallDomains, ListManagedFirewallDomainLists,
        ];
        tags [ListTagsForResource];
        rules {
            defer GetAccessSource => "Required selectors accessSourceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members arn, cidr, createdAt, id, ipAddressType, name, dnsViewId, protocol, status, updatedAt. Pinned purpose: Retrieves information about an access source. Route 53 Global Resolver is a global service that supports resolvers in multiple Amazon Web Services Regions but you must specify the US East (Ohio) Region to create, update, or otherwise work with Route ";
            defer GetGlobalResolver => "Required selectors globalResolverId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members id, arn, clientToken, dnsName, observabilityRegion, name, description, regions, createdAt, updatedAt, status, ipv4Addresses, ipv6Addresses, ipAddressType. Pinned purpose: Retrieves information about a Route 53 Global Resolver instance. Route 53 Global Resolver is a global service that supports resolvers in multiple Amazon Web Services Regions but you must specify the US East (Ohio) Region to create, update, or otherwi";
            defer ListSharedDNSViews => "Shared DNS views are owned by another account and require fixed us-east-2 routing. Cannot relabel each foreign DNS view as a caller-owned regional resource.";
            defer GetCoreNetworkEndpoint => "Requires a core-network endpoint identifier not produced by a reviewed global resolver inventory root.";
            defer ListCoreNetworkEndpoints => "Requires a reviewed global network identity and complete endpoint-enumeration contract; none is available.";
            deny Mutating => [
                AssociateHostedZone, BatchCreateFirewallRule, BatchDeleteFirewallRule,
                BatchUpdateFirewallRule, CreateAccessSource, CreateAccessToken, CreateDNSView,
                CreateFirewallDomainList, CreateFirewallRule, CreateGlobalResolver, DeleteAccessSource,
                DeleteAccessToken, DeleteDNSView, DeleteFirewallDomainList, DeleteFirewallRule,
                DeleteGlobalResolver, DisableDNSView, DisassociateHostedZone, EnableDNSView,
                ImportFirewallDomains, TagResource, UntagResource, UpdateAccessSource,
                UpdateAccessToken, UpdateDNSView, UpdateFirewallDomains, UpdateFirewallRule,
                UpdateGlobalResolver, UpdateHostedZoneAssociation, CreateCoreNetworkEndpoint,
                DeleteCoreNetworkEndpoint, UpdateCoreNetworkEndpoint,
            ];
        }
    }

    "route53profiles" {
        calls [
            arn("ListProfiles", "ProfileSummaries", "Arn").query(&["Id"]),
            key("ListProfileAssociations", "ProfileAssociations", &["Id"])
                .query(&["ProfileId", "ResourceId"]),
            key("ListProfileResourceAssociations", "ProfileResourceAssociations", &["Id"])
                .input(&[Input::Parent("ProfileId", "ListProfiles", "Id")]),
        ];
        selectors [GetProfile, GetProfileAssociation, GetProfileResourceAssociation];
        rules {
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Lists the tags that you associated with the specified resource.";
            deny Mutating => [
                AssociateProfile, AssociateResourceToProfile, CreateProfile, DeleteProfile,
                DisassociateProfile, DisassociateResourceFromProfile, TagResource, UntagResource,
                UpdateProfileAssociation, UpdateProfileResourceAssociation,
            ];
        }
    }

    "route53resolver" {
        calls [
            arn("ListResolverEndpoints", "ResolverEndpoints", "Arn").query(&["Id"]),
            arn("ListResolverRules", "ResolverRules", "Arn").query(&["ResolverEndpointId", "Id"]),
            key("ListResolverRuleAssociations", "ResolverRuleAssociations", &["Id"])
                .query(&["ResolverRuleId", "VPCId"]),
            arn("ListResolverQueryLogConfigs", "ResolverQueryLogConfigs", "Arn").query(&["Id"]),
            key("ListResolverQueryLogConfigAssociations", "ResolverQueryLogConfigAssociations",
                &["Id"])
                .query(&["ResolverQueryLogConfigId", "ResourceId"]),
            arn("ListFirewallDomainLists", "FirewallDomainLists", "Arn"),
            arn("ListFirewallRuleGroups", "FirewallRuleGroups", "Arn").query(&["Id"]),
            arn("ListFirewallRuleGroupAssociations", "FirewallRuleGroupAssociations", "Arn")
                .query(&["FirewallRuleGroupId", "VpcId"]),
            arn("ListOutpostResolvers", "OutpostResolvers", "Arn"),
            key("ListFirewallConfigs", "FirewallConfigs", &["Id"]),
            key("ListResolverConfigs", "ResolverConfigs", &["Id"]),
            key("ListResolverDnssecConfigs", "ResolverDnssecConfigs", &["Id"]),
        ];
        selectors [
            GetFirewallConfig, GetFirewallRuleGroup, GetFirewallRuleGroupAssociation,
            GetFirewallRuleGroupPolicy, GetOutpostResolver, GetResolverConfig,
            GetResolverDnssecConfig, GetResolverEndpoint, GetResolverQueryLogConfig,
            GetResolverQueryLogConfigAssociation, GetResolverQueryLogConfigPolicy, GetResolverRule,
            GetResolverRuleAssociation, GetResolverRulePolicy, ListFirewallDomains,
            ListFirewallRules, ListResolverEndpointIpAddresses,
        ];
        adjust [Adjustment::RowPolicy { operation: "ListFirewallDomainLists", field: "ManagedOwnerName" }];
        rules {
            defer GetFirewallDomainList => "Required selectors FirewallDomainListId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members FirewallDomainList. Pinned purpose: Retrieves the specified firewall domain list.";
            deny Mutating => [
                AssociateFirewallRuleGroup, AssociateResolverEndpointIpAddress,
                AssociateResolverQueryLogConfig, AssociateResolverRule, BatchCreateFirewallRule,
                BatchDeleteFirewallRule, BatchUpdateFirewallRule, CreateFirewallDomainList,
                CreateFirewallRule, CreateFirewallRuleGroup, CreateOutpostResolver,
                CreateResolverEndpoint, CreateResolverQueryLogConfig, CreateResolverRule,
                DeleteFirewallDomainList, DeleteFirewallRule, DeleteFirewallRuleGroup,
                DeleteOutpostResolver, DeleteResolverEndpoint, DeleteResolverQueryLogConfig,
                DeleteResolverRule, DisassociateFirewallRuleGroup,
                DisassociateResolverEndpointIpAddress, DisassociateResolverQueryLogConfig,
                DisassociateResolverRule, ImportFirewallDomains, PutFirewallRuleGroupPolicy,
                PutResolverQueryLogConfigPolicy, PutResolverRulePolicy, TagResource, UntagResource,
                UpdateFirewallConfig, UpdateFirewallDomains, UpdateFirewallRule,
                UpdateFirewallRuleGroupAssociation,
            ];
            deny ReferenceData => [ListFirewallRuleTypes];
            defer ListFirewallRuleDomains => "Requires a firewall rule group identifier not supplied by a reviewed inventory binding; domain members lack a complete root-resource identity.";
            deny Mutating => [
                UpdateOutpostResolver, UpdateResolverConfig, UpdateResolverDnssecConfig,
                UpdateResolverEndpoint, UpdateResolverRule,
            ];
        }
    }

    "rtbfabric" {
        calls [
            key("ListRequesterGateways", "gatewayIds", &["$"]).lower(),
            key("ListResponderGateways", "gatewayIds", &["$"]).lower(),
        ];
        selectors [ListCertificateAssociations, ListLinkRoutingRules, ListLinks];
        tags [ListTagsForResource];
        rules {
            defer GetCertificateAssociation => "Required selectors gatewayId, acmCertificateArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members gatewayId, acmCertificateArn, status, associatedAt, updatedAt. Pinned purpose: Retrieves the details of a certificate association with a responder gateway.";
            defer GetInboundExternalLink => "Required selectors gatewayId, linkId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members gatewayId, linkId, status, domainName, flowModules, pendingFlowModules, attributes, createdAt, updatedAt, tags, logSettings, connectivityType. Pinned purpose: Retrieves information about an inbound external link.";
            defer GetLink => "Required selectors gatewayId, linkId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members gatewayId, peerGatewayId, status, createdAt, updatedAt, direction, flowModules, pendingFlowModules, attributes, logSettings, connectivityType, linkId, tags, httpResponderAllowed, timeoutInMillis. Pinned purpose: Retrieves information about a link between gateways. Returns detailed information about the link configuration, status, and associated gateways.";
            defer GetLinkRoutingRule => "Required selectors gatewayId, linkId, ruleId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members gatewayId, linkId, ruleId, priority, conditions, status, createdAt, updatedAt, tags. Pinned purpose: Retrieves the details of a routing rule for a link.";
            defer GetOutboundExternalLink => "Required selectors gatewayId, linkId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members gatewayId, linkId, status, publicEndpoint, flowModules, pendingFlowModules, attributes, createdAt, updatedAt, tags, logSettings, connectivityType. Pinned purpose: Retrieves information about an outbound external link.";
            defer GetRequesterGateway => "Required selectors gatewayId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members status, domainName, description, createdAt, updatedAt, vpcId, subnetIds, securityGroupIds, gatewayId, tags, activeLinksCount, totalLinksCount. Pinned purpose: Retrieves information about a requester gateway.";
            defer GetResponderGateway => "Required selectors gatewayId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members vpcId, subnetIds, securityGroupIds, status, description, createdAt, updatedAt, domainName, port, protocol, listenerConfig, trustStoreConfiguration, managedEndpointConfiguration, gatewayId, tags, activeLinksCount, totalLinksCount, linksRequestedCount, gatewayType, externalInboundEndpoint, clientRoutingPolicy. Pinned purpose: Retrieves information about a responder gateway.";
            defer GetAvailableModule => "Requires a module identifier; no reviewed account-wide module identity or inventory binding is available.";
            defer GetAvailableModuleVersion => "Requires module and version identifiers; no reviewed module-version inventory binding is available.";
            defer GetUpdate => "Requires gateway and update identifiers; no reviewed inventory enumeration provides the complete request binding.";
            defer ListAvailableModuleVersions => "Requires a module identifier; no reviewed module inventory binding is available.";
            defer ListAvailableModules => "Returns module reference data without a resource identity; no inventory policy is approved.";
            defer ListUpdates => "Requires a gateway identifier and returns update history; no reviewed gateway inventory binding is available.";
            deny Mutating => [
                AcceptLink, AssociateCertificate, CreateInboundExternalLink, CreateLink,
                CreateLinkRoutingRule, CreateOutboundExternalLink, CreateRequesterGateway,
                CreateResponderGateway, DeleteInboundExternalLink, DeleteLink, DeleteLinkRoutingRule,
                DeleteOutboundExternalLink, DeleteRequesterGateway, DeleteResponderGateway,
                DisassociateCertificate, RejectLink, TagResource, UntagResource, UpdateLink,
                UpdateLinkModuleFlow, UpdateLinkRoutingRule, UpdateRequesterGateway,
                UpdateResponderGateway, PutLinkFlows,
            ];
        }
    }

    "rum" {
        calls [
            key("ListAppMonitors", "AppMonitorSummaries", &["Id"]),
        ];
        selectors [
            BatchGetRumMetricDefinitions, GetAppMonitorData, GetResourcePolicy,
            ListRumMetricsDestinations,
        ];
        tags [ListTagsForResource];
        rules {
            defer GetAppMonitor => "Required selectors Name are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AppMonitor. Pinned purpose: Retrieves the complete configuration information for one app monitor.";
            deny Mutating => [
                BatchCreateRumMetricDefinitions, BatchDeleteRumMetricDefinitions, CreateAppMonitor,
                DeleteAppMonitor, DeleteResourcePolicy, DeleteRumMetricsDestination, PutResourcePolicy,
                PutRumEvents, PutRumMetricsDestination, TagResource, UntagResource, UpdateAppMonitor,
                UpdateRumMetricDefinition,
            ];
        }
    }
}

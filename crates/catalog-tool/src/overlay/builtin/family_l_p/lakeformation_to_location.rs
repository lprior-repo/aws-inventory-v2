use super::policy::{Id, Input, Resource};
use crate::classes::DenyReason;

services! {
    "lakeformation" {
        calls [
            Region ListResources("ResourceInfoList", Next,
                Arn["ResourceArn", "RoleArn", "VerificationStatus"]),
            Region ListLFTags("LFTags", Id::Key(&["CatalogId", "TagKey"]), Next,
                &["CatalogId", "TagKey"]),
            Region ListLFTagExpressions("LFTagExpressions", Id::Key(&["CatalogId", "Name"]), Next,
                &["CatalogId", "Name"]),
            Region DescribeResource("ResourceInfo", None,
                Arn["ResourceArn", "RoleArn", "VerificationStatus"],
                bindings: &[("ResourceArn", "ListResources", "ResourceArn")]),
        ]
        deny(DenyReason::Mutating) => [
            AddLFTagsToResource, AttachRLSPolicy, BatchGrantPermissions, BatchRevokePermissions,
            CancelTransaction, CommitTransaction, CreateDataCellsFilter, CreateLFTag,
            CreateLFTagExpression, CreateLakeFormationIdentityCenterConfiguration,
            CreateLakeFormationOptIn, CreateRLSPolicy, DeleteDataCellsFilter, DeleteLFTag,
            DeleteLFTagExpression, DeleteLakeFormationIdentityCenterConfiguration,
            DeleteLakeFormationOptIn, DeleteObjectsOnCancel, DeleteRLSPolicy, DeregisterResource,
            DetachRLSPolicy, ExtendTransaction, GrantPermissions, PutDataLakeSettings, RegisterResource,
            RemoveLFTagsFromResource, RevokePermissions, StartQueryPlanning, StartTransaction,
            UpdateDataCellsFilter, UpdateLFTag, UpdateLFTagExpression,
            UpdateLakeFormationIdentityCenterConfiguration, UpdateRLSPolicy, UpdateResource,
            UpdateTableObjects, UpdateTableStorageOptimizer,
        ],
        deny(DenyReason::Secret) => [
            AssumeDecoratedRoleWithSAML, GetGlueFunctionSessionContext,
            GetTemporaryDataLocationCredentials, GetTemporaryGlueFunctionCredentials,
            GetTemporaryGluePartitionCredentials, GetTemporaryGlueTableCredentials,
        ],
        summary => [
            DescribeLakeFormationIdentityCenterConfiguration, GetDataLakePrincipal, GetDataLakeSettings,
            ListDataCellsFilter, ListLakeFormationOptIns, ListPermissions, ListRLSPolicies,
            ListRLSPolicyAttachments, ListTransactions,
        ],
        context("ResourceArn") => [GetEffectivePermissionsForPath],
        context("TransactionId") => [DescribeTransaction],
        context("TableCatalogId, DatabaseName, TableName, Name") => [GetDataCellsFilter],
        context("TagKey") => [GetLFTag],
        context("Name") => [GetLFTagExpression, GetRLSPolicy],
        context("QueryId") => [GetQueryState, GetQueryStatistics],
        context("Resource") => [GetResourceLFTags],
        deny(DenyReason::Content) => [GetTableObjects, GetWorkUnitResults, GetWorkUnits],
        context("DatabaseName, TableName") => [ListTableStorageOptimizers],
        context("Expression") => [SearchDatabasesByLFTags, SearchTablesByLFTags],
    }

    "lambda-core" {
        calls [
            Region ListNetworkConnectors("NetworkConnectors", ("Marker", "NextMarker"),
                Arn["Arn", "Name", "Id", "Type", "State", "LatestVersionArn"]),
        ]
        deny(DenyReason::Mutating) => [
            CreateNetworkConnector, CreateRuntime, CreateRuntimeAlias, CreateRuntimeVersion,
            DeleteNetworkConnector, DeleteRuntime, DeleteRuntimeAlias, DeleteRuntimeVersion,
            RestoreRuntime, UpdateNetworkConnector, UpdateRuntime, UpdateRuntimeAlias,
            UpdateRuntimeVersion,
        ],
        defer("Runtime and connector detail needs a discovered identity/version and a separate output safety/identity contract; only connector summaries are authorized.") => [
            GetNetworkConnector, GetRuntime, GetRuntimeAlias, GetRuntimeVersion,
            ListNetworkConnectorVersions, ListRuntimeAliases, ListRuntimeVersions,
        ],
        deny(DenyReason::ReferenceData) => [ListRuntimes],
    }

    "lambda-microvms" {
        calls [
            Region ListMicrovms("items", LowerNext, Key["microvmId", "state", "imageArn"]),
            Region ListMicrovmImages("items", LowerNext, Arn["imageArn", "name", "state"]),
        ]
        deny(DenyReason::Mutating) => [
            CreateMicrovmAuthToken, CreateMicrovmImage, CreateMicrovmShellAuthToken, DeleteMicrovmImage,
            DeleteMicrovmImageVersion, ResumeMicrovm, RunMicrovm, SuspendMicrovm, TagResource,
            TerminateMicrovm, UntagResource, UpdateMicrovmImage, UpdateMicrovmImageVersion,
        ],
        defer("Image builds and versions require image identity/version context; microvm and customer-image summaries are the authorized resources.") => [
            GetMicrovm, GetMicrovmImage, GetMicrovmImageBuild, GetMicrovmImageVersion,
            ListMicrovmImageBuilds, ListMicrovmImageVersions, ListTags,
        ],
        deny(DenyReason::ReferenceData) => [ListManagedMicrovmImageVersions, ListManagedMicrovmImages],
    }

    "lambda-web" {
        calls [
            Region ListWebFunctions("functions", LowerNext,
                Arn["functionArn", "functionName", "state"]),
        ]
        deny(DenyReason::Mutating) => [
            CreateWebFunction, CreateWebFunctionEndpoint, CreateWebFunctionRevision,
            DeleteResourcePolicy, DeleteWebFunction, DeleteWebFunctionEndpoint,
            DeleteWebFunctionRevision, PutResourcePolicy, TagResource, UntagResource,
            UpdateWebFunctionEndpoint,
        ],
        defer("Revision/endpoint detail requires function context; function summaries do not authorize code or revision content reads.") => [
            GetResourcePolicy, GetWebAccountSettings, GetWebFunction, GetWebFunctionEndpoint,
            GetWebFunctionRevision, ListTags, ListWebFunctionEndpoints, ListWebFunctionRevisions,
        ],
    }

    "launch-wizard" {
        calls [
            Region ListDeployments("deployments", LowerNext,
                Key["id", "name", "workloadName", "patternName", "status"]),
        ]
        deny(DenyReason::Mutating) => [
            CreateDeployment, DeleteDeployment, TagResource, UntagResource, UpdateDeployment,
        ],
        context("deploymentId") => [GetDeployment, ListDeploymentEvents],
        context("workloadName, deploymentPatternName, deploymentPatternVersionName") => [
            GetDeploymentPatternVersion,
        ],
        context("workloadName") => [GetWorkload, ListWorkloadDeploymentPatterns],
        context("workloadName, deploymentPatternName") => [
            GetWorkloadDeploymentPattern, ListDeploymentPatternVersions,
        ],
        context("resourceArn") => [ListTagsForResource],
        summary => [ListWorkloads],
    }

    "lex-model-building-service" {
        deny(DenyReason::Mutating) => [
            CreateBotVersion, CreateIntentVersion, CreateSlotTypeVersion, DeleteBot, DeleteBotAlias,
            DeleteBotChannelAssociation, DeleteBotVersion, DeleteIntent, DeleteIntentVersion,
            DeleteSlotType, DeleteSlotTypeVersion, DeleteUtterances, PutBot, PutBotAlias, PutIntent,
            PutSlotType, StartImport, StartMigration, TagResource, UntagResource,
        ],
        context("name, versionOrAlias") => [GetBot],
        context("name, botName") => [GetBotAlias],
        context("botName") => [GetBotAliases],
        context("name, botName, botAlias") => [GetBotChannelAssociation],
        context("botName, botAlias") => [GetBotChannelAssociations],
        context("name") => [GetBotVersions, GetIntentVersions, GetSlotTypeVersions],
        context("signature") => [GetBuiltinIntent],
        summary => [GetBuiltinIntents, GetBuiltinSlotTypes, GetIntents, GetMigrations, GetSlotTypes],
        deny(DenyReason::Content) => [GetExport, GetIntent, GetSlotType, GetUtterancesView],
        context("importId") => [GetImport],
        context("migrationId") => [GetMigration],
        defer("Amazon Lex V1 was retired on September 15, 2025; GetBots lists retired bots, so the operation remains noncallable.") => [
            GetBots,
        ],
        context("resourceArn") => [ListTagsForResource],
    }

    "lex-models-v2" {
        calls [
            Region ListBots("botSummaries", LowerNext,
                Key["botId", "botName", "botStatus", "botType"]),
            Region ListBotAliases("botAliasSummaries", Id::Correlated(&["botId"], &["botAliasId"]), LowerNext,
                &["botAliasId", "botAliasName", "botVersion", "botAliasStatus"],
                bindings: &[("botId", "ListBots", "botId")]),
            Region ListBotVersions("botVersionSummaries", Id::Correlated(&["botId"], &["botVersion"]), LowerNext,
                &["botVersion", "botName", "botStatus"], bindings: &[("botId", "ListBots", "botId")]),
        ]
        deny(DenyReason::Mutating) => [
            BatchCreateCustomVocabularyItem, BatchDeleteCustomVocabularyItem,
            BatchUpdateCustomVocabularyItem, BuildBotLocale, CreateBot, CreateBotAlias, CreateBotLocale,
            CreateBotReplica, CreateBotVersion, CreateExport, CreateIntent, CreateResourcePolicy,
            CreateResourcePolicyStatement, CreateSlot, CreateSlotType, CreateTestSetDiscrepancyReport,
            CreateUploadUrl, DeleteBot, DeleteBotAlias, DeleteBotAnalyzerRecommendation,
            DeleteBotLocale, DeleteBotReplica, DeleteBotVersion, DeleteCustomVocabulary, DeleteExport,
            DeleteImport, DeleteIntent, DeleteResourcePolicy, DeleteResourcePolicyStatement, DeleteSlot,
            DeleteSlotType, DeleteTestSet, DeleteUtterances, GenerateBotElement, StartBotAnalyzer,
            StartBotRecommendation, StartBotResourceGeneration, StartImport, StartTestExecution,
            StartTestSetGeneration, StopBotAnalyzer, StopBotRecommendation, TagResource, UntagResource,
            UpdateBot, UpdateBotAlias, UpdateBotLocale, UpdateBotRecommendation, UpdateExport,
            UpdateIntent, UpdateResourcePolicy, UpdateSlot, UpdateSlotType, UpdateTestSet,
        ],
        context("botId") => [DescribeBot, ListBotAnalyzerHistory, ListBotReplicas],
        context("botAliasId, botId") => [DescribeBotAlias],
        context("botId, botAnalyzerRequestId") => [DescribeBotAnalyzerRecommendation],
        context("botId, botVersion, localeId") => [
            DescribeBotLocale, DescribeCustomVocabularyMetadata, ListBotRecommendations,
            ListBotResourceGenerations, ListCustomVocabularyItems, ListIntents, ListSlotTypes,
        ],
        context("botId, botVersion, localeId, botRecommendationId") => [
            DescribeBotRecommendation, ListRecommendedIntents,
        ],
        context("botId, replicaRegion") => [
            DescribeBotReplica, ListBotAliasReplicas, ListBotVersionReplicas,
        ],
        context("botId, botVersion, localeId, generationId") => [DescribeBotResourceGeneration],
        context("botId, botVersion") => [DescribeBotVersion, ListBotLocales],
        context("exportId") => [DescribeExport],
        context("importId") => [DescribeImport],
        context("intentId, botId, botVersion, localeId") => [DescribeIntent],
        context("resourceArn") => [DescribeResourcePolicy],
        context("slotId, botId, botVersion, localeId, intentId") => [DescribeSlot],
        context("slotTypeId, botId, botVersion, localeId") => [DescribeSlotType],
        context("testExecutionId") => [DescribeTestExecution, GetTestExecutionArtifactsUrl],
        context("testSetId") => [DescribeTestSet, ListTestSetRecords],
        context("testSetDiscrepancyReportId") => [DescribeTestSetDiscrepancyReport],
        context("testSetGenerationId") => [DescribeTestSetGeneration],
        context("botId, localeId, aggregationDuration") => [ListAggregatedUtterances],
        context("localeId") => [ListBuiltInIntents, ListBuiltInSlotTypes],
        summary => [ListExports, ListImports, ListTestExecutions, ListTestSets],
        context("botId, startDateTime, endDateTime, metrics") => [
            ListIntentMetrics, ListIntentStageMetrics, ListSessionMetrics, ListUtteranceMetrics,
        ],
        context("botId, startDateTime, endDateTime, intentPath") => [ListIntentPaths],
        context("botId, startDateTime, endDateTime") => [
            ListSessionAnalyticsData, ListUtteranceAnalyticsData,
        ],
        context("botId, botVersion, localeId, intentId") => [ListSlots],
        context("resourceARN") => [ListTagsForResource],
        context("testExecutionId, resultFilterBy") => [ListTestExecutionResultItems],
        context("botId, botVersion, localeId, botRecommendationId, filters") => [
            SearchAssociatedTranscripts,
        ],
    }

    "lex-runtime-service" {
        deny(DenyReason::Mutating) => [DeleteSession, PutSession],
        deny(DenyReason::Content) => [GetSession, PostContent, PostText],
    }

    "lex-runtime-v2" {
        deny(DenyReason::Mutating) => [DeleteSession, PutSession],
        deny(DenyReason::Content) => [GetSession, RecognizeText, RecognizeUtterance, StartConversation],
    }

    "license-manager-linux-subscriptions" {
        calls [
            Region ListLinuxSubscriptionInstances("Instances", Id::Key(&["AccountID", "Region", "InstanceID"]), Next,
                &["AccountID", "Region", "InstanceID", "AmiId", "InstanceType", "Status", "SubscriptionName"]),
            Region ListLinuxSubscriptions("Subscriptions", Id::Key(&["Name", "Type"]), Next,
                &["Name", "Type"]),
            Region ListRegisteredSubscriptionProviders("RegisteredSubscriptionProviders", Next,
                Arn["SubscriptionProviderArn", "SecretArn", "SubscriptionProviderStatus"]),
        ]
        deny(DenyReason::Mutating) => [
            DeregisterSubscriptionProvider, RegisterSubscriptionProvider, TagResource, UntagResource,
            UpdateServiceSettings,
        ],
        context("SubscriptionProviderArn") => [GetRegisteredSubscriptionProvider],
        summary => [GetServiceSettings],
        context("resourceArn") => [ListTagsForResource],
    }

    "license-manager-user-subscriptions" {
        calls [
            Region ListIdentityProviders("IdentityProviderSummaries", Next,
                Arn["IdentityProviderArn", "Status", "OwnerAccountId"]),
            Region ListInstances("InstanceSummaries", Id::Key(&["OwnerAccountId", "InstanceId"]), Next,
                &["OwnerAccountId", "InstanceId", "Status"]),
            Region ListLicenseServerEndpoints("LicenseServerEndpoints", Next, Arn[
                "LicenseServerEndpointArn", "IdentityProviderArn", "ServerType",
                "LicenseServerEndpointId", "LicenseServerEndpointProvisioningStatus",
            ]),
        ]
        deny(DenyReason::Mutating) => [
            AssociateUser, CreateLicenseServerEndpoint, DeleteLicenseServerEndpoint,
            DeregisterIdentityProvider, DisassociateUser, RegisterIdentityProvider,
            StartProductSubscription, StopProductSubscription, TagResource, UntagResource,
            UpdateIdentityProviderSettings,
        ],
        context("IdentityProvider") => [ListProductSubscriptions],
        context("ResourceArn") => [ListTagsForResource],
        context("InstanceId, IdentityProvider") => [ListUserAssociations],
    }

    license_manager {}

    "lightsail" {
        calls [
            Region GetInstances("instances", Page, Arn[
                "arn", "name", "resourceType", "blueprintId", "blueprintName", "bundleId",
                "ipAddressType", "username", "sshKeyName",
            ], tags: "tags"),
            Region GetDisks("disks", Page, Arn[
                "arn", "name", "resourceType", "state", "attachmentState", "autoMountStatus",
            ], tags: "tags"),
            Region GetDiskSnapshots("diskSnapshots", Page, Arn[
                "arn", "name", "resourceType", "state", "fromDiskName", "fromDiskArn",
                "fromInstanceName", "fromInstanceArn",
            ], tags: "tags"),
            Region GetInstanceSnapshots("instanceSnapshots", Page, Arn[
                "arn", "name", "resourceType", "state", "fromInstanceName", "fromInstanceArn",
                "fromBlueprintId", "fromBundleId",
            ], tags: "tags"),
            Region GetLoadBalancers("loadBalancers", Page, Arn[
                "arn", "name", "resourceType", "dnsName", "state", "ipAddressType", "tlsPolicyName",
            ], tags: "tags"),
            Region GetRelationalDatabaseSnapshots("relationalDatabaseSnapshots", Page, Arn[
                "arn", "name", "resourceType", "state", "fromRelationalDatabaseName",
                "fromRelationalDatabaseArn", "fromRelationalDatabaseBundleId",
                "fromRelationalDatabaseBlueprintId",
            ], tags: "tags"),
            Region GetStaticIps("staticIps", Page, Arn["arn", "name", "resourceType"]),
            Account GetDomains("domains", Page, Arn["arn", "name", "resourceType"], tags: "tags"),
            Region GetDistributions("distributions", Page, Arn[
                "arn", "name", "resourceType", "status", "domainName", "bundleId", "certificateName",
                "ipAddressType",
            ], tags: "tags"),
            Region GetBuckets("buckets", Page, Arn["arn", "resourceType", "bundleId", "name"], tags: "tags"),
            Region GetCertificates("certificates", Page,
                Arn["certificateArn", "certificateName", "domainName"], tags: "tags",
                fixed: &[Input::Boolean("includeCertificateDetails", false)]),
            Region GetAlarms("alarms", Page,
                Arn["arn", "name", "resourceType", "metricName", "state"], tags: "tags"),
            Region GetDisk("disk", None, Arn[
                "arn", "name", "resourceType", "state", "attachmentState", "autoMountStatus",
            ], tags: "tags",
                bindings: &[("diskName", "GetDisks", "name")]),
            Region GetDiskSnapshot("diskSnapshot", None, Arn[
                "arn", "name", "resourceType", "state", "fromDiskName", "fromDiskArn",
                "fromInstanceName", "fromInstanceArn",
            ], tags: "tags", bindings: &[("diskSnapshotName", "GetDiskSnapshots", "name")]),
            Account GetDomain("domain", None, Arn["arn", "name", "resourceType"], tags: "tags",
                bindings: &[("domainName", "GetDomains", "name")]),
            Region GetInstance("instance", None, Arn[
                "arn", "name", "resourceType", "blueprintId", "blueprintName", "bundleId",
                "ipAddressType", "username", "sshKeyName",
            ], tags: "tags", bindings: &[("instanceName", "GetInstances", "name")]),
            Region GetInstanceSnapshot("instanceSnapshot", None, Arn[
                "arn", "name", "resourceType", "state", "fromInstanceName", "fromInstanceArn",
                "fromBlueprintId", "fromBundleId",
            ], tags: "tags", bindings: &[("instanceSnapshotName", "GetInstanceSnapshots", "name")]),
            Region GetLoadBalancer("loadBalancer", None, Arn[
                "arn", "name", "resourceType", "dnsName", "state", "ipAddressType", "tlsPolicyName",
            ], tags: "tags",
                bindings: &[("loadBalancerName", "GetLoadBalancers", "name")]),
            Region GetRelationalDatabaseSnapshot("relationalDatabaseSnapshot", None, Arn[
                "arn", "name", "resourceType", "state", "fromRelationalDatabaseName",
                "fromRelationalDatabaseArn", "fromRelationalDatabaseBundleId",
                "fromRelationalDatabaseBlueprintId",
            ], tags: "tags",
                bindings: &[("relationalDatabaseSnapshotName", "GetRelationalDatabaseSnapshots", "name")]),
            Region GetStaticIp("staticIp", None, Arn["arn", "name", "resourceType"], bindings: &[("staticIpName", "GetStaticIps", "name")]),
            Region GetContainerServices("containerServices", Id::Arn("arn"), None,
                &["containerServiceName", "state", "power", "scale", "url", "createdAt"], tags: "tags",
                exclude: &["containerServices.currentDeployment.containers", "containerServices.nextDeployment.containers"]),
            Region GetContainerServiceDeployments("deployments", Id::Correlated(&["serviceName"], &["version"]), None,
                &["version", "state", "createdAt"],
                bindings: &[("serviceName", "GetContainerServices", "containerServiceName")],
                exclude: &["deployments.containers"]),
        ]
        deny(DenyReason::Mutating) => [
            AllocateStaticIp, AttachCertificateToDistribution, AttachDisk,
            AttachInstancesToLoadBalancer, AttachLoadBalancerTlsCertificate, AttachStaticIp,
            CloseInstancePublicPorts, CopySnapshot, CreateBucket, CreateBucketAccessKey,
            CreateCertificate, CreateCloudFormationStack, CreateContactMethod, CreateContainerService,
            CreateContainerServiceDeployment, CreateContainerServiceRegistryLogin, CreateDisk,
            CreateDiskFromSnapshot, CreateDiskSnapshot, CreateDistribution, CreateDomain,
            CreateDomainEntry, CreateGUISessionAccessDetails, CreateInstanceSnapshot, CreateInstances,
            CreateInstancesFromSnapshot, CreateKeyPair, CreateLoadBalancer,
            CreateLoadBalancerTlsCertificate, CreateRelationalDatabase,
            CreateRelationalDatabaseFromSnapshot, CreateRelationalDatabaseSnapshot, CreateSubdomain,
            DeleteAlarm, DeleteAutoSnapshot, DeleteBucket, DeleteBucketAccessKey, DeleteCertificate,
            DeleteContactMethod, DeleteContainerImage, DeleteContainerService, DeleteDisk,
            DeleteDiskSnapshot, DeleteDistribution, DeleteDomain, DeleteDomainEntry, DeleteInstance,
            DeleteInstanceSnapshot, DeleteKeyPair, DeleteKnownHostKeys, DeleteLoadBalancer,
            DeleteLoadBalancerTlsCertificate, DeleteRelationalDatabase,
            DeleteRelationalDatabaseSnapshot, DeleteSubdomain, DetachCertificateFromDistribution,
            DetachDisk, DetachInstancesFromLoadBalancer, DetachStaticIp, DisableAddOn, EnableAddOn,
            ExportSnapshot, ImportKeyPair, PutAlarm, PutInstancePublicPorts, RebootInstance,
            RebootRelationalDatabase, RegisterContainerImage, ReleaseStaticIp, ResetDistributionCache,
            SendContactMethodVerification, SetIpAddressType, SetResourceAccessForBucket,
            SetupInstanceHttps, StartGUISession, StartInstance, StartRelationalDatabase, StopGUISession,
            StopInstance, StopRelationalDatabase, TagResource, UntagResource, UpdateBucket,
            UpdateBucketBundle, UpdateContainerService, UpdateDistribution, UpdateDistributionBundle,
            UpdateDomainEntry, UpdateInstanceMetadataOptions, UpdateLoadBalancerAttribute,
            UpdateRelationalDatabase, UpdateRelationalDatabaseParameters, UpdateSubdomainAssociation,
        ],
        context("subdomainName") => [CheckSubdomainAvailability],
        deny(DenyReason::Secret) => [
            DownloadDefaultKeyPair, GetBucketAccessKeys, GetInstanceAccessDetails,
            GetRelationalDatabase, GetRelationalDatabaseMasterUserPassword, GetRelationalDatabases,
        ],
        summary => [
            GetActiveNames, GetBlueprints, GetBucketBundles, GetBundles, GetCloudFormationStackRecords,
            GetContactMethods, GetContainerAPIMetadata, GetContainerServicePowers,
            GetDistributionBundles, GetDistributionLatestCacheReset, GetExportSnapshotRecords,
            GetKeyPairs, GetLoadBalancerTlsPolicies, GetOperations, GetProfile, GetRegions,
            GetRelationalDatabaseBlueprints, GetRelationalDatabaseBundles, GetSubdomains, IsVpcPeered,
            PeerVpc, UnpeerVpc,
        ],
        context("resourceName") => [GetAutoSnapshots, GetOperationsForResource, GetSetupHistory],
        context("bucketName, metricName, startTime, endTime, period, statistics, unit") => [
            GetBucketMetricData,
        ],
        context("serviceName") => [GetContainerImages],
        deny(DenyReason::Content) => [GetContainerLog, GetRelationalDatabaseLogEvents],
        context("serviceName, metricName, startTime, endTime, period, statistics") => [
            GetContainerServiceMetricData,
        ],
        context("resourceName, startTime, endTime") => [GetCostEstimate],
        context("distributionName, metricName, startTime, endTime, period, unit, statistics") => [
            GetDistributionMetricData,
        ],
        context("instanceName") => [GetInstancePortStates, GetInstanceState],
        context("instanceName, metricName, period, startTime, endTime, unit, statistics") => [
            GetInstanceMetricData,
        ],
        context("keyPairName") => [GetKeyPair],
        context("loadBalancerName") => [GetLoadBalancerTlsCertificates],
        context("loadBalancerName, metricName, period, startTime, endTime, unit, statistics") => [
            GetLoadBalancerMetricData,
        ],
        context("operationId") => [GetOperation],
        context("relationalDatabaseName") => [
            GetRelationalDatabaseEvents, GetRelationalDatabaseLogStreams,
            GetRelationalDatabaseParameters,
        ],
        context("relationalDatabaseName, metricName, period, startTime, endTime, unit, statistics") => [
            GetRelationalDatabaseMetricData,
        ],
        context("portInfo, instanceName") => [OpenInstancePublicPorts],
        context("alarmName, state") => [TestAlarm],
    }

    "location" {
        calls [
            Region ListGeofenceCollections("Entries", Next, Key["CollectionName"]),
            Region ListMaps("Entries", Next, Key["MapName"]),
            Region ListPlaceIndexes("Entries", Next, Key["IndexName"]),
            Region ListRouteCalculators("Entries", Next, Key["CalculatorName"]),
            Region ListTrackers("Entries", Next, Key["TrackerName"]),
        ]
        deny(DenyReason::Mutating) => [
            AssociateTrackerConsumer, BatchDeleteDevicePositionHistory, BatchDeleteGeofence,
            BatchEvaluateGeofences, BatchGetDevicePosition, BatchPutGeofence, BatchUpdateDevicePosition,
            CancelJob, CreateGeofenceCollection, CreateKey, CreateMap, CreatePlaceIndex,
            CreateRouteCalculator, CreateTracker, DeleteGeofenceCollection, DeleteKey, DeleteMap,
            DeletePlaceIndex, DeleteRouteCalculator, DeleteTracker, DisassociateTrackerConsumer,
            PutGeofence, StartJob, TagResource, UntagResource, UpdateGeofenceCollection, UpdateKey,
            UpdateMap, UpdatePlaceIndex, UpdateRouteCalculator, UpdateTracker,
        ],
        deny(DenyReason::Paid) => [
            CalculateRoute, CalculateRouteMatrix, ForecastGeofenceEvents, GetPlace,
            SearchPlaceIndexForPosition, SearchPlaceIndexForSuggestions, SearchPlaceIndexForText,
        ],
        context("CollectionName") => [DescribeGeofenceCollection],
        deny(DenyReason::Secret) => [DescribeKey],
        context("MapName") => [DescribeMap],
        context("IndexName") => [DescribePlaceIndex],
        context("CalculatorName") => [DescribeRouteCalculator],
        context("TrackerName") => [DescribeTracker, ListTrackerConsumers],
        deny(DenyReason::Content) => [
            GetDevicePosition, GetDevicePositionHistory, GetGeofence, GetMapGlyphs, GetMapSprites,
            GetMapStyleDescriptor, GetMapTile, ListDevicePositions, ListGeofences,
        ],
        context("JobId") => [GetJob],
        summary => [ListJobs, ListKeys],
        context("ResourceArn") => [ListTagsForResource],
        context("TrackerName, DeviceState") => [VerifyDevicePosition],
    }
}

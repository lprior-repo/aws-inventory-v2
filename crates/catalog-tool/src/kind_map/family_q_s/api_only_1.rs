use crate::kind_map::ApiOnlyMapping;

pub(super) const ENTRIES: &[ApiOnlyMapping<'static>] = &[
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::RedshiftServerlessScheduledAction",
        reason: "Distinct API-managed RedshiftServerlessScheduledAction resource identified by namespaceName,scheduledActionName in redshift-serverless ListScheduledActions scheduledActions. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::RedshiftServerlessSnapshotCopyConfiguration",
        reason: "Distinct API-managed RedshiftServerlessSnapshotCopyConfiguration resource identified by @snapshotCopyConfigurationArn in redshift-serverless ListSnapshotCopyConfigurations snapshotCopyConfigurations. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::RedshiftServerlessTableRestore",
        reason: "Distinct API-managed RedshiftServerlessTableRestore resource identified by tableRestoreRequestId in redshift-serverless ListTableRestoreStatus tableRestoreStatuses. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::RedshiftServerlessUsageLimit",
        reason: "Distinct API-managed RedshiftServerlessUsageLimit resource identified by @usageLimitArn in redshift-serverless ListUsageLimits usageLimits. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::RedshiftSnapshot",
        reason: "Distinct API-managed RedshiftSnapshot resource identified by @SnapshotArn in redshift DescribeClusterSnapshots Snapshots. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::RedshiftSnapshotSchedule",
        reason: "Distinct API-managed RedshiftSnapshotSchedule resource identified by ScheduleIdentifier in redshift DescribeSnapshotSchedules SnapshotSchedules. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::RedshiftTableRestore",
        reason: "Distinct API-managed RedshiftTableRestore resource identified by TableRestoreRequestId in redshift DescribeTableRestoreStatus TableRestoreStatusDetails. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::RedshiftUsageLimit",
        reason: "Distinct API-managed RedshiftUsageLimit resource identified by UsageLimitId in redshift DescribeUsageLimits UsageLimits. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::RekognitionMediaAnalysisJob",
        reason: "Distinct API-managed RekognitionMediaAnalysisJob resource identified by JobId in rekognition ListMediaAnalysisJobs MediaAnalysisJobs. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::RekognitionFace",
        reason: "Distinct API-managed RekognitionFace resource identified by CollectionId,FaceId in rekognition ListFaces Faces. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::RekognitionUser",
        reason: "Distinct API-managed RekognitionUser resource identified by CollectionId,UserId in rekognition ListUsers Users. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::RekognitionProjectPolicy",
        reason: "Distinct API-managed RekognitionProjectPolicy resource identified by ProjectArn,PolicyName in rekognition ListProjectPolicies ProjectPolicies. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::RePostSpace",
        reason: "Distinct API-managed RePostSpace resource identified by @arn in repostspace ListSpaces spaces. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ResilienceHubAppAssessment",
        reason: "Distinct API-managed ResilienceHubAppAssessment resource identified by @assessmentArn in resiliencehub ListAppAssessments assessmentSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ResilienceHubDependency",
        reason: "Distinct API-managed ResilienceHubDependency resource identified by serviceArn,dependencyId in resiliencehubv2 ListDependencies dependencySummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ResilienceHubPolicy",
        reason: "Distinct API-managed ResilienceHubPolicy resource identified by @policyArn in resiliencehubv2 ListPolicies policySummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ResilienceHubRecommendationTemplate",
        reason: "Distinct API-managed ResilienceHubRecommendationTemplate resource identified by @recommendationTemplateArn in resiliencehub ListRecommendationTemplates recommendationTemplates. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ResilienceHubService",
        reason: "Distinct API-managed ResilienceHubService resource identified by @serviceArn in resiliencehubv2 ListServices serviceSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ResilienceHubSystem",
        reason: "Distinct API-managed ResilienceHubSystem resource identified by systemId in resiliencehubv2 ListSystems systemSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ResourceExplorerStreamingAccess",
        reason: "Distinct API-managed ResourceExplorerStreamingAccess resource identified by ServicePrincipal in resource-explorer-2 ListStreamingAccessForServices StreamingAccessForServices. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ResourceGroupTagSyncTask",
        reason: "Distinct API-managed ResourceGroupTagSyncTask resource identified by @TaskArn in resource-groups ListTagSyncTasks TagSyncTasks. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::RolesAnywhereSubject",
        reason: "Distinct API-managed RolesAnywhereSubject resource identified by @subjectArn in rolesanywhere ListSubjects subjects. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::Route53FirewallConfig",
        reason: "Distinct API-managed Route53FirewallConfig resource identified by Id in route53resolver ListFirewallConfigs FirewallConfigs. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
];

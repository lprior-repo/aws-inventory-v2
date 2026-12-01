use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "DescribeAccountCustomPermission",
            "Required selectors AwsAccountId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members CustomPermissionsName, RequestId, Status. Pinned purpose: Describes the custom permissions profile that is applied to an account.",
        ),
        (
            "DescribeAccountCustomization",
            "Required selectors AwsAccountId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Arn, AwsAccountId, Namespace, AccountCustomization, RequestId, Status. Pinned purpose: Describes the customizations associated with the provided Amazon Web Services account and Amazon Quick Sight namespace. The Quick Sight console evaluates which customizations to apply by running this API operation with the Resolved flag included. To ",
        ),
        (
            "DescribeAccountSettings",
            "Required selectors AwsAccountId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AccountSettings, RequestId, Status. Pinned purpose: Describes the settings that were used when your Quick Sight subscription was first created in this Amazon Web Services account.",
        ),
        (
            "DescribeAccountSubscription",
            "Required selectors AwsAccountId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AccountInfo, Status, RequestId. Pinned purpose: Use the DescribeAccountSubscription operation to receive a description of an Quick Sight account's subscription. A successful API call returns an AccountInfo object that includes an account's name, subscription status, authentication type, edition, a",
        ),
        (
            "DescribeActionConnector",
            "Required selectors AwsAccountId, ActionConnectorId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ActionConnector, RequestId, Status. Pinned purpose: Retrieves detailed information about an action connector, including its configuration, authentication settings, enabled actions, and current status.",
        ),
        (
            "DescribeActionConnectorPermissions",
            "Required selectors AwsAccountId, ActionConnectorId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Arn, ActionConnectorId, Permissions, RequestId, Status. Pinned purpose: Retrieves the permissions configuration for an action connector, showing which users, groups, and namespaces have access and what operations they can perform.",
        ),
        (
            "DescribeAgent",
            "Required selectors AgentId, AwsAccountId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Agent, RequestId. Pinned purpose: Describes an agent.",
        ),
        (
            "DescribeAgentPermissions",
            "Required selectors AgentId, AwsAccountId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Arn, AgentId, Permissions, RequestId. Pinned purpose: Describes the resource permissions for an agent.",
        ),
        (
            "DescribeAnalysis",
            "Required selectors AwsAccountId, AnalysisId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Analysis, Status, RequestId. Pinned purpose: Provides a summary of the metadata for an analysis.",
        ),
        (
            "DescribeAnalysisDefinition",
            "Required selectors AwsAccountId, AnalysisId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AnalysisId, Name, Errors, ResourceStatus, ThemeArn, Definition, Status, RequestId. Pinned purpose: Provides a detailed description of the definition of an analysis. If you do not need to know details about the content of an Analysis, for instance if you are trying to check the status of a recently created or updated Analysis, use the DescribeAnaly",
        ),
        (
            "DescribeAnalysisPermissions",
            "Required selectors AwsAccountId, AnalysisId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AnalysisId, AnalysisArn, Permissions, Status, RequestId. Pinned purpose: Provides the read and write permissions for an analysis.",
        ),
        (
            "DescribeApp",
            "Required selectors AwsAccountId, AppId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members App, RequestId. Pinned purpose: Describes an app.",
        ),
        (
            "DescribeAppPermissions",
            "Required selectors AwsAccountId, AppId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AppId, Arn, Permissions, RequestId. Pinned purpose: Describes the resource permissions for an app.",
        ),
        (
            "DescribeApprovalPolicy",
            "Required selectors PolicyId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Policy. Pinned purpose: Describes an approval policy in Quick Sight.",
        ),
        (
            "DescribeAssetBundleExportJob",
            "Required selectors AwsAccountId, AssetBundleExportJobId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members JobStatus, DownloadUrl, Errors, Arn, CreatedTime, AssetBundleExportJobId, AwsAccountId, ResourceArns, IncludeAllDependencies, ExportFormat, CloudFormationOverridePropertyConfiguration, RequestId, Status, IncludePermissions, IncludeTags, ValidationStrategy, Warnings, IncludeFolderMemberships, IncludeFolderMembers. Pinned purpose: Describes an existing export job. Poll job descriptions after a job starts to know the status of the job. When a job succeeds, a URL is provided to download the exported assets' data from. Download URLs are valid for five minutes after they are gener",
        ),
        (
            "DescribeAutomationJob",
            "Required selectors AwsAccountId, AutomationGroupId, AutomationId, JobId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Arn, CreatedAt, StartedAt, EndedAt, JobStatus, InputPayload, OutputPayload, RequestId. Pinned purpose: Retrieves the status and details of a specified automation job, including its status and outputs.",
        ),
        (
            "DescribeBrand",
            "Required selectors AwsAccountId, BrandId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members RequestId, BrandDetail, BrandDefinition. Pinned purpose: Describes a brand.",
        ),
        (
            "DescribeBrandAssignment",
            "Required selectors AwsAccountId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members RequestId, BrandArn. Pinned purpose: Describes a brand assignment.",
        ),
        (
            "DescribeBrandPublishedVersion",
            "Required selectors AwsAccountId, BrandId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members RequestId, BrandDetail, BrandDefinition. Pinned purpose: Describes the published version of the brand.",
        ),
        (
            "DescribeCustomPermissions",
            "Required selectors AwsAccountId, CustomPermissionsName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Status, CustomPermissions, RequestId. Pinned purpose: Describes a custom permissions profile.",
        ),
        (
            "DescribeDashboard",
            "Required selectors AwsAccountId, DashboardId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Dashboard, Status, RequestId. Pinned purpose: Provides a summary for a dashboard.",
        ),
        (
            "DescribeDashboardDefinition",
            "Required selectors AwsAccountId, DashboardId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members DashboardId, Errors, Name, ResourceStatus, ThemeArn, Definition, Status, RequestId, DashboardPublishOptions. Pinned purpose: Provides a detailed description of the definition of a dashboard. If you do not need to know details about the content of a dashboard, for instance if you are trying to check the status of a recently created or updated dashboard, use the DescribeDash",
        ),
        (
            "DescribeDashboardPermissions",
            "Required selectors AwsAccountId, DashboardId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members DashboardId, DashboardArn, Permissions, Status, RequestId, LinkSharingConfiguration. Pinned purpose: Describes read and write permissions for a dashboard.",
        ),
        (
            "DescribeDashboardSnapshotJob",
            "Required selectors AwsAccountId, DashboardId, SnapshotJobId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AwsAccountId, DashboardId, SnapshotJobId, UserConfiguration, SnapshotConfiguration, Arn, JobStatus, CreatedTime, LastUpdatedTime, RequestId, Status. Pinned purpose: Describes an existing snapshot job. Poll job descriptions after a job starts to know the status of the job. For information on available status codes, see JobStatus . Registered user support This API can be called as before to get status of a job sta",
        ),
        (
            "DescribeDashboardSnapshotJobResult",
            "Required selectors AwsAccountId, DashboardId, SnapshotJobId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Arn, JobStatus, CreatedTime, LastUpdatedTime, Result, ErrorInfo, RequestId, Status. Pinned purpose: Describes the result of an existing snapshot job that has finished running. A finished snapshot job will return a COMPLETED or FAILED status when you poll the job with a DescribeDashboardSnapshotJob API call. If the job has not finished running, this",
        ),
        (
            "DescribeDashboardsQAConfiguration",
            "Required selectors AwsAccountId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members DashboardsQAStatus, RequestId, Status. Pinned purpose: Describes an existing dashboard QA configuration.",
        ),
        (
            "DescribeDataSet",
            "Required selectors AwsAccountId, DataSetId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members DataSet, RequestId, Status. Pinned purpose: Describes a dataset.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "DeleteDlpSetting",
                "DeleteFlow",
                "DeleteFolder",
                "DeleteFolderMembership",
                "DeleteGroup",
                "DeleteGroupMembership",
                "DeleteIAMPolicyAssignment",
                "DeleteIdentityPropagationConfig",
                "DeleteKnowledgeBase",
                "DeleteLimitsProfile",
                "DeleteNamespace",
                "DeleteOAuthClientApplication",
                "DeleteRefreshSchedule",
                "DeleteRoleCustomPermission",
                "DeleteRoleMembership",
                "DeleteSpace",
                "DeleteTemplate",
                "DeleteTemplateAlias",
                "DeleteTheme",
                "DeleteThemeAlias",
                "DeleteTopic",
                "DeleteTopicRefreshSchedule",
                "DeleteTopicV2",
                "DeleteUser",
                "DeleteUserByPrincipalId",
                "DeleteUserCustomPermission",
                "DeleteVPCConnection",
            ],
        ),
        (DenyReason::Secret, &["DescribeAssetBundleImportJob"]),
    ],
};

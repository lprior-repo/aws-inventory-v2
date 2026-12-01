use crate::kind_map::source::operation;
use crate::kind_map::{ApiOnlyMapping, CfnMapping, OperationMapping};

pub(super) const CFN: &[CfnMapping<'static>] = &[
    CfnMapping::canonical("AWS::VpcLattice::AccessLogSubscription"),
    CfnMapping::canonical("AWS::VpcLattice::Rule"),
    CfnMapping::canonical("AWS::WellArchitected::Lens"),
    CfnMapping::canonical("AWS::WellArchitected::AgentProfile"),
    CfnMapping::canonical("AWS::WellArchitected::AgentGoal"),
    CfnMapping::canonical("AWS::Wisdom::Content"),
    CfnMapping::canonical("AWS::Wisdom::QuickResponse"),
    CfnMapping::canonical("AWS::WAFRegional::WebACLAssociation"),
];

pub(super) const API: &[ApiOnlyMapping<'static>] = &[
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::VpcLatticeTargetRegistration",
        reason: "A target-group registration includes target ID and optional port and is not the referenced target resource; no pinned CFN registration type exists.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkMailGroup",
        reason: "Organization-owned WorkMail group has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkMailUser",
        reason: "Organization-owned WorkMail user has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkMailResource",
        reason: "Organization-owned room or equipment has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkMailImpersonationRole",
        reason: "Organization-owned impersonation role is not an IAM role and has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkMailMailDomain",
        reason: "Organization-owned mail domain configuration has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkMailAvailabilityConfiguration",
        reason: "Redacted organization availability configuration has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkMailMobileDeviceAccessOverride",
        reason: "Organization/user/device access override has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkMailPersonalAccessToken",
        reason: "Token metadata has a stable token ID but contains no token credential; no pinned CFN type exists.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkMailAccessControlRule",
        reason: "Organization-owned named access rule has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkMailMobileDeviceAccessRule",
        reason: "Organization-owned device access rule has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkMailAlias",
        reason: "Organization/entity/alias metadata is a distinct association without a pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkMailGroupMember",
        reason: "Organization/group/member association has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkMailEntityGroup",
        reason: "Organization/entity/group association has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkMailMailboxPermission",
        reason: "Organization/entity/grantee permission has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkMailResourceDelegate",
        reason: "Organization/resource/delegate association has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WisdomImportJob",
        reason: "Knowledge-base import job summary is not Content and has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WickrBot",
        reason: "Network-owned bot metadata is distinct from users and has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::VoiceIDWatchlist",
        reason: "Domain watchlist configuration has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::VoiceIDSpeaker",
        reason: "Domain speaker summary identity has no pinned CFN type; no voiceprint is collected.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::VoiceIDFraudster",
        reason: "Domain fraudster summary identity has no pinned CFN type; no voiceprint is collected.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::VoiceIDFraudsterRegistrationJob",
        reason: "Registration job summary has no pinned CFN type and excludes enrollment files.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::VoiceIDSpeakerEnrollmentJob",
        reason: "Enrollment job summary has no pinned CFN type and excludes enrollment files.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkSpacesConnectClientAddIn",
        reason: "Directory-owned client add-in metadata has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkSpacesPoolSession",
        reason: "Pool session metadata has a stable session ID and no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkSpacesApplicationAssociation",
        reason: "Application/resource/type association has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkSpacesBundleAssociation",
        reason: "Bundle/application association has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkSpacesImageAssociation",
        reason: "Image/application association has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WorkSpacesWorkspaceAssociation",
        reason: "Workspace/application association has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WAFLoggingConfiguration",
        reason: "Classic global WebACL logging configuration is distinct from WebACL and has no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::WAFRegionalLoggingConfiguration",
        reason: "Classic regional WebACL logging configuration is distinct from WebACL and has no pinned CFN type.",
    },
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = &[
    operation(
        "vpc-lattice",
        "ListAccessLogSubscriptions",
        "AWS::VpcLattice::AccessLogSubscription",
    ),
    operation("vpc-lattice", "ListRules", "AWS::VpcLattice::Rule"),
    operation(
        "vpc-lattice",
        "ListTargets",
        "AWS::ApiOnly::VpcLatticeTargetRegistration",
    ),
    operation("workmail", "ListGroups", "AWS::ApiOnly::WorkMailGroup"),
    operation("workmail", "ListUsers", "AWS::ApiOnly::WorkMailUser"),
    operation(
        "workmail",
        "ListResources",
        "AWS::ApiOnly::WorkMailResource",
    ),
    operation(
        "workmail",
        "ListImpersonationRoles",
        "AWS::ApiOnly::WorkMailImpersonationRole",
    ),
    operation(
        "workmail",
        "ListMailDomains",
        "AWS::ApiOnly::WorkMailMailDomain",
    ),
    operation(
        "workmail",
        "ListAvailabilityConfigurations",
        "AWS::ApiOnly::WorkMailAvailabilityConfiguration",
    ),
    operation(
        "workmail",
        "ListMobileDeviceAccessOverrides",
        "AWS::ApiOnly::WorkMailMobileDeviceAccessOverride",
    ),
    operation(
        "workmail",
        "ListPersonalAccessTokens",
        "AWS::ApiOnly::WorkMailPersonalAccessToken",
    ),
    operation(
        "workmail",
        "ListAccessControlRules",
        "AWS::ApiOnly::WorkMailAccessControlRule",
    ),
    operation(
        "workmail",
        "ListMobileDeviceAccessRules",
        "AWS::ApiOnly::WorkMailMobileDeviceAccessRule",
    ),
    operation("workmail", "ListAliases", "AWS::ApiOnly::WorkMailAlias"),
    operation(
        "workmail",
        "ListGroupMembers",
        "AWS::ApiOnly::WorkMailGroupMember",
    ),
    operation(
        "workmail",
        "ListGroupsForEntity",
        "AWS::ApiOnly::WorkMailEntityGroup",
    ),
    operation(
        "workmail",
        "ListMailboxPermissions",
        "AWS::ApiOnly::WorkMailMailboxPermission",
    ),
    operation(
        "workmail",
        "ListResourceDelegates",
        "AWS::ApiOnly::WorkMailResourceDelegate",
    ),
    operation(
        "wellarchitected",
        "ListLenses",
        "AWS::WellArchitected::Lens",
    ),
    operation(
        "wellarchitected",
        "ListAgentProfiles",
        "AWS::WellArchitected::AgentProfile",
    ),
    operation(
        "wellarchitected",
        "ListAgentGoals",
        "AWS::WellArchitected::AgentGoal",
    ),
    operation("wisdom", "ListContents", "AWS::Wisdom::Content"),
    operation("wisdom", "ListQuickResponses", "AWS::Wisdom::QuickResponse"),
    operation("wisdom", "ListImportJobs", "AWS::ApiOnly::WisdomImportJob"),
    operation("wickr", "ListBots", "AWS::ApiOnly::WickrBot"),
    operation(
        "voice-id",
        "ListWatchlists",
        "AWS::ApiOnly::VoiceIDWatchlist",
    ),
    operation("voice-id", "ListSpeakers", "AWS::ApiOnly::VoiceIDSpeaker"),
    operation(
        "voice-id",
        "ListFraudsters",
        "AWS::ApiOnly::VoiceIDFraudster",
    ),
    operation(
        "voice-id",
        "ListFraudsterRegistrationJobs",
        "AWS::ApiOnly::VoiceIDFraudsterRegistrationJob",
    ),
    operation(
        "voice-id",
        "ListSpeakerEnrollmentJobs",
        "AWS::ApiOnly::VoiceIDSpeakerEnrollmentJob",
    ),
    operation(
        "workspaces",
        "DescribeConnectClientAddIns",
        "AWS::ApiOnly::WorkSpacesConnectClientAddIn",
    ),
    operation(
        "workspaces",
        "DescribeWorkspacesPoolSessions",
        "AWS::ApiOnly::WorkSpacesPoolSession",
    ),
    operation(
        "workspaces",
        "DescribeApplicationAssociations",
        "AWS::ApiOnly::WorkSpacesApplicationAssociation",
    ),
    operation(
        "workspaces",
        "DescribeBundleAssociations",
        "AWS::ApiOnly::WorkSpacesBundleAssociation",
    ),
    operation(
        "workspaces",
        "DescribeImageAssociations",
        "AWS::ApiOnly::WorkSpacesImageAssociation",
    ),
    operation(
        "workspaces",
        "DescribeWorkspaceAssociations",
        "AWS::ApiOnly::WorkSpacesWorkspaceAssociation",
    ),
    operation(
        "waf",
        "ListLoggingConfigurations",
        "AWS::ApiOnly::WAFLoggingConfiguration",
    ),
    operation(
        "waf-regional",
        "ListLoggingConfigurations",
        "AWS::ApiOnly::WAFRegionalLoggingConfiguration",
    ),
    operation(
        "waf-regional",
        "ListResourcesForWebACL",
        "AWS::WAFRegional::WebACLAssociation",
    ),
];

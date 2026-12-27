use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::source::api_only_rows;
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

pub(super) const API: &[ApiOnlyMapping<'static>] = api_only_rows![
    "AWS::ApiOnly::VpcLatticeTargetRegistration" => "A target-group registration includes target ID and optional port and is not the referenced target resource; no pinned CFN registration type exists.",
    "AWS::ApiOnly::WorkMailGroup" => "Organization-owned WorkMail group has no pinned CFN type.",
    "AWS::ApiOnly::WorkMailUser" => "Organization-owned WorkMail user has no pinned CFN type.",
    "AWS::ApiOnly::WorkMailResource" => "Organization-owned room or equipment has no pinned CFN type.",
    "AWS::ApiOnly::WorkMailImpersonationRole" => "Organization-owned impersonation role is not an IAM role and has no pinned CFN type.",
    "AWS::ApiOnly::WorkMailMailDomain" => "Organization-owned mail domain configuration has no pinned CFN type.",
    "AWS::ApiOnly::WorkMailAvailabilityConfiguration" => "Redacted organization availability configuration has no pinned CFN type.",
    "AWS::ApiOnly::WorkMailMobileDeviceAccessOverride" => "Organization/user/device access override has no pinned CFN type.",
    "AWS::ApiOnly::WorkMailPersonalAccessToken" => "Token metadata has a stable token ID but contains no token credential; no pinned CFN type exists.",
    "AWS::ApiOnly::WorkMailAccessControlRule" => "Organization-owned named access rule has no pinned CFN type.",
    "AWS::ApiOnly::WorkMailMobileDeviceAccessRule" => "Organization-owned device access rule has no pinned CFN type.",
    "AWS::ApiOnly::WorkMailAlias" => "Organization/entity/alias metadata is a distinct association without a pinned CFN type.",
    "AWS::ApiOnly::WorkMailGroupMember" => "Organization/group/member association has no pinned CFN type.",
    "AWS::ApiOnly::WorkMailEntityGroup" => "Organization/entity/group association has no pinned CFN type.",
    "AWS::ApiOnly::WorkMailMailboxPermission" => "Organization/entity/grantee permission has no pinned CFN type.",
    "AWS::ApiOnly::WorkMailResourceDelegate" => "Organization/resource/delegate association has no pinned CFN type.",
    "AWS::ApiOnly::WisdomImportJob" => "Knowledge-base import job summary is not Content and has no pinned CFN type.",
    "AWS::ApiOnly::WickrBot" => "Network-owned bot metadata is distinct from users and has no pinned CFN type.",
    "AWS::ApiOnly::VoiceIDWatchlist" => "Domain watchlist configuration has no pinned CFN type.",
    "AWS::ApiOnly::VoiceIDSpeaker" => "Domain speaker summary identity has no pinned CFN type; no voiceprint is collected.",
    "AWS::ApiOnly::VoiceIDFraudster" => "Domain fraudster summary identity has no pinned CFN type; no voiceprint is collected.",
    "AWS::ApiOnly::VoiceIDFraudsterRegistrationJob" => "Registration job summary has no pinned CFN type and excludes enrollment files.",
    "AWS::ApiOnly::VoiceIDSpeakerEnrollmentJob" => "Enrollment job summary has no pinned CFN type and excludes enrollment files.",
    "AWS::ApiOnly::WorkSpacesConnectClientAddIn" => "Directory-owned client add-in metadata has no pinned CFN type.",
    "AWS::ApiOnly::WorkSpacesPoolSession" => "Pool session metadata has a stable session ID and no pinned CFN type.",
    "AWS::ApiOnly::WorkSpacesApplicationAssociation" => "Application/resource/type association has no pinned CFN type.",
    "AWS::ApiOnly::WorkSpacesBundleAssociation" => "Bundle/application association has no pinned CFN type.",
    "AWS::ApiOnly::WorkSpacesImageAssociation" => "Image/application association has no pinned CFN type.",
    "AWS::ApiOnly::WorkSpacesWorkspaceAssociation" => "Workspace/application association has no pinned CFN type.",
    "AWS::ApiOnly::WAFLoggingConfiguration" => "Classic global WebACL logging configuration is distinct from WebACL and has no pinned CFN type.",
    "AWS::ApiOnly::WAFRegionalLoggingConfiguration" => "Classic regional WebACL logging configuration is distinct from WebACL and has no pinned CFN type.",
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = operation_rows![
    "vpc-lattice" => {
        "ListAccessLogSubscriptions" => "AWS::VpcLattice::AccessLogSubscription",
        "ListRules" => "AWS::VpcLattice::Rule",
        "ListTargets" => "AWS::ApiOnly::VpcLatticeTargetRegistration",
    },
    "workmail" => {
        "ListGroups" => "AWS::ApiOnly::WorkMailGroup",
        "ListUsers" => "AWS::ApiOnly::WorkMailUser",
        "ListResources" => "AWS::ApiOnly::WorkMailResource",
        "ListImpersonationRoles" => "AWS::ApiOnly::WorkMailImpersonationRole",
        "ListMailDomains" => "AWS::ApiOnly::WorkMailMailDomain",
        "ListAvailabilityConfigurations" => "AWS::ApiOnly::WorkMailAvailabilityConfiguration",
        "ListMobileDeviceAccessOverrides" => "AWS::ApiOnly::WorkMailMobileDeviceAccessOverride",
        "ListPersonalAccessTokens" => "AWS::ApiOnly::WorkMailPersonalAccessToken",
        "ListAccessControlRules" => "AWS::ApiOnly::WorkMailAccessControlRule",
        "ListMobileDeviceAccessRules" => "AWS::ApiOnly::WorkMailMobileDeviceAccessRule",
        "ListAliases" => "AWS::ApiOnly::WorkMailAlias",
        "ListGroupMembers" => "AWS::ApiOnly::WorkMailGroupMember",
        "ListGroupsForEntity" => "AWS::ApiOnly::WorkMailEntityGroup",
        "ListMailboxPermissions" => "AWS::ApiOnly::WorkMailMailboxPermission",
        "ListResourceDelegates" => "AWS::ApiOnly::WorkMailResourceDelegate",
    },
    "wellarchitected" => {
        "ListLenses" => "AWS::WellArchitected::Lens",
        "ListAgentProfiles" => "AWS::WellArchitected::AgentProfile",
        "ListAgentGoals" => "AWS::WellArchitected::AgentGoal",
    },
    "wisdom" => {
        "ListContents" => "AWS::Wisdom::Content",
        "ListQuickResponses" => "AWS::Wisdom::QuickResponse",
        "ListImportJobs" => "AWS::ApiOnly::WisdomImportJob",
    },
    "wickr" => {
        "ListBots" => "AWS::ApiOnly::WickrBot",
    },
    "voice-id" => {
        "ListWatchlists" => "AWS::ApiOnly::VoiceIDWatchlist",
        "ListSpeakers" => "AWS::ApiOnly::VoiceIDSpeaker",
        "ListFraudsters" => "AWS::ApiOnly::VoiceIDFraudster",
        "ListFraudsterRegistrationJobs" => "AWS::ApiOnly::VoiceIDFraudsterRegistrationJob",
        "ListSpeakerEnrollmentJobs" => "AWS::ApiOnly::VoiceIDSpeakerEnrollmentJob",
    },
    "workspaces" => {
        "DescribeConnectClientAddIns" => "AWS::ApiOnly::WorkSpacesConnectClientAddIn",
        "DescribeWorkspacesPoolSessions" => "AWS::ApiOnly::WorkSpacesPoolSession",
        "DescribeApplicationAssociations" => "AWS::ApiOnly::WorkSpacesApplicationAssociation",
        "DescribeBundleAssociations" => "AWS::ApiOnly::WorkSpacesBundleAssociation",
        "DescribeImageAssociations" => "AWS::ApiOnly::WorkSpacesImageAssociation",
        "DescribeWorkspaceAssociations" => "AWS::ApiOnly::WorkSpacesWorkspaceAssociation",
    },
    "waf" => {
        "ListLoggingConfigurations" => "AWS::ApiOnly::WAFLoggingConfiguration",
    },
    "waf-regional" => {
        "ListLoggingConfigurations" => "AWS::ApiOnly::WAFRegionalLoggingConfiguration",
        "ListResourcesForWebACL" => "AWS::WAFRegional::WebACLAssociation",
    },
];

use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::{
    CompoundRelationMapping, ParentRelationMapping, RelationComponentMapping, RelationMapping,
    RelationPath, RelationSource, RelationTarget,
};

macro_rules! parent_rows {
    ($($source:literal => $targets:expr => $relation:literal,)+) => {
        &[$(ParentRelationMapping {
            source_kind: $source,
            target_kinds: &$targets,
            relation: $relation,
            scope: "account_region",
        }),+]
    };
}

pub(super) const PARENTS: &[ParentRelationMapping<'static>] = parent_rows![
    "AWS::VpcLattice::AccessLogSubscription" => ["AWS::VpcLattice::Service", "AWS::VpcLattice::ServiceNetwork"] => "FOR_RESOURCE",
    "AWS::WellArchitected::AgentGoal" => ["AWS::WellArchitected::AgentProfile"] => "IN_PROFILE",
    "AWS::ApiOnly::WorkMailGroupMember" => ["AWS::ApiOnly::WorkMailGroup"] => "IN_GROUP",
    "AWS::ApiOnly::WorkMailResourceDelegate" => ["AWS::ApiOnly::WorkMailResource"] => "FOR_RESOURCE",
    "AWS::ApiOnly::WorkMailAlias" => ["AWS::ApiOnly::WorkMailUser", "AWS::ApiOnly::WorkMailGroup", "AWS::ApiOnly::WorkMailResource"] => "FOR_ENTITY",
    "AWS::ApiOnly::WorkMailEntityGroup" => ["AWS::ApiOnly::WorkMailUser", "AWS::ApiOnly::WorkMailGroup"] => "FOR_ENTITY",
    "AWS::ApiOnly::WorkMailMailboxPermission" => ["AWS::ApiOnly::WorkMailUser", "AWS::ApiOnly::WorkMailResource"] => "FOR_ENTITY",
    "AWS::ApiOnly::VpcLatticeTargetRegistration" => ["AWS::VpcLattice::TargetGroup"] => "IN_TARGET_GROUP",
    "AWS::VpcLattice::Rule" => ["AWS::VpcLattice::Listener"] => "IN_LISTENER",
    "AWS::ApiOnly::WorkMailGroup" => ["AWS::ApiOnly::WorkMailOrganization"] => "IN_ORGANIZATION",
    "AWS::ApiOnly::WorkMailUser" => ["AWS::ApiOnly::WorkMailOrganization"] => "IN_ORGANIZATION",
    "AWS::ApiOnly::WorkMailResource" => ["AWS::ApiOnly::WorkMailOrganization"] => "IN_ORGANIZATION",
    "AWS::ApiOnly::WorkMailImpersonationRole" => ["AWS::ApiOnly::WorkMailOrganization"] => "IN_ORGANIZATION",
    "AWS::ApiOnly::WorkMailMailDomain" => ["AWS::ApiOnly::WorkMailOrganization"] => "IN_ORGANIZATION",
    "AWS::ApiOnly::WorkMailAvailabilityConfiguration" => ["AWS::ApiOnly::WorkMailOrganization"] => "IN_ORGANIZATION",
    "AWS::ApiOnly::WorkMailMobileDeviceAccessOverride" => ["AWS::ApiOnly::WorkMailOrganization"] => "IN_ORGANIZATION",
    "AWS::ApiOnly::WorkMailPersonalAccessToken" => ["AWS::ApiOnly::WorkMailOrganization"] => "IN_ORGANIZATION",
    "AWS::ApiOnly::WorkMailAccessControlRule" => ["AWS::ApiOnly::WorkMailOrganization"] => "IN_ORGANIZATION",
    "AWS::ApiOnly::WorkMailMobileDeviceAccessRule" => ["AWS::ApiOnly::WorkMailOrganization"] => "IN_ORGANIZATION",
    "AWS::Wisdom::Content" => ["AWS::Wisdom::KnowledgeBase"] => "IN_KNOWLEDGE_BASE",
    "AWS::Wisdom::QuickResponse" => ["AWS::Wisdom::KnowledgeBase"] => "IN_KNOWLEDGE_BASE",
    "AWS::ApiOnly::WisdomImportJob" => ["AWS::Wisdom::KnowledgeBase"] => "IN_KNOWLEDGE_BASE",
    "AWS::ApiOnly::WickrBot" => ["AWS::Wickr::Network"] => "IN_NETWORK",
    "AWS::ApiOnly::VoiceIDWatchlist" => ["AWS::VoiceID::Domain"] => "IN_DOMAIN",
    "AWS::ApiOnly::VoiceIDSpeaker" => ["AWS::VoiceID::Domain"] => "IN_DOMAIN",
    "AWS::ApiOnly::VoiceIDFraudster" => ["AWS::VoiceID::Domain"] => "IN_DOMAIN",
    "AWS::ApiOnly::VoiceIDFraudsterRegistrationJob" => ["AWS::VoiceID::Domain"] => "IN_DOMAIN",
    "AWS::ApiOnly::VoiceIDSpeakerEnrollmentJob" => ["AWS::VoiceID::Domain"] => "IN_DOMAIN",
    "AWS::ApiOnly::WorkSpacesConnectClientAddIn" => ["AWS::WorkSpaces::Directory"] => "IN_DIRECTORY",
    "AWS::ApiOnly::WorkSpacesPoolSession" => ["AWS::WorkSpaces::WorkspacesPool"] => "IN_POOL",
    "AWS::ApiOnly::WorkSpacesApplicationAssociation" => ["AWS::ApiOnly::WorkSpacesApplication"] => "FOR_APPLICATION",
    "AWS::ApiOnly::WorkSpacesBundleAssociation" => ["AWS::ApiOnly::WorkSpacesBundle"] => "FOR_BUNDLE",
    "AWS::ApiOnly::WorkSpacesImageAssociation" => ["AWS::ApiOnly::WorkSpacesImage"] => "FOR_IMAGE",
    "AWS::ApiOnly::WorkSpacesWorkspaceAssociation" => ["AWS::WorkSpaces::Workspace"] => "FOR_WORKSPACE",
    "AWS::WAFRegional::WebACLAssociation" => ["AWS::WAFRegional::WebACL"] => "FOR_WEB_ACL",
];

pub(super) const OUTPUT: &[RelationMapping<'static>] = relation_rows![
    request_account_region => "AWS::VpcLattice::Rule" => "serviceIdentifier" => "AWS::VpcLattice::Service" => "id" => "IN_SERVICE",
    request_account_region => "AWS::ApiOnly::WorkMailAlias" => "OrganizationId" => "AWS::ApiOnly::WorkMailOrganization" => "OrganizationId" => "IN_ORGANIZATION",
    request_account_region => "AWS::ApiOnly::WorkMailGroupMember" => "OrganizationId" => "AWS::ApiOnly::WorkMailOrganization" => "OrganizationId" => "IN_ORGANIZATION",
    request_account_region => "AWS::ApiOnly::WorkMailEntityGroup" => "OrganizationId" => "AWS::ApiOnly::WorkMailOrganization" => "OrganizationId" => "IN_ORGANIZATION",
    request_account_region => "AWS::ApiOnly::WorkMailMailboxPermission" => "OrganizationId" => "AWS::ApiOnly::WorkMailOrganization" => "OrganizationId" => "IN_ORGANIZATION",
    request_account_region => "AWS::ApiOnly::WorkMailResourceDelegate" => "OrganizationId" => "AWS::ApiOnly::WorkMailOrganization" => "OrganizationId" => "IN_ORGANIZATION",
    selected_canonical_account_region => "AWS::VpcLattice::AccessLogSubscription" => "destinationArn" => "AWS::Logs::LogGroup" => "LOGS_TO",
    selected_canonical_account_region => "AWS::VpcLattice::AccessLogSubscription" => "destinationArn" => "AWS::KinesisFirehose::DeliveryStream" => "LOGS_TO",
    selected_canonical_account => "AWS::VpcLattice::AccessLogSubscription" => "destinationArn" => "AWS::S3::Bucket" => "LOGS_TO",
    selected_account => "AWS::ApiOnly::WAFLoggingConfiguration" => "ResourceArn" => "AWS::WAF::WebACL" => "WebACLArn" => "FOR_WEB_ACL",
    selected_account_region => "AWS::ApiOnly::WAFRegionalLoggingConfiguration" => "ResourceArn" => "AWS::WAFRegional::WebACL" => "WebACLArn" => "FOR_WEB_ACL",
    selected_canonical_arn_region => "AWS::ApiOnly::WAFLoggingConfiguration" => "LogDestinationConfigs" => "AWS::KinesisFirehose::DeliveryStream" => "LOGS_TO",
    selected_canonical_account_region => "AWS::ApiOnly::WAFRegionalLoggingConfiguration" => "LogDestinationConfigs" => "AWS::KinesisFirehose::DeliveryStream" => "LOGS_TO",
    selected_guarded_account_region => "AWS::ApiOnly::WorkSpacesApplicationAssociation" => "AssociatedResourceId" => "AWS::WorkSpaces::Workspace" => "WorkspaceId" => "ASSOCIATES_WORKSPACE" => "AssociatedResourceType" => "WORKSPACE",
    selected_guarded_account_region => "AWS::ApiOnly::WorkSpacesApplicationAssociation" => "AssociatedResourceId" => "AWS::ApiOnly::WorkSpacesBundle" => "BundleId" => "ASSOCIATES_BUNDLE" => "AssociatedResourceType" => "BUNDLE",
    selected_guarded_account_region => "AWS::ApiOnly::WorkSpacesApplicationAssociation" => "AssociatedResourceId" => "AWS::ApiOnly::WorkSpacesImage" => "ImageId" => "ASSOCIATES_IMAGE" => "AssociatedResourceType" => "IMAGE",
    selected_account_region => "AWS::ApiOnly::WorkSpacesBundleAssociation" => "AssociatedResourceId" => "AWS::ApiOnly::WorkSpacesApplication" => "ApplicationId" => "ASSOCIATES_APPLICATION",
    selected_account_region => "AWS::ApiOnly::WorkSpacesImageAssociation" => "AssociatedResourceId" => "AWS::ApiOnly::WorkSpacesApplication" => "ApplicationId" => "ASSOCIATES_APPLICATION",
    selected_account_region => "AWS::ApiOnly::WorkSpacesWorkspaceAssociation" => "AssociatedResourceId" => "AWS::ApiOnly::WorkSpacesApplication" => "ApplicationId" => "ASSOCIATES_APPLICATION",
];

pub(super) const COMPOUND: &[CompoundRelationMapping<'static>] = &[CompoundRelationMapping {
    source_kind: "AWS::ApiOnly::WorkMailEntityGroup",
    target_kind: "AWS::ApiOnly::WorkMailGroup",
    relation: "IN_GROUP",
    scope: "account_region",
    components: &[
        RelationComponentMapping {
            source: RelationSource::Request(RelationPath::Fields("OrganizationId")),
            target: RelationTarget::BoundContext(RelationPath::Fields("OrganizationId")),
        },
        RelationComponentMapping {
            source: RelationSource::SelectedOutput(RelationPath::Fields("GroupId")),
            target: RelationTarget::SelectedOutput(RelationPath::Fields("Id")),
        },
    ],
}];

use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::{
    CompoundRelationMapping, ParentRelationMapping, RelationComponentMapping, RelationMapping,
    RelationPath, RelationSource, RelationTarget,
};

pub(super) const PARENTS: &[ParentRelationMapping<'static>] = &[
    ParentRelationMapping {
        source_kind: "AWS::VpcLattice::AccessLogSubscription",
        target_kinds: &[
            "AWS::VpcLattice::Service",
            "AWS::VpcLattice::ServiceNetwork",
        ],
        relation: "FOR_RESOURCE",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::WellArchitected::AgentGoal",
        target_kinds: &["AWS::WellArchitected::AgentProfile"],
        relation: "IN_PROFILE",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkMailGroupMember",
        target_kinds: &["AWS::ApiOnly::WorkMailGroup"],
        relation: "IN_GROUP",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkMailResourceDelegate",
        target_kinds: &["AWS::ApiOnly::WorkMailResource"],
        relation: "FOR_RESOURCE",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkMailAlias",
        target_kinds: &[
            "AWS::ApiOnly::WorkMailUser",
            "AWS::ApiOnly::WorkMailGroup",
            "AWS::ApiOnly::WorkMailResource",
        ],
        relation: "FOR_ENTITY",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkMailEntityGroup",
        target_kinds: &["AWS::ApiOnly::WorkMailUser", "AWS::ApiOnly::WorkMailGroup"],
        relation: "FOR_ENTITY",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkMailMailboxPermission",
        target_kinds: &[
            "AWS::ApiOnly::WorkMailUser",
            "AWS::ApiOnly::WorkMailResource",
        ],
        relation: "FOR_ENTITY",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::VpcLatticeTargetRegistration",
        target_kinds: &["AWS::VpcLattice::TargetGroup"],
        relation: "IN_TARGET_GROUP",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::VpcLattice::Rule",
        target_kinds: &["AWS::VpcLattice::Listener"],
        relation: "IN_LISTENER",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkMailGroup",
        target_kinds: &["AWS::ApiOnly::WorkMailOrganization"],
        relation: "IN_ORGANIZATION",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkMailUser",
        target_kinds: &["AWS::ApiOnly::WorkMailOrganization"],
        relation: "IN_ORGANIZATION",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkMailResource",
        target_kinds: &["AWS::ApiOnly::WorkMailOrganization"],
        relation: "IN_ORGANIZATION",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkMailImpersonationRole",
        target_kinds: &["AWS::ApiOnly::WorkMailOrganization"],
        relation: "IN_ORGANIZATION",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkMailMailDomain",
        target_kinds: &["AWS::ApiOnly::WorkMailOrganization"],
        relation: "IN_ORGANIZATION",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkMailAvailabilityConfiguration",
        target_kinds: &["AWS::ApiOnly::WorkMailOrganization"],
        relation: "IN_ORGANIZATION",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkMailMobileDeviceAccessOverride",
        target_kinds: &["AWS::ApiOnly::WorkMailOrganization"],
        relation: "IN_ORGANIZATION",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkMailPersonalAccessToken",
        target_kinds: &["AWS::ApiOnly::WorkMailOrganization"],
        relation: "IN_ORGANIZATION",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkMailAccessControlRule",
        target_kinds: &["AWS::ApiOnly::WorkMailOrganization"],
        relation: "IN_ORGANIZATION",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkMailMobileDeviceAccessRule",
        target_kinds: &["AWS::ApiOnly::WorkMailOrganization"],
        relation: "IN_ORGANIZATION",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::Wisdom::Content",
        target_kinds: &["AWS::Wisdom::KnowledgeBase"],
        relation: "IN_KNOWLEDGE_BASE",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::Wisdom::QuickResponse",
        target_kinds: &["AWS::Wisdom::KnowledgeBase"],
        relation: "IN_KNOWLEDGE_BASE",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WisdomImportJob",
        target_kinds: &["AWS::Wisdom::KnowledgeBase"],
        relation: "IN_KNOWLEDGE_BASE",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WickrBot",
        target_kinds: &["AWS::Wickr::Network"],
        relation: "IN_NETWORK",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::VoiceIDWatchlist",
        target_kinds: &["AWS::VoiceID::Domain"],
        relation: "IN_DOMAIN",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::VoiceIDSpeaker",
        target_kinds: &["AWS::VoiceID::Domain"],
        relation: "IN_DOMAIN",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::VoiceIDFraudster",
        target_kinds: &["AWS::VoiceID::Domain"],
        relation: "IN_DOMAIN",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::VoiceIDFraudsterRegistrationJob",
        target_kinds: &["AWS::VoiceID::Domain"],
        relation: "IN_DOMAIN",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::VoiceIDSpeakerEnrollmentJob",
        target_kinds: &["AWS::VoiceID::Domain"],
        relation: "IN_DOMAIN",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkSpacesConnectClientAddIn",
        target_kinds: &["AWS::WorkSpaces::Directory"],
        relation: "IN_DIRECTORY",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkSpacesPoolSession",
        target_kinds: &["AWS::WorkSpaces::WorkspacesPool"],
        relation: "IN_POOL",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkSpacesApplicationAssociation",
        target_kinds: &["AWS::ApiOnly::WorkSpacesApplication"],
        relation: "FOR_APPLICATION",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkSpacesBundleAssociation",
        target_kinds: &["AWS::ApiOnly::WorkSpacesBundle"],
        relation: "FOR_BUNDLE",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkSpacesImageAssociation",
        target_kinds: &["AWS::ApiOnly::WorkSpacesImage"],
        relation: "FOR_IMAGE",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::ApiOnly::WorkSpacesWorkspaceAssociation",
        target_kinds: &["AWS::WorkSpaces::Workspace"],
        relation: "FOR_WORKSPACE",
        scope: "account_region",
    },
    ParentRelationMapping {
        source_kind: "AWS::WAFRegional::WebACLAssociation",
        target_kinds: &["AWS::WAFRegional::WebACL"],
        relation: "FOR_WEB_ACL",
        scope: "account_region",
    },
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

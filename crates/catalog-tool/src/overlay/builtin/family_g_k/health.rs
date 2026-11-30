use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![];
    policy::finish(
        "health",
        approved,
        DEFERRED,
        "DescribeAffectedAccountsForOrganization requires EventArn, whose only discovery path is the denied event-content operation. DescribeEventAggregates and the organization aggregates summarize customer events rather than owned resources. DescribeTags, DescribeTagsForOrganization and tag-key/onboarding calls lack an owned-resource identity; they are tag-service metadata, not inventory.",
            &[
                (policy::DenyReason::Mutating, MUTATING),
                (policy::DenyReason::Content, CONTENT),
                (policy::DenyReason::ReferenceData, REFERENCEDATA),
            ],
    )
}

const DEFERRED: &[&str] = &[
    "DescribeAffectedAccountsForOrganization",
    "DescribeEntityAggregates",
    "DescribeEntityAggregatesForOrganization",
    "DescribeEventAggregates",
    "DescribeHealthServiceStatusForOrganization",
    "DescribeTagKeys",
    "DescribeTagKeysForOrganization",
    "DescribeTags",
    "DescribeTagsForOrganization",
    "DescribeTagsOnboardingStatus",
    "DescribeTagsOnboardingStatusForOrganization",
];

const MUTATING: &[&str] = &[
    "ConfigureTags",
    "ConfigureTagsForOrganization",
    "DisableHealthServiceAccessForOrganization",
    "DisableTags",
    "DisableTagsForOrganization",
    "EnableHealthServiceAccessForOrganization",
    "EnableTags",
    "EnableTagsForOrganization",
];

const CONTENT: &[&str] = &[
    "DescribeAffectedEntities",
    "DescribeAffectedEntitiesForOrganization",
    "DescribeEventDetails",
    "DescribeEventDetailsForOrganization",
    "DescribeEvents",
    "DescribeEventsForOrganization",
];

const REFERENCEDATA: &[&str] = &["DescribeEventTypes", "DescribeServiceLifecycle"];

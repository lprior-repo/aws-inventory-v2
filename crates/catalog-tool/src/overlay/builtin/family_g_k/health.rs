reviewed_service! {
    "health", vec![];
    defer "DescribeAffectedAccountsForOrganization requires EventArn, whose only discovery path is the denied event-content operation. DescribeEventAggregates and the organization aggregates summarize customer events rather than owned resources. DescribeTags, DescribeTagsForOrganization and tag-key/onboarding calls lack an owned-resource identity; they are tag-service metadata, not inventory." => [
        DescribeAffectedAccountsForOrganization DescribeEntityAggregates
        DescribeEntityAggregatesForOrganization DescribeEventAggregates
        DescribeHealthServiceStatusForOrganization DescribeTagKeys DescribeTagKeysForOrganization
        DescribeTags DescribeTagsForOrganization DescribeTagsOnboardingStatus
        DescribeTagsOnboardingStatusForOrganization
    ];
    Mutating => [
        ConfigureTags ConfigureTagsForOrganization DisableHealthServiceAccessForOrganization DisableTags
        DisableTagsForOrganization EnableHealthServiceAccessForOrganization EnableTags
        EnableTagsForOrganization
    ];
    Content => [
        DescribeAffectedEntities DescribeAffectedEntitiesForOrganization DescribeEventDetails
        DescribeEventDetailsForOrganization DescribeEvents DescribeEventsForOrganization
    ];
    ReferenceData => [DescribeEventTypes DescribeServiceLifecycle];
}

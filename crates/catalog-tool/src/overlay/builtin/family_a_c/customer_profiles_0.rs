use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetDomain",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("DomainName")?,
                    Binding::From {
                        operation: name("ListDomains")?,
                        path: path("DomainName")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("Tags")?),
                queryable: vec![path("DomainName")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("DomainName")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetSimilarProfiles",
            deferred_missing_binding(
                &["DomainName", "MatchType", "SearchKey", "SearchValue"],
                "Returns a set of profiles that belong to the same matching group using the matchId or profileId . You can also specify the type of matching that you want for finding similar profiles using either RULE_BASED_MATCHING or…",
            ),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListDomains",
            OperationOverlay {
                tags: Some(path("Tags")?),
                queryable: vec![path("DomainName")?],
                ..read(
                    "Items",
                    Identity::Key(vec![path("DomainName")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListIdentityResolutionJobs",
            deferred_missing_binding(
                &["DomainName"],
                "Lists all of the Identity Resolution Jobs in your domain. The response sorts the list by JobStartTime .",
            ),
        ),
        (
            "ListProfileObjectTypeTemplates",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Items; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all of the template information for object types.",
            ),
        ),
        (
            "ListRecommenderRecipes",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is RecommenderRecipes; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns a list of available recommender recipes that can be used to create recommenders.",
            ),
        ),
        (
            "PutProfileObjectType",
            deferred_missing_binding(
                &["DomainName", "ObjectTypeName", "Description"],
                "Defines a ProfileObjectType. To add or remove tags on an existing ObjectType, see TagResource / UntagResource .",
            ),
        ),
        (
            "SearchRecommendations",
            deferred_missing_binding(
                &["DomainName", "KeyName", "KeyValues", "Recommender"],
                "Retrieves recommendations for a profile in a specific domain. The profile is identified using a search key, which consists of a KeyName and a KeyValues list. The KeyName can be a predefined key (for example, _profileId , _phone ,…",
            ),
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "UpdateDomain",
        deferred_missing_binding(
            &["DomainName"],
            "Updates the properties of a domain, including creating or selecting a dead letter queue or an encryption key. After a domain is created, the name can’t be changed. Use this API or CreateDomain to enable identity resolution : set…",
        ),
    )])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AddProfileKey",
    "AssociateStreamForSegments",
    "BatchGetCalculatedAttributeForProfile",
    "BatchGetProfile",
    "BatchPutProfileObject",
    "CreateCalculatedAttributeDefinition",
    "CreateDomain",
    "CreateDomainLayout",
    "CreateEventStream",
    "CreateEventTrigger",
    "CreateIntegrationWorkflow",
    "CreateProfile",
    "CreateRecommender",
    "CreateRecommenderFilter",
    "CreateRecommenderSchema",
    "CreateSegmentDefinition",
    "CreateSegmentEstimate",
    "CreateSegmentSnapshot",
    "CreateUploadJob",
    "DeleteCalculatedAttributeDefinition",
    "DeleteDomain",
    "DeleteDomainLayout",
    "DeleteDomainObjectType",
    "DeleteEventStream",
    "DeleteEventTrigger",
    "DeleteIntegration",
    "DeleteProfile",
    "DeleteProfileKey",
    "DeleteProfileObject",
    "DeleteProfileObjectType",
    "DeleteRecommender",
    "DeleteRecommenderFilter",
    "DeleteRecommenderSchema",
    "DeleteSegmentDefinition",
    "DeleteSegmentSubscription",
    "DeleteWorkflow",
    "DetectProfileObjectType",
    "DisassociateStreamForSegments",
    "GetAutoMergingPreview",
    "GetCalculatedAttributeDefinition",
    "GetCalculatedAttributeForProfile",
    "GetDomainLayout",
    "GetDomainObjectType",
    "GetEventStream",
    "GetEventTrigger",
    "GetIdentityResolutionJob",
    "GetIntegration",
    "GetMatches",
    "GetObjectTypeAttributeStatistics",
    "GetProfileHistoryRecord",
    "GetProfileObjectType",
    "GetProfileObjectTypeTemplate",
    "GetProfileRecommendations",
    "GetRecommender",
    "GetRecommenderFilter",
    "GetRecommenderSchema",
    "GetSegmentDefinition",
    "GetSegmentEstimate",
    "GetSegmentMembership",
    "GetSegmentSnapshot",
    "GetSegmentSubscription",
    "GetStreamForSegments",
    "GetUploadJob",
    "GetUploadJobPath",
    "GetWorkflow",
    "GetWorkflowSteps",
    "ListAccountIntegrations",
    "ListCalculatedAttributeDefinitions",
    "ListCalculatedAttributesForProfile",
    "ListDomainLayouts",
    "ListDomainObjectTypes",
    "ListEventStreams",
    "ListEventTriggers",
    "ListIntegrations",
    "ListObjectTypeAttributeValues",
    "ListObjectTypeAttributes",
    "ListProfileAttributeValues",
    "ListProfileHistoryRecords",
    "ListProfileObjectTypes",
    "ListProfileObjects",
    "ListRecommenderFilters",
    "ListRecommenderSchemas",
    "ListRecommenders",
    "ListRuleBasedMatches",
    "ListSegmentDefinitions",
    "ListSegmentSubscriptionEvents",
    "ListTagsForResource",
    "ListUploadJobs",
    "ListWorkflows",
    "MergeProfiles",
    "PutDomainObjectType",
    "PutIntegration",
    "PutProfileObject",
    "PutSegmentSubscription",
    "SearchProfiles",
    "StartRecommender",
    "StartUploadJob",
    "StopRecommender",
    "StopUploadJob",
    "TagResource",
    "UntagResource",
    "UpdateCalculatedAttributeDefinition",
    "UpdateDomainLayout",
    "UpdateEventTrigger",
    "UpdateProfile",
    "UpdateRecommender",
];

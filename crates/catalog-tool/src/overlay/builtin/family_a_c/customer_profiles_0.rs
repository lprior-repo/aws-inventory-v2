use super::support::*;

plans! { part_1 {
    ("GetDomain", project!(
            read("$", keys(&["DomainName"])?, Scope::Region, Paginator::None)?, ["DomainName"],
            expand: from_binding("DomainName", "ListDomains", "DomainName")?, tags: Some(path("Tags")?))),
}}

plans! { part_2 {
    ("ListDomains", project!(
            read("Items", keys(&["DomainName"])?, Scope::Region, token("NextToken", "NextToken")?)?, ["DomainName"], tags: Some(path("Tags")?))),
}}

plans! { part_3 {
    ("UpdateDomain", deferred_missing_binding(&["DomainName"], "Updates the properties of a domain, including creating or selecting a dead letter queue or an encryption key. After a domain is created, the name can’t be changed. Use this API or CreateDomain to enable identity resolution : set…")),
}}

// Explicit review decisions; Smithy supplies diagnostic text only.
model_deferrals! { pub(super),
    AddProfileKey, AssociateStreamForSegments, BatchGetCalculatedAttributeForProfile,
    BatchGetProfile, BatchPutProfileObject, CreateCalculatedAttributeDefinition, CreateDomain,
    CreateDomainLayout, CreateEventStream, CreateEventTrigger, CreateIntegrationWorkflow,
    CreateProfile, CreateRecommender, CreateRecommenderFilter, CreateRecommenderSchema,
    CreateSegmentDefinition, CreateSegmentEstimate, CreateSegmentSnapshot, CreateUploadJob,
    DeleteCalculatedAttributeDefinition, DeleteDomain, DeleteDomainLayout, DeleteDomainObjectType,
    DeleteEventStream, DeleteEventTrigger, DeleteIntegration, DeleteProfile, DeleteProfileKey,
    DeleteProfileObject, DeleteProfileObjectType, DeleteRecommender, DeleteRecommenderFilter,
    DeleteRecommenderSchema, DeleteSegmentDefinition, DeleteSegmentSubscription, DeleteWorkflow,
    DetectProfileObjectType, DisassociateStreamForSegments, GetAutoMergingPreview,
    GetCalculatedAttributeDefinition, GetCalculatedAttributeForProfile, GetDomainLayout,
    GetDomainObjectType, GetEventStream, GetEventTrigger, GetIdentityResolutionJob, GetIntegration,
    GetMatches, GetObjectTypeAttributeStatistics, GetProfileHistoryRecord, GetProfileObjectType,
    GetProfileObjectTypeTemplate, GetProfileRecommendations, GetRecommender, GetRecommenderFilter,
    GetRecommenderSchema, GetSegmentDefinition, GetSegmentEstimate, GetSegmentMembership,
    GetSegmentSnapshot, GetSegmentSubscription, GetStreamForSegments, GetUploadJob,
    GetUploadJobPath, GetWorkflow, GetWorkflowSteps, ListAccountIntegrations,
    ListCalculatedAttributeDefinitions, ListCalculatedAttributesForProfile, ListDomainLayouts,
    ListDomainObjectTypes, ListEventStreams, ListEventTriggers, ListIntegrations,
    ListObjectTypeAttributeValues, ListObjectTypeAttributes, ListProfileAttributeValues,
    ListProfileHistoryRecords, ListProfileObjectTypes, ListProfileObjects, ListRecommenderFilters,
    ListRecommenderSchemas, ListRecommenders, ListRuleBasedMatches, ListSegmentDefinitions,
    ListSegmentSubscriptionEvents, ListTagsForResource, ListUploadJobs, ListWorkflows,
    MergeProfiles, PutDomainObjectType, PutIntegration, PutProfileObject, PutSegmentSubscription,
    SearchProfiles, StartRecommender, StartUploadJob, StopRecommender, StopUploadJob, TagResource,
    UntagResource, UpdateCalculatedAttributeDefinition, UpdateDomainLayout, UpdateEventTrigger,
    UpdateProfile, UpdateRecommender,
}

reviewed_deferrals! {
    "GetSimilarProfiles" => Requires(&["DomainName", "MatchType", "SearchKey", "SearchValue"], "Returns a set of profiles that belong to the same matching group using the matchId or profileId . You can also specify the type of matching that you want for finding similar profiles using either RULE_BASED_MATCHING or…"),
    "ListIdentityResolutionJobs" => Requires(&["DomainName"], "Lists all of the Identity Resolution Jobs in your domain. The response sorts the list by JobStartTime ."),
    "ListProfileObjectTypeTemplates" => Output("Items", "Lists all of the template information for object types."),
    "ListRecommenderRecipes" => Output("RecommenderRecipes", "Returns a list of available recommender recipes that can be used to create recommenders."),
    "PutProfileObjectType" => Requires(&["DomainName", "ObjectTypeName", "Description"], "Defines a ProfileObjectType. To add or remove tags on an existing ObjectType, see TagResource / UntagResource ."),
    "SearchRecommendations" => Requires(&["DomainName", "KeyName", "KeyValues", "Recommender"], "Retrieves recommendations for a profile in a specific domain. The profile is identified using a search key, which consists of a KeyName and a KeyValues list. The KeyName can be a predefined key (for example, _profileId , _phone ,…"),
}

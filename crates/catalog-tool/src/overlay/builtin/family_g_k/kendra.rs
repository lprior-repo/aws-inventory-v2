use super::policy;
use crate::overlay::{Identity, IdentityField, MemberPath, NameError, OperationOverlay};

reviewed_service! {
    "kendra", vec![
        regional!(ListIndices => "IndexConfigurationSummaryItems", key("Id"), policy::NEXT)?,
        ("ListDataSources", child("SummaryItems", "Id")?),
        ("ListFaqs", child("FaqSummaryItems", "Id")?),
        ("ListExperiences", child("SummaryItems", "Id")?),
        (
            "ListQuerySuggestionsBlockLists",
            child("BlockListSummaryItems", "Id")?,
        ),
        ("ListThesauri", child("ThesaurusSummaryItems", "Id")?),
        (
            "ListFeaturedResultsSets",
            child("FeaturedResultsSetSummaryItems", "FeaturedResultsSetId")?,
        ),
        (
            "ListAccessControlConfigurations",
            child("AccessControlConfigurations", "Id")?,
        ),
    ];
    defer "Index identifiers and index-qualified child summaries contain configuration/status metadata, not connector credentials, FAQ text, blocked phrases, thesaurus contents or featured query/document bodies. Experience HOME endpoints are hosted URLs, not authenticated search results. Featured-results continuation is explicit without a paginator trait. Query, Retrieve and suggestions remain content-denied." => [
        BatchGetDocumentStatus DescribeAccessControlConfiguration DescribeDataSource DescribeExperience
        DescribeFaq DescribeFeaturedResultsSet DescribeIndex DescribePrincipalMapping
        DescribeQuerySuggestionsBlockList DescribeQuerySuggestionsConfig DescribeThesaurus GetSnapshots
        ListDataSourceSyncJobs ListEntityPersonas ListExperienceEntities ListGroupsOlderThanOrderingId
        ListTagsForResource
    ];
    Mutating => [
        AssociateEntitiesToExperience AssociatePersonasToEntities BatchDeleteDocument
        BatchDeleteFeaturedResultsSet BatchPutDocument ClearQuerySuggestions
        CreateAccessControlConfiguration CreateDataSource CreateExperience CreateFaq
        CreateFeaturedResultsSet CreateIndex CreateQuerySuggestionsBlockList CreateThesaurus
        DeleteAccessControlConfiguration DeleteDataSource DeleteExperience DeleteFaq DeleteIndex
        DeletePrincipalMapping DeleteQuerySuggestionsBlockList DeleteThesaurus
        DisassociateEntitiesFromExperience DisassociatePersonasFromEntities PutPrincipalMapping
        StartDataSourceSyncJob StopDataSourceSyncJob SubmitFeedback TagResource UntagResource
        UpdateAccessControlConfiguration UpdateDataSource UpdateExperience UpdateFeaturedResultsSet
        UpdateIndex UpdateQuerySuggestionsBlockList UpdateQuerySuggestionsConfig UpdateThesaurus
    ];
    Content => [GetQuerySuggestions Query Retrieve];
}

fn child(items: &str, id: &str) -> Result<OperationOverlay, NameError> {
    policy::bound_listing(
        items,
        Identity::CorrelatedKey(vec![
            IdentityField::Request(MemberPath::new("IndexId")?),
            IdentityField::Selected(MemberPath::selected(id)?),
        ]),
        policy::NEXT,
        "IndexId",
        "ListIndices",
        "Id",
        &[id],
    )
}

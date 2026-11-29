use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetSearchJob",
            deferred_missing_binding(
                &["SearchJobIdentifier"],
                "This operation retrieves metadata of a search job, including its progress.",
            ),
        ),
        (
            "GetSearchResultExportJob",
            deferred_missing_binding(
                &["ExportJobIdentifier"],
                "This operation retrieves the metadata of an export job. An export job is an operation that transmits the results of a search job to a specified S3 bucket in a .csv file. An export job allows you to retain results of a search…",
            ),
        ),
        (
            "ListSearchJobBackups",
            deferred_missing_binding(
                &["SearchJobIdentifier"],
                "This operation returns a list of all backups (recovery points) in a paginated format that were included in the search job. If a search does not display an expected backup in the results, you can call this operation to display…",
            ),
        ),
        (
            "ListSearchJobResults",
            deferred_missing_binding(
                &["SearchJobIdentifier"],
                "This operation returns a list of a specified search job.",
            ),
        ),
        (
            "ListSearchJobs",
            OperationOverlay {
                queryable: vec![path("SearchJobArn")?],
                ..read(
                    "SearchJobs",
                    Identity::Arn(path("SearchJobArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListSearchResultExportJobs",
            deferred(
                "Operation documentation says this operation exports search results, although its input/output look like metadata listing. Fail closed on the conflicting side-effect documentation; do not approve by the List prefix.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["ResourceArn"],
                "This operation returns the tags for a resource type.",
            ),
        ),
        (
            "StartSearchJob",
            deferred_missing_binding(
                &["SearchScope"],
                "This operation creates a search job which returns recovery points filtered by SearchScope and items filtered by ItemFilters. You can optionally include ClientToken, EncryptionKeyArn, Name, and/or Tags.",
            ),
        ),
        (
            "StartSearchResultExportJob",
            deferred_missing_binding(
                &["SearchJobIdentifier", "ExportSpecification"],
                "This operations starts a job to export the results of search job to a designated S3 bucket.",
            ),
        ),
        (
            "StopSearchJob",
            deferred_missing_binding(
                &["SearchJobIdentifier"],
                "This operations ends a search job. Only a search job with a status of RUNNING can be stopped.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceArn", "Tags"],
                "This operation puts tags on the resource you indicate.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceArn", "TagKeys"],
                "This operation removes tags from the specified resource.",
            ),
        ),
    ])
}

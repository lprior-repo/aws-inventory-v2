use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "GetSearchJob",
            &["SearchJobIdentifier"],
            "This operation retrieves metadata of a search job, including its progress.",
        ),
        reviewed_missing_binding(
            "GetSearchResultExportJob",
            &["ExportJobIdentifier"],
            "This operation retrieves the metadata of an export job. An export job is an operation that transmits the results of a search job to a specified S3 bucket in a .csv file. An export job allows you to retain results of a search…",
        ),
        reviewed_missing_binding(
            "ListSearchJobBackups",
            &["SearchJobIdentifier"],
            "This operation returns a list of all backups (recovery points) in a paginated format that were included in the search job. If a search does not display an expected backup in the results, you can call this operation to display…",
        ),
        reviewed_missing_binding(
            "ListSearchJobResults",
            &["SearchJobIdentifier"],
            "This operation returns a list of a specified search job.",
        ),
        (
            "ListSearchJobs",
            OperationOverlay {
                queryable: vec![path("SearchJobArn")?],
                ..super::regional_arn(
                    "SearchJobs",
                    "SearchJobArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        (
            "ListSearchResultExportJobs",
            deferred(
                "Operation documentation says this operation exports search results, although its input/output look like metadata listing. Fail closed on the conflicting side-effect documentation; do not approve by the List prefix.",
            ),
        ),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["ResourceArn"],
            "This operation returns the tags for a resource type.",
        ),
        reviewed_missing_binding(
            "StartSearchJob",
            &["SearchScope"],
            "This operation creates a search job which returns recovery points filtered by SearchScope and items filtered by ItemFilters. You can optionally include ClientToken, EncryptionKeyArn, Name, and/or Tags.",
        ),
        reviewed_missing_binding(
            "StartSearchResultExportJob",
            &["SearchJobIdentifier", "ExportSpecification"],
            "This operations starts a job to export the results of search job to a designated S3 bucket.",
        ),
        reviewed_missing_binding(
            "StopSearchJob",
            &["SearchJobIdentifier"],
            "This operations ends a search job. Only a search job with a status of RUNNING can be stopped.",
        ),
        reviewed_missing_binding(
            "TagResource",
            &["ResourceArn", "Tags"],
            "This operation puts tags on the resource you indicate.",
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["ResourceArn", "TagKeys"],
            "This operation removes tags from the specified resource.",
        ),
    ])
}

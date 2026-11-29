use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "BatchGetDiscoverableRegistryRecord",
            deferred_missing_binding(
                &["entries"],
                "Retrieves multiple discoverable registry records by ID from a single registry. Records that cannot be retrieved are reported individually in the errors list rather than failing the entire request.",
            ),
        ),
        (
            "ListDiscoverableRegistryRecords",
            deferred_missing_binding(
                &["registryId"],
                "Lists the discoverable registry records in a registry. You can optionally filter and paginate the results.",
            ),
        ),
        (
            "SearchDiscoverableRegistryRecords",
            deferred_missing_binding(
                &["searchQuery", "registryIds"],
                "Searches the discoverable registry records in a registry using a natural language query. Returns metadata for the matching records ordered by relevance.",
            ),
        ),
    ])
}

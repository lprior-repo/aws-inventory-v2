use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "BatchGetDiscoverableRegistryRecord",
            &["entries"],
            "Retrieves multiple discoverable registry records by ID from a single registry. Records that cannot be retrieved are reported individually in the errors list rather than failing the entire request.",
        ),
        reviewed_missing_binding(
            "ListDiscoverableRegistryRecords",
            &["registryId"],
            "Lists the discoverable registry records in a registry. You can optionally filter and paginate the results.",
        ),
        reviewed_missing_binding(
            "SearchDiscoverableRegistryRecords",
            &["searchQuery", "registryIds"],
            "Searches the discoverable registry records in a registry using a natural language query. Returns metadata for the matching records ordered by relevance.",
        ),
    ])
}

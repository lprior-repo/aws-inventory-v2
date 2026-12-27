service_policy! { "agent-registry";
    review {
        "BatchGetDiscoverableRegistryRecord" => Requires(&["entries"], "Retrieves multiple discoverable registry records by ID from a single registry. Records that cannot be retrieved are reported individually in the errors list rather than failing the entire request."),
        "ListDiscoverableRegistryRecords" => Requires(&["registryId"], "Lists the discoverable registry records in a registry. You can optionally filter and paginate the results."),
        "SearchDiscoverableRegistryRecords" => Requires(&["searchQuery", "registryIds"], "Searches the discoverable registry records in a registry using a natural language query. Returns metadata for the matching records ordered by relevance."),
    }
}

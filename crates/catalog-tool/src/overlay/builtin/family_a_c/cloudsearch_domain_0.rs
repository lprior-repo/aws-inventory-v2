use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "Search",
            deferred_missing_binding(
                &["query"],
                "Retrieves a list of documents that match the specified search criteria. How you specify the search criteria depends on which query parser you use. Amazon CloudSearch supports four query parsers: simple : search all text and…",
            ),
        ),
        (
            "Suggest",
            deferred_missing_binding(
                &["query", "suggester"],
                "Retrieves autocomplete suggestions for a partial query string. You can use suggestions enable you to display likely matches before users finish typing. In Amazon CloudSearch, suggestions are based on the contents of a particular…",
            ),
        ),
        (
            "UploadDocuments",
            deferred_missing_binding(
                &["documents", "contentType"],
                "Posts a batch of documents to a search domain for indexing. A document batch is a collection of add and delete operations that represent the documents you want to add, update, or delete from your domain. Batches can be described…",
            ),
        ),
    ])
}

use super::rows::{BindingSpec, NEXT, Row};

const ROWS: &[Row] = plans! {
    GetAdapter => "$", Key(&["AdapterId"]), &["AdapterId", "AdapterName", "Description", "AutoUpdate"],
        tags: Some("Tags"), bindings: &[BindingSpec::same("AdapterId", "ListAdapters")];
    GetAdapterVersion => "$", Key(&["AdapterId", "AdapterVersion"]),
        &["AdapterId", "AdapterVersion", "Status", "StatusMessage", "KMSKeyId"], tags: Some("Tags"),
        bindings: &[BindingSpec::same("AdapterId", "ListAdapterVersions"), BindingSpec::same("AdapterVersion", "ListAdapterVersions")];
    ListAdapterVersions => "AdapterVersions", Key(&["AdapterId", "AdapterVersion"]),
        &["AdapterId", "AdapterVersion", "Status", "StatusMessage"], tokens: NEXT, page_size: Some(100);
    ListAdapters => "Adapters", Key(&["AdapterId"]), &["AdapterId", "AdapterName"], tokens: NEXT,
        page_size: Some(100);
    ListProjects => "Projects", Arn("ProjectArn"), &["ProjectArn", "ProjectName"], tokens: NEXT;
};

reviewed_service! {
    "textract", ROWS;
    Content => "AnalyzeDocument AnalyzeExpense AnalyzeID DetectDocumentText GetDocumentAnalysis GetDocumentTextDetection GetExpenseAnalysis GetLendingAnalysis GetDocumentInsights GetLendingAnalysisSummary";
    Mutating => "CreateAdapter CreateAdapterVersion CreateBlueprint CreateBlueprintVersion CreateProject DeleteAdapter DeleteAdapterVersion DeleteBlueprint DeleteProject StartDocumentAnalysis StartDocumentInsights StartDocumentTextDetection StartExpenseAnalysis StartLendingAnalysis TagResource UntagResource UpdateAdapter UpdateBlueprint UpdateProject";
    Custom("Requires a caller-supplied blueprint identifier; no reviewed list binding provides complete project/blueprint identity yet.") => "GetBlueprint";
    Custom("Requires a caller-supplied project identifier; no reviewed list binding provides complete project identity yet.") => "GetProject";
    Custom("Returns AWS-managed and account blueprints with no reviewed ResourceOwner=SELF scope; AWS-managed blueprints are not owned inventory.") => "ListBlueprints";
    TagOnly => "ListTagsForResource";
}

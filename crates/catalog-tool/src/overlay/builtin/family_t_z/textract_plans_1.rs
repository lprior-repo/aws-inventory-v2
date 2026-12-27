use super::rows::{BindingSpec, NEXT, Row};

pub(super) const ROWS: &[Row] = plans! {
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

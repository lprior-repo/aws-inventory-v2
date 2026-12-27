use super::rows::{NEXT, Row};

pub(super) const ROWS: &[Row] = &[
    Row::get_key(
        "GetAdapter",
        "$",
        &["AdapterId"],
        &["AdapterId", "AdapterName", "Description", "AutoUpdate"],
    )
    .tags("Tags")
    .same("AdapterId", "ListAdapters"),
    Row::get_key(
        "GetAdapterVersion",
        "$",
        &["AdapterId", "AdapterVersion"],
        &[
            "AdapterId",
            "AdapterVersion",
            "Status",
            "StatusMessage",
            "KMSKeyId",
        ],
    )
    .tags("Tags")
    .same2(
        ("AdapterId", "ListAdapterVersions"),
        ("AdapterVersion", "ListAdapterVersions"),
    ),
    Row::list_key(
        "ListAdapterVersions",
        "AdapterVersions",
        &["AdapterId", "AdapterVersion"],
        NEXT,
        100,
        &["AdapterId", "AdapterVersion", "Status", "StatusMessage"],
    ),
    Row::list_key(
        "ListAdapters",
        "Adapters",
        &["AdapterId"],
        NEXT,
        100,
        &["AdapterId", "AdapterName"],
    ),
    Row::arn(
        "ListProjects",
        "Projects",
        "ProjectArn",
        NEXT,
        &["ProjectArn", "ProjectName"],
    ),
];

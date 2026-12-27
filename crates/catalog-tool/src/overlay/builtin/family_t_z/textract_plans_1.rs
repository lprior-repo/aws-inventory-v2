use super::rows::{BindingSpec, Row};
use crate::overlay::{NameError, OperationOverlay};

const ROWS: &[Row] = &[
    Row::key(
        "GetAdapter",
        "$",
        &["AdapterId"],
        None,
        &["AdapterId", "AdapterName", "Description", "AutoUpdate"],
    )
    .tags("Tags")
    .bind(&[BindingSpec::From("AdapterId", "ListAdapters", "AdapterId")]),
    Row::key(
        "GetAdapterVersion",
        "$",
        &["AdapterId", "AdapterVersion"],
        None,
        &[
            "AdapterId",
            "AdapterVersion",
            "Status",
            "StatusMessage",
            "KMSKeyId",
        ],
    )
    .tags("Tags")
    .bind(&[
        BindingSpec::From("AdapterId", "ListAdapterVersions", "AdapterId"),
        BindingSpec::From("AdapterVersion", "ListAdapterVersions", "AdapterVersion"),
    ]),
    Row::key(
        "ListAdapterVersions",
        "AdapterVersions",
        &["AdapterId", "AdapterVersion"],
        Some(("NextToken", "NextToken")),
        &["AdapterId", "AdapterVersion", "Status", "StatusMessage"],
    )
    .page(100),
    Row::key(
        "ListAdapters",
        "Adapters",
        &["AdapterId"],
        Some(("NextToken", "NextToken")),
        &["AdapterId", "AdapterName"],
    )
    .page(100),
    Row::arn(
        "ListProjects",
        "Projects",
        "ProjectArn",
        Some(("NextToken", "NextToken")),
        &["ProjectArn", "ProjectName"],
    ),
];

pub(super) fn plans() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    super::rows::compiled(ROWS)
}

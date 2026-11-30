use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CreateComponent",
    "CreateForm",
    "CreateTheme",
    "DeleteComponent",
    "DeleteForm",
    "DeleteTheme",
    "ExchangeCodeForToken",
    "ExportComponents",
    "ExportForms",
    "ExportThemes",
    "GetCodegenJob",
    "GetComponent",
    "GetForm",
    "GetMetadata",
    "GetTheme",
    "ListCodegenJobs",
    "ListComponents",
    "ListForms",
    "ListTagsForResource",
    "ListThemes",
    "PutMetadataFlag",
    "RefreshToken",
    "StartCodegenJob",
    "TagResource",
    "UntagResource",
    "UpdateComponent",
    "UpdateForm",
    "UpdateTheme",
];

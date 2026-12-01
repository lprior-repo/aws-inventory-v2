use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ExportComponents",
            deferred(
                "Exported component code duplicates entities enumerated by ListComponents and is not a separate resource collection.",
            ),
        ),
        (
            "ExportForms",
            deferred(
                "Exported form code duplicates entities enumerated by ListForms and is not a separate resource collection.",
            ),
        ),
        (
            "ExportThemes",
            deferred(
                "Exported theme code duplicates entities enumerated by ListThemes and is not a separate resource collection.",
            ),
        ),
    ])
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

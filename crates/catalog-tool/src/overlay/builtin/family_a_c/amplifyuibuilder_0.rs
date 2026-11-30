use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateComponent",
            deferred_missing_binding(
                &["appId", "environmentName", "componentToCreate"],
                "Creates a new component for an Amplify app.",
            ),
        ),
        (
            "CreateForm",
            deferred_missing_binding(
                &["appId", "environmentName", "formToCreate"],
                "Creates a new form for an Amplify app.",
            ),
        ),
        (
            "CreateTheme",
            deferred_missing_binding(
                &["appId", "environmentName", "themeToCreate"],
                "Creates a theme to apply to the components in an Amplify app.",
            ),
        ),
        (
            "DeleteComponent",
            deferred_missing_binding(
                &["appId", "environmentName", "id"],
                "Deletes a component from an Amplify app.",
            ),
        ),
        (
            "DeleteForm",
            deferred_missing_binding(
                &["appId", "environmentName", "id"],
                "Deletes a form from an Amplify app.",
            ),
        ),
        (
            "DeleteTheme",
            deferred_missing_binding(
                &["appId", "environmentName", "id"],
                "Deletes a theme from an Amplify app.",
            ),
        ),
        (
            "ExchangeCodeForToken",
            deferred_missing_binding(
                &["provider", "request"],
                "This is for internal use. Amplify uses this action to exchange an access code for a token.",
            ),
        ),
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
        (
            "GetCodegenJob",
            deferred_missing_binding(
                &["appId", "environmentName", "id"],
                "Returns an existing code generation job.",
            ),
        ),
        (
            "GetComponent",
            deferred_missing_binding(
                &["appId", "environmentName", "id"],
                "Returns an existing component for an Amplify app.",
            ),
        ),
        (
            "GetForm",
            deferred_missing_binding(
                &["appId", "environmentName", "id"],
                "Returns an existing form for an Amplify app.",
            ),
        ),
        (
            "GetMetadata",
            deferred_missing_binding(
                &["appId", "environmentName"],
                "Returns existing metadata for an Amplify app.",
            ),
        ),
        (
            "GetTheme",
            deferred_missing_binding(
                &["appId", "environmentName", "id"],
                "Returns an existing theme for an Amplify app.",
            ),
        ),
        (
            "ListCodegenJobs",
            deferred_missing_binding(
                &["appId", "environmentName"],
                "Retrieves a list of code generation jobs for a specified Amplify app and backend environment.",
            ),
        ),
        (
            "ListComponents",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [
                    (
                        path("appId")?,
                        Binding::FromService {
                            service: "amplify".to_owned(),
                            operation: name("ListApps")?,
                            path: path("appId")?,
                        },
                    ),
                    (
                        path("environmentName")?,
                        Binding::FromService {
                            service: "amplify".to_owned(),
                            operation: name("ListBranches")?,
                            path: path("branchName")?,
                        },
                    ),
                ]
                .into_iter()
                .collect(),
                ..read(
                    "entities",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("appId")?),
                        IdentityField::Request(path("environmentName")?),
                        IdentityField::Selected(path("id")?),
                    ]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListForms",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [
                    (
                        path("appId")?,
                        Binding::FromService {
                            service: "amplify".to_owned(),
                            operation: name("ListApps")?,
                            path: path("appId")?,
                        },
                    ),
                    (
                        path("environmentName")?,
                        Binding::FromService {
                            service: "amplify".to_owned(),
                            operation: name("ListBranches")?,
                            path: path("branchName")?,
                        },
                    ),
                ]
                .into_iter()
                .collect(),
                ..read(
                    "entities",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("appId")?),
                        IdentityField::Request(path("environmentName")?),
                        IdentityField::Selected(path("id")?),
                    ]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Returns a list of tags for a specified Amazon Resource Name (ARN).",
            ),
        ),
        (
            "ListThemes",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [
                    (
                        path("appId")?,
                        Binding::FromService {
                            service: "amplify".to_owned(),
                            operation: name("ListApps")?,
                            path: path("appId")?,
                        },
                    ),
                    (
                        path("environmentName")?,
                        Binding::FromService {
                            service: "amplify".to_owned(),
                            operation: name("ListBranches")?,
                            path: path("branchName")?,
                        },
                    ),
                ]
                .into_iter()
                .collect(),
                ..read(
                    "entities",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("appId")?),
                        IdentityField::Request(path("environmentName")?),
                        IdentityField::Selected(path("id")?),
                    ]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "PutMetadataFlag",
            deferred_missing_binding(
                &["appId", "environmentName", "featureName", "body"],
                "Stores the metadata information about a feature on a form.",
            ),
        ),
        (
            "RefreshToken",
            deferred_missing_binding(
                &["provider", "refreshTokenBody"],
                "This is for internal use. Amplify uses this action to refresh a previously issued access token that might have expired.",
            ),
        ),
        (
            "StartCodegenJob",
            deferred_missing_binding(
                &["appId", "environmentName", "codegenJobToCreate"],
                "Starts a code generation job for a specified Amplify app and backend environment.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Tags the resource with a tag key and value.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "tagKeys"],
                "Untags a resource with a specified Amazon Resource Name (ARN).",
            ),
        ),
        (
            "UpdateComponent",
            deferred_missing_binding(
                &["appId", "environmentName", "id", "updatedComponent"],
                "Updates an existing component.",
            ),
        ),
        (
            "UpdateForm",
            deferred_missing_binding(
                &["appId", "environmentName", "id", "updatedForm"],
                "Updates an existing form.",
            ),
        ),
        (
            "UpdateTheme",
            deferred_missing_binding(
                &["appId", "environmentName", "id", "updatedTheme"],
                "Updates an existing theme.",
            ),
        ),
    ])
}

use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListExtensions",
            deferred(
                "Lists the AWS-published extension catalog (release notes, documentation links), which is reference data rather than account-owned resources.",
            ),
        ),
        (
            "ListProfileEntries",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("profileIdentifier")?,
                    Binding::From {
                        operation: name("ListProfiles")?,
                        path: path("id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?, path("name")?],
                ..read(
                    "items",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListProfiles",
            OperationOverlay {
                queryable: vec![path("arn")?, path("id")?, path("name")?],
                ..read(
                    "items",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
    ])
}

pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CreateProfile",
    "CreateProfileEntry",
    "DeleteProfile",
    "DeleteProfileEntry",
    "GetExtension",
    "GetProfile",
    "GetProfileEntry",
    "ListExtensionVersions",
    "ListTagsForResource",
    "TagResource",
    "UntagResource",
    "UpdateProfile",
    "UpdateProfileEntry",
];

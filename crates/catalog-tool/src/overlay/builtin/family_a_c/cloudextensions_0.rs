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
                ..super::regional_arn("items", "arn", Some(("nextToken", "nextToken")))?
            },
        ),
        (
            "ListProfiles",
            OperationOverlay {
                queryable: vec![path("arn")?, path("id")?, path("name")?],
                ..super::regional_arn("items", "arn", Some(("nextToken", "nextToken")))?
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

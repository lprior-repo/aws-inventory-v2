use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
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
    )])
}

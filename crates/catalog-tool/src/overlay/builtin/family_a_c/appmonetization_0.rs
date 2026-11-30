use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListApps",
            OperationOverlay {
                queryable: vec![path("appId")?, path("name")?],
                ..read(
                    "apps",
                    Identity::Key(vec![path("appId")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListOneTimePrices",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("appId")?,
                    Binding::From {
                        operation: name("ListApps")?,
                        path: path("appId")?,
                    },
                )]
                .into_iter()
                .collect(),
                fixed: [(path("scope")?, FixedValue::String("live".to_owned()))]
                    .into_iter()
                    .collect(),
                ..read(
                    "oneTimePrices",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("appId")?),
                        IdentityField::Selected(path("oneTimePriceId")?),
                    ]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListPlans",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("appId")?,
                    Binding::From {
                        operation: name("ListApps")?,
                        path: path("appId")?,
                    },
                )]
                .into_iter()
                .collect(),
                fixed: [(path("scope")?, FixedValue::String("live".to_owned()))]
                    .into_iter()
                    .collect(),
                ..read(
                    "plans",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("appId")?),
                        IdentityField::Selected(path("planId")?),
                    ]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
    ])
}

use super::policy;
use crate::overlay::{Identity, IdentityField, MemberPath, NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        (
            "ListComponents",
            policy::query(
                policy::fixed(
                    policy::enumerate(
                        "components",
                        policy::arn("arn")?,
                        Some(("nextToken", "nextToken")),
                    )?,
                    "scope",
                    "PRIVATE",
                )?,
                &["arn"],
            )?,
        ),
        (
            "ListComponentVersions",
            policy::query(
                policy::bind(
                    policy::enumerate(
                        "componentVersions",
                        policy::arn("arn")?,
                        Some(("nextToken", "nextToken")),
                    )?,
                    "arn",
                    "ListComponents",
                    "arn",
                )?,
                &["arn"],
            )?,
        ),
        (
            "ListCoreDevices",
            policy::query(
                policy::enumerate(
                    "coreDevices",
                    policy::key("coreDeviceThingName")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["coreDeviceThingName"],
            )?,
        ),
        (
            "ListDeployments",
            policy::query(
                policy::fixed(
                    policy::enumerate(
                        "deployments",
                        policy::key("deploymentId")?,
                        Some(("nextToken", "nextToken")),
                    )?,
                    "historyFilter",
                    "ALL",
                )?,
                &["deploymentId"],
            )?,
        ),
        (
            "ListClientDevicesAssociatedWithCoreDevice",
            policy::query(
                policy::bind(
                    policy::enumerate(
                        "associatedClientDevices",
                        Identity::CorrelatedKey(vec![
                            IdentityField::Request(MemberPath::new("coreDeviceThingName")?),
                            IdentityField::Selected(MemberPath::selected("thingName")?),
                        ]),
                        Some(("nextToken", "nextToken")),
                    )?,
                    "coreDeviceThingName",
                    "ListCoreDevices",
                    "coreDeviceThingName",
                )?,
                &["thingName", "associationTimestamp"],
            )?,
        ),
        (
            "DescribeComponent",
            policy::query(
                policy::tags(
                    policy::bind(
                        policy::enumerate("$", policy::arn("arn")?, None)?,
                        "arn",
                        "ListComponentVersions",
                        "arn",
                    )?,
                    "tags",
                )?,
                &["arn"],
            )?,
        ),
    ];
    policy::finish(
        "greengrassv2",
        approved,
        DEFERRED,
        "Private component containers, their versions, metadata-only descriptions, core-device registrations, client-device associations and deployment summaries are approved. ListEffectiveDeployments is per-device runtime state rather than a unique deployment resource; ListInstalledComponents reports installed component state, including components not owned by this account. Recipes and artifact URLs are denied; configuration payload expansion is not approved.",
            &[
                (policy::DenyReason::Mutating, MUTATING),
                (policy::DenyReason::Content, CONTENT),
            ],
    )
}

const DEFERRED: &[&str] = &[
    "GetConnectivityInfo",
    "GetCoreDevice",
    "GetDeployment",
    "GetServiceRoleForAccount",
    "ListEffectiveDeployments",
    "ListInstalledComponents",
    "ListTagsForResource",
    "ResolveComponentCandidates",
];

const MUTATING: &[&str] = &[
    "AssociateServiceRoleToAccount",
    "BatchAssociateClientDeviceWithCoreDevice",
    "BatchDisassociateClientDeviceFromCoreDevice",
    "CancelDeployment",
    "CreateComponentVersion",
    "CreateDeployment",
    "DeleteComponent",
    "DeleteCoreDevice",
    "DeleteDeployment",
    "DisassociateServiceRoleFromAccount",
    "TagResource",
    "UntagResource",
    "UpdateConnectivityInfo",
];

const CONTENT: &[&str] = &["GetComponent", "GetComponentVersionArtifact"];

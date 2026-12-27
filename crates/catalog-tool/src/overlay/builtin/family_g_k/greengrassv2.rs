use super::policy;
use crate::overlay::{Identity, IdentityField, MemberPath};

reviewed_service! {
    "greengrassv2", vec![
        (
            "ListComponents",
            policy::fixed_listing(
                "components",
                policy::arn("arn")?,
                policy::NEXT_LOWER,
                "scope",
                "PRIVATE",
                &["arn"],
            )?,
        ),
        (
            "ListComponentVersions",
            policy::bound_listing(
                "componentVersions",
                policy::arn("arn")?,
                policy::NEXT_LOWER,
                "arn",
                "ListComponents",
                "arn",
                &["arn"],
            )?,
        ),
        regional!(ListCoreDevices => "coreDevices", key("coreDeviceThingName"), policy::NEXT_LOWER)?,
        (
            "ListDeployments",
            policy::fixed_listing(
                "deployments",
                policy::key("deploymentId")?,
                policy::NEXT_LOWER,
                "historyFilter",
                "ALL",
                &["deploymentId"],
            )?,
        ),
        (
            "ListClientDevicesAssociatedWithCoreDevice",
            policy::bound_listing(
                "associatedClientDevices",
                Identity::CorrelatedKey(vec![
                    IdentityField::Request(MemberPath::new("coreDeviceThingName")?),
                    IdentityField::Selected(MemberPath::selected("thingName")?),
                ]),
                policy::NEXT_LOWER,
                "coreDeviceThingName",
                "ListCoreDevices",
                "coreDeviceThingName",
                &["thingName", "associationTimestamp"],
            )?,
        ),
        (
            "DescribeComponent",
            policy::tagged_bound_listing(
                "$",
                policy::arn("arn")?,
                None,
                ("arn", "ListComponentVersions", "arn"),
                "tags",
                &["arn"],
            )?,
        ),
    ];
    defer "Private component containers, their versions, metadata-only descriptions, core-device registrations, client-device associations and deployment summaries are approved. ListEffectiveDeployments is per-device runtime state rather than a unique deployment resource; ListInstalledComponents reports installed component state, including components not owned by this account. Recipes and artifact URLs are denied; configuration payload expansion is not approved." => [
        GetConnectivityInfo GetCoreDevice GetDeployment GetServiceRoleForAccount
        ListEffectiveDeployments ListInstalledComponents ListTagsForResource ResolveComponentCandidates
    ];
    Mutating => [
        AssociateServiceRoleToAccount BatchAssociateClientDeviceWithCoreDevice
        BatchDisassociateClientDeviceFromCoreDevice CancelDeployment CreateComponentVersion
        CreateDeployment DeleteComponent DeleteCoreDevice DeleteDeployment
        DisassociateServiceRoleFromAccount TagResource UntagResource UpdateConnectivityInfo
    ];
    Content => [GetComponent GetComponentVersionArtifact];
}

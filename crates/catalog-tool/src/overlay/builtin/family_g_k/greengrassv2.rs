use super::policy;
use crate::overlay::{Identity, IdentityField, MemberPath};

reviewed_service! {
    "greengrassv2", vec![
        listing!(ListComponents =>
            "components", policy::arn("arn")?, policy::NEXT_LOWER, &["arn"],
            fixed: ("scope", "PRIVATE"),
        ),
        listing!(ListComponentVersions =>
            "componentVersions", policy::arn("arn")?, policy::NEXT_LOWER, &["arn"],
            bind: ("arn", "ListComponents", "arn"),
        ),
        regional!(ListCoreDevices => "coreDevices", key("coreDeviceThingName"), policy::NEXT_LOWER)?,
        listing!(ListDeployments =>
            "deployments", policy::key("deploymentId")?, policy::NEXT_LOWER,
            &["deploymentId"],
            fixed: ("historyFilter", "ALL"),
        ),
        listing!(ListClientDevicesAssociatedWithCoreDevice =>
            "associatedClientDevices", Identity::CorrelatedKey(vec![
                IdentityField::Request(MemberPath::new("coreDeviceThingName")?),
                IdentityField::Selected(MemberPath::selected("thingName")?),
            ]), policy::NEXT_LOWER,
            &["thingName", "associationTimestamp"],
            bind: ("coreDeviceThingName", "ListCoreDevices", "coreDeviceThingName"),
        ),
        listing!(DescribeComponent =>
            "$", policy::arn("arn")?, None, &["arn"],
            bind: ("arn", "ListComponentVersions", "arn"), tags: "tags",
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

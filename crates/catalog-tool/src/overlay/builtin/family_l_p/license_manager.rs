use super::super::{name, path};
use super::policy::{Group, Id, Resource, compile};
use crate::overlay::{
    Paginator, Scope, TagEndpoint, TagEndpointParent, TagEndpointRequest, TagEndpointSelector,
};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "AcceptGrant",
            "CreateGrant",
            "CreateGrantVersion",
            "CreateLicense",
            "CreateLicenseAssetGroup",
            "CreateLicenseAssetRuleset",
            "CreateLicenseConfiguration",
            "CreateLicenseConversionTaskForResource",
            "CreateLicenseManagerReportGenerator",
            "CreateLicenseVersion",
            "CreateToken",
            "DeleteGrant",
            "DeleteLicense",
            "DeleteLicenseAssetGroup",
            "DeleteLicenseAssetRuleset",
            "DeleteLicenseConfiguration",
            "DeleteLicenseManagerReportGenerator",
            "DeleteToken",
            "ExtendLicenseConsumption",
            "RejectGrant",
            "TagResource",
            "UntagResource",
            "UpdateLicenseAssetGroup",
            "UpdateLicenseAssetRuleset",
            "UpdateLicenseConfiguration",
            "UpdateLicenseManagerReportGenerator",
            "UpdateLicenseSpecificationsForResource",
            "UpdateServiceSettings",
        ],
        DenyReason::Mutating,
    ),
    Group::context(&["CheckInLicense"], "LicenseConsumptionToken"),
    Group::context(
        &["CheckoutBorrowLicense"],
        "LicenseArn, Entitlements, DigitalSignatureMethod, ClientToken",
    ),
    Group::context(
        &["CheckoutLicense"],
        "ProductSKU, CheckoutType, KeyFingerprint, Entitlements, ClientToken",
    ),
    Group::deny(&["GetAccessToken", "ListTokens"], DenyReason::Secret),
    Group::context(&["GetGrant"], "GrantArn"),
    Group::context(
        &[
            "GetLicenseUsage",
            "ListLicenseVersions",
            "ListReceivedGrantsForOrganization",
        ],
        "LicenseArn",
    ),
    Group::context(&["GetLicenseAssetRuleset"], "LicenseAssetRulesetArn"),
    Group::context(
        &[
            "ListAssociationsForLicenseConfiguration",
            "ListFailuresForLicenseConfigurationOperations",
            "ListUsageForLicenseConfiguration",
        ],
        "LicenseConfigurationArn",
    ),
    Group::context(&["GetLicenseConversionTask"], "LicenseConversionTaskId"),
    Group::summary(&[
        "GetServiceSettings",
        "ListDistributedGrants",
        "ListLicenseAssetRulesets",
        "ListLicenseConfigurationsForOrganization",
        "ListLicenseConversionTasks",
        "ListReceivedGrants",
        "ListReceivedLicenses",
        "ListReceivedLicensesForOrganization",
        "ListResourceInventory",
    ]),
    Group::context(
        &["ListAssetsForLicenseAssetGroup"],
        "LicenseAssetGroupArn, AssetType",
    ),
    Group::context(&["ListLicenseSpecificationsForResource"], "ResourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListLicenseConfigurations",
        "LicenseConfigurations",
        Id::Arn("LicenseConfigurationArn"),
        Some(("NextToken", "NextToken")),
        &[
            "LicenseConfigurationArn",
            "LicenseConfigurationId",
            "Name",
            "LicenseCountingType",
            "Status",
            "OwnerAccountId",
        ],
        None,
    ),
    Resource {
        bindings: &[(
            "LicenseConfigurationArn",
            "ListLicenseConfigurations",
            "LicenseConfigurationArn",
        )],
        ..Resource::regional_inventory(
            "GetLicenseConfiguration",
            "$",
            Id::Arn("LicenseConfigurationArn"),
            None,
            &[
                "LicenseConfigurationArn",
                "LicenseConfigurationId",
                "Name",
                "LicenseCountingType",
                "Status",
                "OwnerAccountId",
            ],
            Some("Tags"),
        )
    },
    Resource::regional_inventory(
        "ListLicenses",
        "Licenses",
        Id::Arn("LicenseArn"),
        Some(("NextToken", "NextToken")),
        &[
            "LicenseArn",
            "LicenseName",
            "ProductName",
            "HomeRegion",
            "Status",
        ],
        None,
    ),
    Resource::regional_inventory(
        "ListLicenseManagerReportGenerators",
        "ReportGenerators",
        Id::Arn("LicenseManagerReportGeneratorArn"),
        Some(("NextToken", "NextToken")),
        &[
            "LicenseManagerReportGeneratorArn",
            "ReportGeneratorName",
            "LastRunStatus",
        ],
        Some("Tags"),
    ),
    Resource::regional_inventory(
        "ListLicenseAssetGroups",
        "LicenseAssetGroups",
        Id::Arn("LicenseAssetGroupArn"),
        Some(("NextToken", "NextToken")),
        &["LicenseAssetGroupArn", "Name", "Status"],
        None,
    ),
    Resource {
        bindings: &[("LicenseArn", "ListLicenses", "LicenseArn")],
        ..Resource::regional_inventory(
            "GetLicense",
            "License",
            Id::Arn("LicenseArn"),
            None,
            &[
                "LicenseArn",
                "LicenseName",
                "ProductName",
                "HomeRegion",
                "Status",
            ],
            None,
        )
    },
    Resource {
        bindings: &[(
            "LicenseAssetGroupArn",
            "ListLicenseAssetGroups",
            "LicenseAssetGroupArn",
        )],
        ..Resource::regional_inventory(
            "GetLicenseAssetGroup",
            "LicenseAssetGroup",
            Id::Arn("LicenseAssetGroupArn"),
            None,
            &["LicenseAssetGroupArn", "Name", "Status"],
            None,
        )
    },
    Resource {
        bindings: &[(
            "LicenseManagerReportGeneratorArn",
            "ListLicenseManagerReportGenerators",
            "LicenseManagerReportGeneratorArn",
        )],
        ..Resource::regional_inventory(
            "GetLicenseManagerReportGenerator",
            "ReportGenerator",
            Id::Arn("LicenseManagerReportGeneratorArn"),
            None,
            &[
                "LicenseManagerReportGeneratorArn",
                "ReportGeneratorName",
                "LastRunStatus",
            ],
            Some("Tags"),
        )
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut inventory = compile("license-manager", GROUPS, RESOURCES)?;
    let tags = TagEndpoint {
        parents: vec![TagEndpointParent {
            operation: name("ListLicenseConfigurations")?,
            request: TagEndpointRequest::Member {
                input: path("ResourceArn")?,
                parent: path("LicenseConfigurationArn")?,
            },
        }],
        selector: TagEndpointSelector::List {
            path: path("Tags")?,
            key: path("Key")?,
            value: path("Value")?,
        },
    }
    .operation(Scope::Region, Paginator::None)?;
    inventory
        .operations
        .insert(name("ListTagsForResource")?, tags);
    Ok(inventory)
}

use super::super::{name, path};
use super::policy::{Group, Id, Resource, compile};
use crate::overlay::{
    Paginator, Scope, TagEndpoint, TagEndpointParent, TagEndpointRequest, TagEndpointSelector,
};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AcceptGrant, CreateGrant, CreateGrantVersion, CreateLicense, CreateLicenseAssetGroup,
        CreateLicenseAssetRuleset, CreateLicenseConfiguration,
        CreateLicenseConversionTaskForResource, CreateLicenseManagerReportGenerator,
        CreateLicenseVersion, CreateToken, DeleteGrant, DeleteLicense, DeleteLicenseAssetGroup,
        DeleteLicenseAssetRuleset, DeleteLicenseConfiguration, DeleteLicenseManagerReportGenerator,
        DeleteToken, ExtendLicenseConsumption, RejectGrant, TagResource, UntagResource,
        UpdateLicenseAssetGroup, UpdateLicenseAssetRuleset, UpdateLicenseConfiguration,
        UpdateLicenseManagerReportGenerator, UpdateLicenseSpecificationsForResource,
        UpdateServiceSettings,
    ],
    context("LicenseConsumptionToken") => [CheckInLicense],
    context("LicenseArn, Entitlements, DigitalSignatureMethod, ClientToken") => [CheckoutBorrowLicense],
    context("ProductSKU, CheckoutType, KeyFingerprint, Entitlements, ClientToken") => [CheckoutLicense],
    deny(DenyReason::Secret) => [GetAccessToken, ListTokens],
    context("GrantArn") => [GetGrant],
    context("LicenseArn") => [GetLicenseUsage, ListLicenseVersions, ListReceivedGrantsForOrganization],
    context("LicenseAssetRulesetArn") => [GetLicenseAssetRuleset],
    context("LicenseConfigurationArn") => [
        ListAssociationsForLicenseConfiguration, ListFailuresForLicenseConfigurationOperations,
        ListUsageForLicenseConfiguration,
    ],
    context("LicenseConversionTaskId") => [GetLicenseConversionTask],
    summary => [
        GetServiceSettings, ListDistributedGrants, ListLicenseAssetRulesets,
        ListLicenseConfigurationsForOrganization, ListLicenseConversionTasks, ListReceivedGrants,
        ListReceivedLicenses, ListReceivedLicensesForOrganization, ListResourceInventory,
    ],
    context("LicenseAssetGroupArn, AssetType") => [ListAssetsForLicenseAssetGroup],
    context("ResourceArn") => [ListLicenseSpecificationsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListLicenseConfigurations", "LicenseConfigurations", Id::Arn("LicenseConfigurationArn"), Next,
    &[
        "LicenseConfigurationArn", "LicenseConfigurationId", "Name", "LicenseCountingType",
        "Status", "OwnerAccountId",
    ]),
    Resource {
        bindings: &[(
            "LicenseConfigurationArn",
            "ListLicenseConfigurations",
            "LicenseConfigurationArn",
        )],
        ..inventory!(Region "GetLicenseConfiguration", "$", Id::Arn("LicenseConfigurationArn"), None,
            &[
                "LicenseConfigurationArn", "LicenseConfigurationId", "Name", "LicenseCountingType",
                "Status", "OwnerAccountId",
            ], tags: "Tags")
    },
    inventory!(Region "ListLicenses", "Licenses", Id::Arn("LicenseArn"), Next,
        &["LicenseArn", "LicenseName", "ProductName", "HomeRegion", "Status"]),
    inventory!(Region "ListLicenseManagerReportGenerators", "ReportGenerators", Id::Arn("LicenseManagerReportGeneratorArn"), Next,
        &["LicenseManagerReportGeneratorArn", "ReportGeneratorName", "LastRunStatus"], tags: "Tags"),
    inventory!(Region "ListLicenseAssetGroups", "LicenseAssetGroups", Id::Arn("LicenseAssetGroupArn"), Next,
        &["LicenseAssetGroupArn", "Name", "Status"]),
    Resource {
        bindings: &[("LicenseArn", "ListLicenses", "LicenseArn")],
        ..inventory!(Region "GetLicense", "License", Id::Arn("LicenseArn"), None,
            &["LicenseArn", "LicenseName", "ProductName", "HomeRegion", "Status"])
    },
    Resource {
        bindings: &[(
            "LicenseAssetGroupArn",
            "ListLicenseAssetGroups",
            "LicenseAssetGroupArn",
        )],
        ..inventory!(Region "GetLicenseAssetGroup", "LicenseAssetGroup", Id::Arn("LicenseAssetGroupArn"), None,
            &["LicenseAssetGroupArn", "Name", "Status"])
    },
    Resource {
        bindings: &[(
            "LicenseManagerReportGeneratorArn",
            "ListLicenseManagerReportGenerators",
            "LicenseManagerReportGeneratorArn",
        )],
        ..inventory!(Region "GetLicenseManagerReportGenerator", "ReportGenerator", Id::Arn("LicenseManagerReportGeneratorArn"), None,
            &["LicenseManagerReportGeneratorArn", "ReportGeneratorName", "LastRunStatus"], tags: "Tags")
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

use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateConfigurationSet",
            "CreateConfigurationSetEventDestination",
            "CreateDedicatedIpPool",
            "CreateDeliverabilityTestReport",
            "CreateEmailIdentity",
            "DeleteConfigurationSet",
            "DeleteConfigurationSetEventDestination",
            "DeleteDedicatedIpPool",
            "DeleteEmailIdentity",
            "PutAccountDedicatedIpWarmupAttributes",
            "PutAccountSendingAttributes",
            "PutConfigurationSetDeliveryOptions",
            "PutConfigurationSetReputationOptions",
            "PutConfigurationSetSendingOptions",
            "PutConfigurationSetTrackingOptions",
            "PutDedicatedIpInPool",
            "PutDedicatedIpWarmupAttributes",
            "PutDeliverabilityDashboardOption",
            "PutEmailIdentityDkimAttributes",
            "PutEmailIdentityFeedbackAttributes",
            "PutEmailIdentityMailFromAttributes",
            "SendEmail",
            "TagResource",
            "UntagResource",
            "UpdateConfigurationSetEventDestination",
        ],
        DenyReason::Mutating,
    ),
    Group::summary(&[
        "GetAccount",
        "GetDedicatedIps",
        "GetDeliverabilityDashboardOptions",
        "ListDeliverabilityTestReports",
    ]),
    Group::context(&["GetBlacklistReports"], "BlacklistItemNames"),
    Group::context(
        &["GetConfigurationSetEventDestinations"],
        "ConfigurationSetName",
    ),
    Group::context(&["GetDedicatedIp"], "Ip"),
    Group::context(&["GetDeliverabilityTestReport"], "ReportId"),
    Group::context(&["GetDomainDeliverabilityCampaign"], "CampaignId"),
    Group::context(&["GetDomainStatisticsReport"], "Domain, StartDate, EndDate"),
    Group::context(&["GetEmailIdentity"], "EmailIdentity"),
    Group::context(
        &["ListDomainDeliverabilityCampaigns"],
        "StartDate, EndDate, SubscribedDomain",
    ),
    Group::context(&["ListTagsForResource"], "ResourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListConfigurationSets",
        "ConfigurationSets",
        Id::Key(&["$"]),
        Some(("NextToken", "NextToken")),
        &["$"],
        None,
    ),
    Resource::regional_inventory(
        "ListDedicatedIpPools",
        "DedicatedIpPools",
        Id::Key(&["$"]),
        Some(("NextToken", "NextToken")),
        &["$"],
        None,
    ),
    Resource::regional_inventory(
        "ListEmailIdentities",
        "EmailIdentities",
        Id::Key(&["IdentityName"]),
        Some(("NextToken", "NextToken")),
        &["IdentityName", "IdentityType"],
        None,
    ),
    Resource {
        bindings: &[("ConfigurationSetName", "ListConfigurationSets", "$")],
        ..Resource::regional_inventory(
            "GetConfigurationSet",
            "$",
            Id::Key(&["ConfigurationSetName"]),
            None,
            &["ConfigurationSetName"],
            Some("Tags"),
        )
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("pinpoint-email", GROUPS, RESOURCES)
}

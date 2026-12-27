use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateConfigurationSet,
            CreateConfigurationSetEventDestination,
            CreateDedicatedIpPool,
            CreateDeliverabilityTestReport,
            CreateEmailIdentity,
            DeleteConfigurationSet,
            DeleteConfigurationSetEventDestination,
            DeleteDedicatedIpPool,
            DeleteEmailIdentity,
            PutAccountDedicatedIpWarmupAttributes,
            PutAccountSendingAttributes,
            PutConfigurationSetDeliveryOptions,
            PutConfigurationSetReputationOptions,
            PutConfigurationSetSendingOptions,
            PutConfigurationSetTrackingOptions,
            PutDedicatedIpInPool,
            PutDedicatedIpWarmupAttributes,
            PutDeliverabilityDashboardOption,
            PutEmailIdentityDkimAttributes,
            PutEmailIdentityFeedbackAttributes,
            PutEmailIdentityMailFromAttributes,
            SendEmail,
            TagResource,
            UntagResource,
            UpdateConfigurationSetEventDestination
        ],
        DenyReason::Mutating,
    ),
    Group::summary(ops![
        GetAccount,
        GetDedicatedIps,
        GetDeliverabilityDashboardOptions,
        ListDeliverabilityTestReports
    ]),
    Group::context(ops![GetBlacklistReports], "BlacklistItemNames"),
    Group::context(
        ops![GetConfigurationSetEventDestinations],
        "ConfigurationSetName",
    ),
    Group::context(ops![GetDedicatedIp], "Ip"),
    Group::context(ops![GetDeliverabilityTestReport], "ReportId"),
    Group::context(ops![GetDomainDeliverabilityCampaign], "CampaignId"),
    Group::context(
        ops![GetDomainStatisticsReport],
        "Domain, StartDate, EndDate",
    ),
    Group::context(ops![GetEmailIdentity], "EmailIdentity"),
    Group::context(
        ops![ListDomainDeliverabilityCampaigns],
        "StartDate, EndDate, SubscribedDomain",
    ),
    Group::context(ops![ListTagsForResource], "ResourceArn"),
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

define_overlay!("pinpoint-email", GROUPS, RESOURCES);

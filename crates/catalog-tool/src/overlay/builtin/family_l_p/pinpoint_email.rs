use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateConfigurationSet, CreateConfigurationSetEventDestination, CreateDedicatedIpPool,
        CreateDeliverabilityTestReport, CreateEmailIdentity, DeleteConfigurationSet,
        DeleteConfigurationSetEventDestination, DeleteDedicatedIpPool, DeleteEmailIdentity,
        PutAccountDedicatedIpWarmupAttributes, PutAccountSendingAttributes,
        PutConfigurationSetDeliveryOptions, PutConfigurationSetReputationOptions,
        PutConfigurationSetSendingOptions, PutConfigurationSetTrackingOptions, PutDedicatedIpInPool,
        PutDedicatedIpWarmupAttributes, PutDeliverabilityDashboardOption,
        PutEmailIdentityDkimAttributes, PutEmailIdentityFeedbackAttributes,
        PutEmailIdentityMailFromAttributes, SendEmail, TagResource, UntagResource,
        UpdateConfigurationSetEventDestination,
    ],
    summary => [
        GetAccount, GetDedicatedIps, GetDeliverabilityDashboardOptions,
        ListDeliverabilityTestReports,
    ],
    context("BlacklistItemNames") => [GetBlacklistReports],
    context("ConfigurationSetName") => [GetConfigurationSetEventDestinations],
    context("Ip") => [GetDedicatedIp],
    context("ReportId") => [GetDeliverabilityTestReport],
    context("CampaignId") => [GetDomainDeliverabilityCampaign],
    context("Domain, StartDate, EndDate") => [GetDomainStatisticsReport],
    context("EmailIdentity") => [GetEmailIdentity],
    context("StartDate, EndDate, SubscribedDomain") => [ListDomainDeliverabilityCampaigns],
    context("ResourceArn") => [ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListConfigurationSets", "ConfigurationSets", Id::Key(&["$"]), Next,
        &["$"]),
    inventory!(Region "ListDedicatedIpPools", "DedicatedIpPools", Id::Key(&["$"]), Next, &["$"]),
    inventory!(Region "ListEmailIdentities", "EmailIdentities", Id::Key(&["IdentityName"]), Next,
        &["IdentityName", "IdentityType"]),
    Resource {
        bindings: &[("ConfigurationSetName", "ListConfigurationSets", "$")],
        ..inventory!(Region "GetConfigurationSet", "$", Id::Key(&["ConfigurationSetName"]), None,
            &["ConfigurationSetName"], tags: "Tags")
    },
];

define_overlay!("pinpoint-email", GROUPS, RESOURCES);
